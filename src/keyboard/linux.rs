//! Keystrokes on Linux. No method works on every desktop, so the session decides:
//! - Wayland: the virtual keyboard protocol where the compositor offers it (Sway, Hyprland and
//!   other wlroots-like ones), otherwise the RemoteDesktop portal (KDE Plasma, GNOME);
//! - X11: the XTEST extension, otherwise the portal.
//!
//! Only one is ever open: two would type everything twice. XTEST is never used under Wayland:
//! there, KDE asks for a second permission and takes the focus from Blender.

use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::os::unix::net::UnixStream;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use enigo::{Direction, Enigo, Key};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_keyboard, wl_registry, wl_seat};
use wayland_client::{Connection as Display, Dispatch, EventQueue, QueueHandle, WEnum};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
	zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1 as Manager,
	zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as VirtualKeyboard,
};
use x11rb::connection::Connection as _;
use x11rb::protocol::xkb::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use xkbcommon::xkb as keymaps;
use xkeysym::Keysym;

use super::Keys;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
	VirtualKeyboard,
	Portal,
	X11,
}

impl fmt::Display for Method {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(match self {
			Self::VirtualKeyboard => "virtual keyboard (Wayland)",
			Self::Portal => "RemoteDesktop portal",
			Self::X11 => "XTEST (X11)",
		})
	}
}

/// Methods to try, in order.
pub fn methods(session_type: &str, wayland_display: &str, display: &str) -> &'static [Method] {
	if !wayland_display.is_empty() || session_type.eq_ignore_ascii_case("wayland") {
		&[Method::VirtualKeyboard, Method::Portal]
	} else if !display.is_empty() {
		&[Method::X11, Method::Portal]
	} else {
		&[Method::Portal]
	}
}

/// What the settings show: the method in use, or why there is none.
static STATUS: Mutex<String> = Mutex::new(String::new());

pub fn status() -> String {
	let status = STATUS.lock().unwrap();
	if status.is_empty() {
		"not used yet".into()
	} else {
		status.clone()
	}
}

fn set_status(status: String) {
	*STATUS.lock().unwrap() = status;
}

pub enum Connection {
	VirtualKeyboard(Box<Wayland>),
	Portal(Box<Enigo>),
	X11(Box<X11>),
}

pub fn connect() -> Result<Connection> {
	let var = |name| std::env::var(name).unwrap_or_default();
	let session = (var("XDG_SESSION_TYPE"), var("WAYLAND_DISPLAY"), var("DISPLAY"));
	let mut errors = Vec::new();
	for method in methods(&session.0, &session.1, &session.2) {
		if *method == Method::Portal {
			set_status(format!("{method}: waiting for your permission"));
		}
		let opened = match method {
			Method::VirtualKeyboard => Wayland::open().map(|w| Connection::VirtualKeyboard(Box::new(w))),
			Method::Portal => super::enigo().map(|e| Connection::Portal(Box::new(e))),
			Method::X11 => X11::open().map(|x| Connection::X11(Box::new(x))),
		};
		match opened {
			Ok(connection) => {
				log::info!("keystrokes: {method}");
				set_status(method.to_string());
				return Ok(connection);
			}
			Err(error) => errors.push(format!("{method}: {error:#}")),
		}
	}
	let errors = errors.join("; ");
	set_status(format!("none ({errors})"));
	bail!(errors)
}

impl Keys for Connection {
	fn stroke(&mut self, key: Key, direction: Direction) -> Result<()> {
		match self {
			Self::VirtualKeyboard(keyboard) => keyboard.stroke(key, direction),
			Self::Portal(enigo) => enigo.stroke(key, direction),
			Self::X11(x11) => x11.stroke(key, direction),
		}
	}
}

fn missing(key: Key) -> anyhow::Error {
	anyhow!("{key:?} is not on your keyboard layout")
}

/// The XTEST extension of the X server.
pub struct X11 {
	server: RustConnection,
	/// Keycodes held down: the layout may change before the release.
	held: HashMap<Key, u8>,
}

impl X11 {
	pub fn open() -> Result<Self> {
		let (server, _) = RustConnection::connect(None)?;
		server.xtest_get_version(2, 2)?.reply().context("no XTEST extension")?;
		server.xkb_use_extension(1, 0)?.reply()?;
		Ok(Self {
			server,
			held: HashMap::new(),
		})
	}

	/// Keycode of `key`, read again each time: the layout can change.
	fn code(&self, key: Key) -> Result<u8> {
		let group = self.server.xkb_get_state(xkb::ID::USE_CORE_KBD.into())?.reply()?.group;
		let (first, last) = (self.server.setup().min_keycode, self.server.setup().max_keycode);
		let map = self.server.get_keyboard_mapping(first, last - first + 1)?.reply()?;
		let width = usize::from(map.keysyms_per_keycode);
		let index = x11_index(&map.keysyms, width, u8::from(group).into(), Keysym::from(key).raw());
		let index = index.ok_or_else(|| missing(key))?;
		Ok(first + u8::try_from(index)?)
	}

