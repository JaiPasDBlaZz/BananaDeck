//! Keystrokes sent to the system: enigo on Windows and macOS, see `linux` for Linux.
//!
//! Key names follow Blender's event vocabulary (`F`, `TAB`, `NUMPAD_7`, `ESC`,
//! `LEFT_SHIFT`…), the same as `keymap.run`: a Shortcut key can switch from one to the
//! other without changing its settings.
//!
//! A single connection, held by a dedicated thread (it is not `Send` everywhere
//! and can block when opening: RemoteDesktop portal on Wayland, accessibility
//! permission on macOS, which enigo requests itself).
//! - Linux: one method, chosen from the session (`linux`);
//! - macOS: the host app must be allowed in Settings > Privacy >
//!   Accessibility;
//! - Windows: nothing to do.

use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};

use anyhow::{Result, anyhow, bail};
use enigo::{Direction, Enigo, Key, Keyboard};
use tokio::sync::oneshot;

#[cfg(target_os = "linux")]
pub mod linux;

/// Help shown when connecting to the system keyboard fails.
pub const HELP: &str = if cfg!(target_os = "macos") {
	"allow the Stream Deck app in System Settings > Privacy & Security > Accessibility"
} else if cfg!(target_os = "linux") {
	"accept the remote control request of the desktop; see “Linux desktops” in the README"
} else {
	"system keyboard unavailable"
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
	/// Press then release, modifiers included.
	Click,
	/// Press and keep down (held key).
	Press,
	/// Release.
	Release,
}

const THREAD: &str = "keyboard";

/// A panic stops the plugin (the host starts it again), except on the keyboard thread:
/// there, `connect` turns it into an error.
pub fn abort_on_panic_elsewhere() {
	let report = std::panic::take_hook();
	std::panic::set_hook(Box::new(move |info| {
		report(info);
		if std::thread::current().name() != Some(THREAD) {
			std::process::abort();
		}
	}));
}

/// Something that plays keys.
trait Keys {
	fn stroke(&mut self, key: Key, direction: Direction) -> Result<()>;
}

impl Keys for Enigo {
	fn stroke(&mut self, key: Key, direction: Direction) -> Result<()> {
		Ok(self.key(key, direction)?)
	}
}

#[cfg(target_os = "linux")]
use linux::{Connection, connect};

#[cfg(not(target_os = "linux"))]
type Connection = Enigo;

#[cfg(not(target_os = "linux"))]
fn connect() -> Result<Connection> {
	enigo()
}

/// Opens enigo. On Linux, it panics when the RemoteDesktop portal is missing or refused.
fn enigo() -> Result<Enigo> {
	let settings = enigo::Settings {
		open_prompt_to_get_permissions: true,
		..Default::default()
	};
	match std::panic::catch_unwind(|| Enigo::new(&settings)) {
		Ok(Ok(connection)) => Ok(connection),
		Ok(Err(error)) => bail!("{error}"),
		Err(_) => bail!("not available or refused"),
	}
}

type Job = (Vec<Key>, Stroke, oneshot::Sender<Result<()>>);

static WORKER: OnceLock<Mutex<mpsc::Sender<Job>>> = OnceLock::new();

fn worker() -> mpsc::Sender<Job> {
	WORKER
		.get_or_init(|| {
			let (sender, receiver) = mpsc::channel::<Job>();
			std::thread::Builder::new()
				.name(THREAD.into())
				.spawn(move || run(receiver))
				.expect("keyboard thread");
			Mutex::new(sender)
		})
		.lock()
		.unwrap()
		.clone()
}

fn run(receiver: mpsc::Receiver<Job>) {
	let mut open: Option<Connection> = None;
	for (keys, stroke, reply) in receiver {
		if open.is_none() {
			match connect() {
				Ok(connection) => open = Some(connection),
				Err(error) => {
					let _ = reply.send(Err(anyhow!("system keyboard: {error:#} ({HELP})")));
					continue;
				}
			}
		}
		let connection = open.as_mut().unwrap();
		let result = play(connection, &keys, stroke);
		if result.is_err() {
			// Connection maybe lost (session, portal): it will be made again.
			open = None;
		}
		let _ = reply.send(result);
	}
}

