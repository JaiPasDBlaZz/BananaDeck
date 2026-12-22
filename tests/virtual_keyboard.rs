//! The virtual keyboard method against a small compositor, which keeps what it receives.
#![cfg(target_os = "linux")]

use std::fs::File;
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use banana_deck::keyboard::{self, linux};
use enigo::Direction::{Press, Release};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::server::{
	zwp_virtual_keyboard_manager_v1::{self, ZwpVirtualKeyboardManagerV1 as Manager},
	zwp_virtual_keyboard_v1::{self, ZwpVirtualKeyboardV1 as VirtualKeyboard},
};
use wayland_server::backend::ClientData;
use wayland_server::protocol::{wl_keyboard, wl_seat};
use wayland_server::{Client, DataInit, Dispatch, Display, DisplayHandle, GlobalDispatch, New, Resource};
use xkbcommon::xkb;

const SHIFT: u32 = 1;
const CTRL: u32 = 4;

#[derive(Clone, Debug, PartialEq)]
enum Received {
	Keymap(String),
	/// Linux key number, pressed, and modifiers when it arrives.
	Key(u32, bool, u32),
}

#[derive(Default)]
struct Compositor {
	/// Layout of its keyboard; `None`: no keyboard.
	layout: Option<String>,
	modifiers: u32,
	received: Arc<Mutex<Vec<Received>>>,
}

struct NoData;
impl ClientData for NoData {}

impl GlobalDispatch<wl_seat::WlSeat, ()> for Compositor {
	fn bind(
		state: &mut Self,
		_: &DisplayHandle,
		_: &Client,
		seat: New<wl_seat::WlSeat>,
		_: &(),
		init: &mut DataInit<'_, Self>,
	) {
		let seat = init.init(seat, ());
		seat.capabilities(match state.layout {
			Some(_) => wl_seat::Capability::Keyboard,
			None => wl_seat::Capability::empty(),
		});
	}
}

impl Dispatch<wl_seat::WlSeat, ()> for Compositor {
	fn request(
		state: &mut Self,
		_: &Client,
		seat: &wl_seat::WlSeat,
		request: wl_seat::Request,
		_: &(),
		_: &DisplayHandle,
		init: &mut DataInit<'_, Self>,
	) {
		if let wl_seat::Request::GetKeyboard { id } = request {
			let keyboard = init.init(id, ());
			let Some(layout) = &state.layout else {
				seat.post_error(wl_seat::Error::MissingCapability, "no keyboard");
				return;
			};
			let text = format!("{layout}\0");
			let fd = rustix::fs::memfd_create("keymap", rustix::fs::MemfdFlags::CLOEXEC).unwrap();
			let file = File::from(fd);
			file.write_all_at(text.as_bytes(), 0).unwrap();
			let format = wl_keyboard::KeymapFormat::XkbV1;
			keyboard.keymap(format, file.as_fd(), text.len() as u32);
		}
	}
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Compositor {
	fn request(
		_: &mut Self,
		_: &Client,
		_: &wl_keyboard::WlKeyboard,
		_: wl_keyboard::Request,
		_: &(),
		_: &DisplayHandle,
		_: &mut DataInit<'_, Self>,
	) {
	}
}

impl GlobalDispatch<Manager, ()> for Compositor {
	fn bind(_: &mut Self, _: &DisplayHandle, _: &Client, manager: New<Manager>, _: &(), init: &mut DataInit<'_, Self>) {
		init.init(manager, ());
	}
}

impl Dispatch<Manager, ()> for Compositor {
	fn request(
		_: &mut Self,
		_: &Client,
		_: &Manager,
		request: zwp_virtual_keyboard_manager_v1::Request,
		_: &(),
		_: &DisplayHandle,
		init: &mut DataInit<'_, Self>,
	) {
		if let zwp_virtual_keyboard_manager_v1::Request::CreateVirtualKeyboard { id, .. } = request {
			init.init(id, ());
		}
	}
}

impl Dispatch<VirtualKeyboard, ()> for Compositor {
	fn request(
		state: &mut Self,
		_: &Client,
		_: &VirtualKeyboard,
		request: zwp_virtual_keyboard_v1::Request,
		_: &(),
		_: &DisplayHandle,
		_: &mut DataInit<'_, Self>,
	) {
		use zwp_virtual_keyboard_v1::Request;
		let received = match request {
			Request::Keymap { fd, size, .. } => {
				let mut bytes = vec![0; size as usize];
				File::from(fd).read_exact_at(&mut bytes, 0).unwrap();
				assert_eq!(bytes.pop(), Some(0));
				Received::Keymap(String::from_utf8(bytes).unwrap())
			}
			Request::Modifiers { mods_depressed, .. } => {
				state.modifiers = mods_depressed;
				return;
			}
			Request::Key {
				key, state: pressed, ..
			} => Received::Key(key, pressed == 1, state.modifiers),
			_ => return,
		};
		state.received.lock().unwrap().push(received);
	}
}

/// A compositor with this keyboard layout, on a thread, and the client's end of the socket.
fn compositor(layout: Option<&str>, manager: bool) -> (UnixStream, Arc<Mutex<Vec<Received>>>) {
	let (ours, theirs) = UnixStream::pair().unwrap();
	let mut state = Compositor {
		layout: layout.map(text),
		..Default::default()
	};
	let received = state.received.clone();
	std::thread::spawn(move || {
		let mut display = Display::<Compositor>::new().unwrap();
		let mut handle = display.handle();
		handle.create_global::<Compositor, wl_seat::WlSeat, ()>(7, ());
		if manager {
			handle.create_global::<Compositor, Manager, ()>(1, ());
		}
		handle.insert_client(ours, Arc::new(NoData)).unwrap();
		loop {
			display.dispatch_clients(&mut state).unwrap();
			display.flush_clients().unwrap();
			std::thread::sleep(Duration::from_millis(1));
		}
	});
	(theirs, received)
}

fn text(layout: &str) -> String {
	let keymap = linux::named(layout, "").unwrap();
	keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1)
}