	pub fn stroke(&mut self, key: Key, direction: Direction) -> Result<()> {
		let (event, code) = if direction == Direction::Release {
			let Some(code) = self.held.remove(&key) else {
				return Ok(());
			};
			(KEY_RELEASE_EVENT, code)
		} else {
			let code = self.code(key)?;
			self.held.insert(key, code);
			(KEY_PRESS_EVENT, code)
		};
		self.server
			.xtest_fake_input(event, code, 0, x11rb::NONE, 0, 0, 0)?
			.check()?;
		Ok(())
	}
}

/// Position in the X keyboard mapping of the key that gives `keysym`, without Shift if possible,
/// in the active `group`, otherwise in the first one. A row holds two groups of two levels.
fn x11_index(keysyms: &[u32], width: usize, group: usize, keysym: u32) -> Option<usize> {
	let find = |group: usize, level: usize| {
		let column = group * 2 + level;
		keysyms
			.chunks_exact(width.max(1))
			.position(|row| row.get(column) == Some(&keysym))
	};
	let active = if group == 1 { 1 } else { 0 };
	[(active, 0), (active, 1), (0, 0), (0, 1)]
		.into_iter()
		.find_map(|(group, level)| find(group, level))
}

/// The `zwp_virtual_keyboard_v1` protocol: a second keyboard, with the layout of the real one.
pub struct Wayland {
	queue: EventQueue<Seat>,
	seat: Seat,
	keyboard: VirtualKeyboard,
	/// Layout given to the compositor.
	sent: String,
	keymap: keymaps::Keymap,
	state: keymaps::State,
	/// Keycodes held down.
	held: HashMap<Key, keymaps::Keycode>,
	started: Instant,
}

/// Without it, Blender misses the first key on Sway.
const NEW_KEYBOARD_DELAY: Duration = Duration::from_millis(200);

/// What the compositor says about the seat.
#[derive(Default)]
struct Seat {
	has_keyboard: bool,
	/// Layout of the keyboard, in the xkb text format.
	keymap: Option<String>,
}

impl Wayland {
	pub fn open() -> Result<Self> {
		Self::on(Display::connect_to_env()?)
	}

	/// On an open socket (tests).
	pub fn on_stream(stream: UnixStream) -> Result<Self> {
		Self::on(Display::from_socket(stream)?)
	}

	fn on(display: Display) -> Result<Self> {
		let (globals, mut queue) = registry_queue_init::<Seat>(&display)?;
		let handle = queue.handle();
		let manager: Manager = globals
			.bind(&handle, 1..=1, ())
			.map_err(|_| anyhow!("not offered by this desktop"))?;
		let wl_seat: wl_seat::WlSeat = globals.bind(&handle, 1..=7, ())?;
		let mut seat = Seat::default();
		queue.roundtrip(&mut seat)?;
		// Asking a seat without a keyboard for one is an error that closes the connection.
		let had_keyboard = seat.has_keyboard;
		if had_keyboard {
			wl_seat.get_keyboard(&handle, ());
			queue.roundtrip(&mut seat)?;
		}
		let keyboard = manager.create_virtual_keyboard(&wl_seat, &handle, ());
		let keymap = match &seat.keymap {
			Some(text) => parse(text)?,
			// Empty names: the default layout, or the `XKB_DEFAULT_*` variables.
			None => named("", "")?,
		};
		let mut wayland = Self {
			queue,
			seat,
			keyboard,
			sent: String::new(),
			state: keymaps::State::new(&keymap),
			keymap,
			held: HashMap::new(),
			started: Instant::now(),
		};
		wayland.send_keymap()?;
		// The compositor may refuse the virtual keyboard: known after an answer.
		wayland.queue.roundtrip(&mut wayland.seat)?;
		if !had_keyboard {
			// First keyboard of the session: the windows start listening to it now.
			std::thread::sleep(NEW_KEYBOARD_DELAY);
		}
		Ok(wayland)
	}

	fn send_keymap(&mut self) -> Result<()> {
		let text = self.keymap.get_as_string(keymaps::KEYMAP_FORMAT_TEXT_V1);
		let file = File::from(rustix::fs::memfd_create(
			"banana-deck-keymap",
			rustix::fs::MemfdFlags::CLOEXEC,
		)?);
		let bytes = [text.as_bytes(), b"\0"].concat();
		file.write_all_at(&bytes, 0)?;
		self.keyboard.keymap(
			wl_keyboard::KeymapFormat::XkbV1.into(),
			file.as_fd(),
			u32::try_from(bytes.len())?,
		);
		self.sent = text;
		Ok(())
	}