fn play(target: &mut impl Keys, keys: &[Key], stroke: Stroke) -> Result<()> {
	fn press(target: &mut impl Keys, keys: &[Key]) -> Result<()> {
		keys.iter().try_for_each(|k| target.stroke(*k, Direction::Press))
	}
	// Every key, even after an error: no stuck key.
	fn release(target: &mut impl Keys, keys: &[Key]) -> Result<()> {
		keys.iter()
			.rev()
			.map(|k| target.stroke(*k, Direction::Release))
			.fold(Ok(()), Result::and)
	}
	match stroke {
		Stroke::Press => press(target, keys),
		Stroke::Release => release(target, keys),
		Stroke::Click => {
			let pressed = press(target, keys);
			pressed.and(release(target, keys))
		}
	}
}

/// How keystrokes are sent, for the settings and bug reports. `None` where there is only one way.
pub fn status() -> Option<String> {
	#[cfg(target_os = "linux")]
	return Some(linux::status());
	#[cfg(not(target_os = "linux"))]
	None
}

/// Plays `keys` (modifiers first, main key last).
pub async fn send(keys: Vec<Key>, stroke: Stroke) -> Result<()> {
	let (reply, answer) = oneshot::channel();
	worker()
		.send((keys, stroke, reply))
		.map_err(|_| anyhow!("keyboard thread stopped"))?;
	answer.await.map_err(|_| anyhow!("keyboard thread stopped"))?
}

/// System key for a Blender event name.
pub fn key(name: &str) -> Option<Key> {
	let name = name.trim().to_uppercase();
	if let Some(c) = single_char(&name) {
		return Some(Key::Unicode(c));
	}
	if let Some(n) = name.strip_prefix("NUMPAD_").and_then(|d| d.parse::<u8>().ok()) {
		return numpad(n);
	}
	if let Some(n) = name.strip_prefix('F').and_then(|d| d.parse::<u8>().ok()) {
		return function(n);
	}
	Some(match name.as_str() {
		"ZERO" => Key::Unicode('0'),
		"ONE" => Key::Unicode('1'),
		"TWO" => Key::Unicode('2'),
		"THREE" => Key::Unicode('3'),
		"FOUR" => Key::Unicode('4'),
		"FIVE" => Key::Unicode('5'),
		"SIX" => Key::Unicode('6'),
		"SEVEN" => Key::Unicode('7'),
		"EIGHT" => Key::Unicode('8'),
		"NINE" => Key::Unicode('9'),
		"ESC" => Key::Escape,
		"TAB" => Key::Tab,
		"RET" => Key::Return,
		"SPACE" => Key::Space,
		"DEL" => Key::Delete,
		"BACK_SPACE" => Key::Backspace,
		"HOME" => Key::Home,
		"END" => Key::End,
		"PAGE_UP" => Key::PageUp,
		"PAGE_DOWN" => Key::PageDown,
		"UP_ARROW" => Key::UpArrow,
		"DOWN_ARROW" => Key::DownArrow,
		"LEFT_ARROW" => Key::LeftArrow,
		"RIGHT_ARROW" => Key::RightArrow,
		"LEFT_SHIFT" | "RIGHT_SHIFT" | "SHIFT" => Key::Shift,
		"LEFT_CTRL" | "RIGHT_CTRL" | "CTRL" => Key::Control,
		"LEFT_ALT" | "RIGHT_ALT" | "ALT" => Key::Alt,
		"OSKEY" => Key::Meta,
		"NUMPAD_PLUS" => Key::Add,
		"NUMPAD_MINUS" => Key::Subtract,
		"NUMPAD_ASTERIX" => Key::Multiply,
		"NUMPAD_SLASH" => Key::Divide,
		"NUMPAD_PERIOD" => Key::Decimal,
		"NUMPAD_ENTER" => numpad_enter()?,
		"MINUS" => Key::Unicode('-'),
		"PERIOD" => Key::Unicode('.'),
		"COMMA" => Key::Unicode(','),
		"SLASH" => Key::Unicode('/'),
		"ACCENT_GRAVE" => Key::Unicode('`'),
		"SEMI_COLON" => Key::Unicode(';'),
		"QUOTE" => Key::Unicode('\''),
		"LEFT_BRACKET" => Key::Unicode('['),
		"RIGHT_BRACKET" => Key::Unicode(']'),
		"BACK_SLASH" => Key::Unicode('\\'),
		"EQUAL" => Key::Unicode('='),
		_ => return None,
	})
}