fn combo(keyboard: &mut linux::Wayland, name: &str, ctrl: bool, shift: bool) {
	let keys = keyboard::combo(name, ctrl, shift, false, false).unwrap();
	keys.iter().for_each(|k| keyboard.stroke(*k, Press).unwrap());
	keys.iter().rev().for_each(|k| keyboard.stroke(*k, Release).unwrap());
}

#[test]
fn keys_and_modifiers_arrive_once_in_order() {
	let (stream, received) = compositor(Some("us"), true);
	let mut keyboard = linux::Wayland::on_stream(stream).unwrap();
	combo(&mut keyboard, "TAB", false, false);
	combo(&mut keyboard, "Z", true, true);
	use Received::{Key, Keymap};
	assert_eq!(
		*received.lock().unwrap(),
		[
			Keymap(text("us")),
			Key(15, true, 0),
			Key(15, false, 0),
			Key(29, true, 0),
			Key(42, true, CTRL),
			Key(44, true, CTRL | SHIFT),
			Key(44, false, CTRL | SHIFT),
			Key(42, false, CTRL | SHIFT),
			Key(29, false, CTRL),
		]
	);
}

#[test]
fn uses_the_layout_of_the_real_keyboard() {
	let (stream, received) = compositor(Some("fr"), true);
	let mut keyboard = linux::Wayland::on_stream(stream).unwrap();
	combo(&mut keyboard, "Z", true, false);
	let received = received.lock().unwrap();
	assert_eq!(received[0], Received::Keymap(text("fr")));
	// Z is where W is on a US keyboard (17).
	assert_eq!(received[2], Received::Key(17, true, CTRL));
}

#[test]
fn works_without_a_real_keyboard() {
	let (stream, received) = compositor(None, true);
	let mut keyboard = linux::Wayland::on_stream(stream).unwrap();
	combo(&mut keyboard, "ESC", false, false);
	assert!(received.lock().unwrap().contains(&Received::Key(1, true, 0)));
}

#[test]
fn not_offered() {
	let (stream, _) = compositor(Some("us"), false);
	let error = linux::Wayland::on_stream(stream).err().unwrap();
	assert_eq!(error.to_string(), "not offered by this desktop");
}