	/// Follows a layout changed since the last keystroke.
	fn refresh(&mut self) -> Result<()> {
		self.queue.roundtrip(&mut self.seat)?;
		let Some(text) = self.seat.keymap.take() else {
			return Ok(());
		};
		let keymap = parse(&text)?;
		// The compositor also announces the layout of the virtual keyboard itself.
		if keymap.get_as_string(keymaps::KEYMAP_FORMAT_TEXT_V1) != self.sent {
			self.state = keymaps::State::new(&keymap);
			self.keymap = keymap;
			self.send_keymap()?;
		}
		Ok(())
	}

	pub fn stroke(&mut self, key: Key, direction: Direction) -> Result<()> {
		let (code, way, pressed) = if direction == Direction::Release {
			let Some(code) = self.held.remove(&key) else {
				return Ok(());
			};
			(code, keymaps::KeyDirection::Up, 0)
		} else {
			if self.held.is_empty() {
				self.refresh()?;
			}
			let (code, layout) = wayland_code(&self.keymap, key.into()).ok_or_else(|| missing(key))?;
			self.held.insert(key, code);
			self.state.update_mask(
				self.state.serialize_mods(keymaps::STATE_MODS_DEPRESSED),
				0,
				0,
				0,
				0,
				layout,
			);
			self.send_modifiers();
			(code, keymaps::KeyDirection::Down, 1)
		};
		let time = self.started.elapsed().as_millis() as u32;
		// Linux key numbers: 8 less than those of xkb.
		self.keyboard.key(time, code.raw() - 8, pressed);
		// The compositor does not work out the modifiers of a virtual keyboard.
		self.state.update_key(code, way);
		self.send_modifiers();
		self.queue.roundtrip(&mut self.seat)?;
		Ok(())
	}

	fn send_modifiers(&self) {
		self.keyboard.modifiers(
			self.state.serialize_mods(keymaps::STATE_MODS_DEPRESSED),
			self.state.serialize_mods(keymaps::STATE_MODS_LATCHED),
			self.state.serialize_mods(keymaps::STATE_MODS_LOCKED),
			self.state.serialize_layout(keymaps::STATE_LAYOUT_EFFECTIVE),
		);
	}
}

fn parse(text: &str) -> Result<keymaps::Keymap> {
	keymaps::Keymap::new_from_string(
		&keymaps::Context::new(keymaps::CONTEXT_NO_FLAGS),
		text.to_owned(),
		keymaps::KEYMAP_FORMAT_TEXT_V1,
		keymaps::KEYMAP_COMPILE_NO_FLAGS,
	)
	.context("unreadable keyboard layout")
}

/// Layout by its xkb name (`us`, `fr`…).
pub fn named(layout: &str, variant: &str) -> Result<keymaps::Keymap> {
	let context = keymaps::Context::new(keymaps::CONTEXT_NO_FLAGS);
	let flags = keymaps::KEYMAP_COMPILE_NO_FLAGS;
	keymaps::Keymap::new_from_names(&context, "", "", layout, variant, None, flags).context("no keyboard layout")
}