fn single_char(name: &str) -> Option<char> {
	let mut chars = name.chars();
	let c = chars.next()?;
	(chars.next().is_none() && c.is_ascii_alphabetic()).then(|| c.to_ascii_lowercase())
}

fn function(n: u8) -> Option<Key> {
	Some(match n {
		1 => Key::F1,
		2 => Key::F2,
		3 => Key::F3,
		4 => Key::F4,
		5 => Key::F5,
		6 => Key::F6,
		7 => Key::F7,
		8 => Key::F8,
		9 => Key::F9,
		10 => Key::F10,
		11 => Key::F11,
		12 => Key::F12,
		_ => return None,
	})
}

#[cfg(not(target_os = "macos"))]
fn numpad(n: u8) -> Option<Key> {
	Some(match n {
		0 => Key::Numpad0,
		1 => Key::Numpad1,
		2 => Key::Numpad2,
		3 => Key::Numpad3,
		4 => Key::Numpad4,
		5 => Key::Numpad5,
		6 => Key::Numpad6,
		7 => Key::Numpad7,
		8 => Key::Numpad8,
		9 => Key::Numpad9,
		_ => return None,
	})
}

/// macOS: virtual codes kVK_ANSI_Keypad0…9 (Carbon, Events.h).
#[cfg(target_os = "macos")]
fn numpad(n: u8) -> Option<Key> {
	const CODES: [u32; 10] = [0x52, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5B, 0x5C];
	CODES.get(usize::from(n)).map(|c| Key::Other(*c))
}

#[cfg(target_os = "linux")]
fn numpad_enter() -> Option<Key> {
	Some(Key::Other(0xff8d)) // XK_KP_Enter
}

#[cfg(target_os = "macos")]
fn numpad_enter() -> Option<Key> {
	Some(Key::Other(0x4C)) // kVK_ANSI_KeypadEnter
}

#[cfg(target_os = "windows")]
fn numpad_enter() -> Option<Key> {
	Some(Key::Return)
}

/// Full combination: modifiers then main key.
pub fn combo(name: &str, ctrl: bool, shift: bool, alt: bool, oskey: bool) -> Result<Vec<Key>> {
	let Some(main) = key(name) else {
		bail!("unknown key: {name}")
	};
	let mut keys = Vec::new();
	for (on, modifier) in [
		(ctrl, Key::Control),
		(shift, Key::Shift),
		(alt, Key::Alt),
		(oskey, Key::Meta),
	] {
		if on && modifier != main {
			keys.push(modifier);
		}
	}
	keys.push(main);
	Ok(keys)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn blender_names() {
		assert_eq!(key("x"), Some(Key::Unicode('x')));
		assert_eq!(key("ESC"), Some(Key::Escape));
		assert_eq!(key("F5"), Some(Key::F5));
		assert_eq!(key("NUMPAD_PLUS"), Some(Key::Add));
		assert_eq!(key("ZERO"), Some(Key::Unicode('0')));
		assert_eq!(key("SEMI_COLON"), Some(Key::Unicode(';')));
		assert_eq!(key("BACK_SLASH"), Some(Key::Unicode('\\')));
		assert_eq!(key("LEFT_BRACKET"), Some(Key::Unicode('[')));
		assert!(key("NUMPAD_7").is_some());
		assert!(key("FOO").is_none());
		assert!(key("F13").is_none());
	}

	#[test]
	fn combination() {
		assert_eq!(
			combo("Z", true, true, false, false).unwrap(),
			[Key::Control, Key::Shift, Key::Unicode('z')]
		);
		assert_eq!(
			combo("LEFT_SHIFT", false, true, false, false).unwrap(),
			[Key::Shift],
			"no duplicate Shift"
		);
		assert!(combo("FOO", false, false, false, false).is_err());
	}
}