/// Keycode and layout number of the key that gives `keysym`, without Shift if possible.
fn wayland_code(keymap: &keymaps::Keymap, keysym: Keysym) -> Option<(keymaps::Keycode, u32)> {
	(0..keymap.num_layouts()).find_map(|layout| {
		(0..2).find_map(|level| {
			(keymap.min_keycode().raw()..=keymap.max_keycode().raw())
				.map(keymaps::Keycode::new)
				.find(|code| keymap.key_get_syms_by_level(*code, layout, level).contains(&keysym))
				.map(|code| (code, layout))
		})
	})
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Seat {
	fn event(
		_: &mut Self,
		_: &wl_registry::WlRegistry,
		_: wl_registry::Event,
		_: &GlobalListContents,
		_: &Display,
		_: &QueueHandle<Self>,
	) {
	}
}

impl Dispatch<wl_seat::WlSeat, ()> for Seat {
	fn event(seat: &mut Self, _: &wl_seat::WlSeat, event: wl_seat::Event, _: &(), _: &Display, _: &QueueHandle<Self>) {
		if let wl_seat::Event::Capabilities {
			capabilities: WEnum::Value(capabilities),
		} = event
		{
			seat.has_keyboard = capabilities.contains(wl_seat::Capability::Keyboard);
		}
	}
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Seat {
	fn event(
		seat: &mut Self,
		_: &wl_keyboard::WlKeyboard,
		event: wl_keyboard::Event,
		_: &(),
		_: &Display,
		_: &QueueHandle<Self>,
	) {
		if let wl_keyboard::Event::Keymap {
			format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
			fd,
			size,
		} = event
		{
			seat.keymap = read_keymap(fd, size);
		}
	}
}

fn read_keymap(fd: OwnedFd, size: u32) -> Option<String> {
	let mut bytes = vec![0; size as usize];
	File::from(fd).read_exact_at(&mut bytes, 0).ok()?;
	while bytes.last() == Some(&0) {
		bytes.pop();
	}
	String::from_utf8(bytes).ok()
}

wayland_client::delegate_noop!(Seat: Manager);
wayland_client::delegate_noop!(Seat: VirtualKeyboard);

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn method_of_each_session() {
		use Method::{Portal, VirtualKeyboard, X11};
		// Wayland also has DISPLAY, for XWayland: X11 is not used.
		assert_eq!(methods("wayland", "wayland-0", ":0"), [VirtualKeyboard, Portal]);
		assert_eq!(methods("", "wayland-1", ":1"), [VirtualKeyboard, Portal]);
		assert_eq!(methods("wayland", "", ":0"), [VirtualKeyboard, Portal]);
		assert_eq!(methods("x11", "", ":0"), [X11, Portal]);
		assert_eq!(methods("", "", ":0"), [X11, Portal]);
		assert_eq!(methods("tty", "", ""), [Portal]);
	}

	#[test]
	fn x11_keys() {
		// Rows: group 1 (plain, Shift), group 2 (plain, Shift).
		let map = [
			[0x61, 0x41, 0x71, 0x51], // a A | q Q
			[0x71, 0x51, 0x61, 0x41], // q Q | a A
			[0x26, 0x31, 0, 0],       // & 1
			[0x31, 0x21, 0, 0],       // 1 !
		]
		.concat();
		assert_eq!(x11_index(&map, 4, 0, 0x61), Some(0));
		assert_eq!(x11_index(&map, 4, 1, 0x61), Some(1), "second layout active");
		assert_eq!(x11_index(&map, 4, 0, 0x31), Some(3), "without Shift first");
		assert_eq!(x11_index(&map, 4, 1, 0x26), Some(2), "only in the first layout");
		assert_eq!(x11_index(&map, 4, 0, 0x7a), None);
		assert_eq!(x11_index(&[], 0, 0, 0x61), None);
	}

	#[test]
	fn wayland_keys_of_a_layout() {
		let code = |keymap: &keymaps::Keymap, name| {
			wayland_code(keymap, super::super::key(name).unwrap().into()).map(|(c, l)| (c.raw() - 8, l))
		};
		let us = named("us", "").unwrap();
		// Numbers of linux/input-event-codes.h: KEY_Q 16, KEY_A 30, KEY_TAB 15, KEY_KP7 71.
		assert_eq!(code(&us, "Q"), Some((16, 0)));
		assert_eq!(code(&us, "TAB"), Some((15, 0)));
		assert_eq!(code(&us, "LEFT_SHIFT"), Some((42, 0)));
		assert_eq!(code(&us, "NUMPAD_7"), Some((71, 0)));
		let fr = named("fr", "").unwrap();
		assert_eq!(code(&fr, "Q"), Some((30, 0)), "AZERTY");
		assert_eq!(code(&fr, "ONE"), Some((2, 0)), "with Shift on AZERTY: same key");
		let both = named("ru,us", "").unwrap();
		assert_eq!(code(&both, "Q"), Some((16, 1)), "second layout");
	}

	#[test]
	fn every_key_exists_on_a_us_keyboard() {
		let us = named("us", "").unwrap();
		for name in [
			"ESC",
			"RET",
			"SPACE",
			"DEL",
			"BACK_SPACE",
			"HOME",
			"END",
			"PAGE_UP",
			"PAGE_DOWN",
			"UP_ARROW",
			"DOWN_ARROW",
			"LEFT_ARROW",
			"RIGHT_ARROW",
			"LEFT_CTRL",
			"LEFT_ALT",
			"OSKEY",
			"NUMPAD_0",
			"NUMPAD_PLUS",
			"NUMPAD_MINUS",
			"NUMPAD_ASTERIX",
			"NUMPAD_SLASH",
			"NUMPAD_PERIOD",
			"NUMPAD_ENTER",
			"MINUS",
			"PERIOD",
			"COMMA",
			"SLASH",
			"ACCENT_GRAVE",
			"F1",
			"F12",
			"ZERO",
			"Z",
			"SEMI_COLON",
			"QUOTE",
			"LEFT_BRACKET",
			"RIGHT_BRACKET",
			"BACK_SLASH",
			"EQUAL",
		] {
			let key = super::super::key(name).unwrap();
			assert!(wayland_code(&us, key.into()).is_some(), "{name}");
		}
	}
}
