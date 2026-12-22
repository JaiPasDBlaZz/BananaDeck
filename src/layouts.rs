//! Stream Deck models: the Blender pages are designed for the XL (8 × 4) and adapted to
//! the smaller models. Pure part.
//!
//! The keys every page shares keep a fixed place (Toggle mode on the left, modifiers, Save
//! and Undo / Redo at the bottom); the other slots take the page's own keys in XL order.
//! Keys that do not fit are left out. The Editor key, first key of every XL page, stays on
//! the XL: the smaller models keep their few slots for the page's keys.

use serde_json::Value;

/// XL slots of the keys shared by every page: Esc, Toggle mode, Shift, Ctrl, Alt, Save,
/// Undo, Redo.
const SHARED: [usize; 8] = [ESC, TOGGLE, SHIFT, CTRL, ALT, SAVE, UNDO, REDO];
const ESC: usize = 7;
const TOGGLE: usize = 8;
const SHIFT: usize = 16;
const CTRL: usize = 24;
const ALT: usize = 25;
const SAVE: usize = 29;
const UNDO: usize = 30;
const REDO: usize = 31;

/// XL slot of the Editor key, on every page.
pub const EDITOR: usize = 0;

/// XL slots holding the same key on every page (`SHARED` without Esc, which a page may
/// replace with a key of its own).
pub const ON_EVERY_PAGE: [usize; 7] = [TOGGLE, SHIFT, CTRL, ALT, SAVE, UNDO, REDO];

/// Puts the shared keys of the `reference` XL page at their place on `page`. A page key in
/// the way moves to the first free slot; Esc is only added on an empty slot.
pub fn place_shared_keys(page: &mut Value, reference: &Value) {
	let Some(keys) = page["keys"].as_array_mut() else {
		return;
	};
	let mut moved = Vec::new();
	for slot in SHARED {
		let shared = &reference["keys"][slot];
		if keys[slot]["settings"] == shared["settings"] || (slot == ESC && !keys[slot].is_null()) {
			continue;
		}
		let previous = std::mem::replace(&mut keys[slot], shared.clone());
		if !previous.is_null() {
			moved.push(previous);
		}
	}
	for mut key in moved {
		let free = (0..keys.len()).find(|i| keys[*i].is_null() && !SHARED.contains(i));
		let Some(free) = free else { return };
		key["context"] = Value::String(format!("Keypad.{free}.0"));
		keys[free] = key;
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
	Xl,
	Standard,
	Mini,
	Plus,
	Neo,
}

/// A slot of the adapted page: an XL key, or the next page key.
#[derive(Clone, Copy)]
enum Slot {
	Fixed(usize),
	Free,
}

use Slot::{Fixed, Free};

impl Layout {
	pub const ALL: [Layout; 5] = [Layout::Xl, Layout::Standard, Layout::Mini, Layout::Plus, Layout::Neo];

	/// Model of a connected device (host `type` and key grid); `None`: unknown model.
	pub fn of_device(device_type: u8, rows: u8, columns: u8) -> Option<Layout> {
		Some(match (rows, columns) {
			(4, 8) => Layout::Xl,
			(3, 5) => Layout::Standard,
			(2, 3) => Layout::Mini,
			(2, 4) if device_type == 9 => Layout::Neo,
			(2, 4) => Layout::Plus,
			_ => return None,
		})
	}

	/// Suffix of the Elgato profile: “Blender XL”, “Blender Plus”…
	pub fn suffix(self) -> &'static str {
		match self {
			Layout::Xl => "XL",
			Layout::Standard => "Standard",
			Layout::Mini => "Mini",
			Layout::Plus => "Plus",
			Layout::Neo => "Neo",
		}
	}

	/// Elgato `DeviceType` (manifest `Profiles`).
	pub fn device_type(self) -> u8 {
		match self {
			Layout::Standard => 0,
			Layout::Mini => 1,
			Layout::Xl => 2,
			Layout::Plus => 7,
			Layout::Neo => 9,
		}
	}

	/// Elgato model id written in the profile package.
	pub fn model(self) -> &'static str {
		match self {
			Layout::Standard => "20GBA9901",
			Layout::Mini => "20GAI9901",
			Layout::Xl => "20GAT9901",
			Layout::Plus => "20GBD9901",
			Layout::Neo => "20GBJ9901",
		}
	}

	/// Model of a profile: every revision of a Stream Deck shares the start of its id.
	pub fn of_model(model: &str) -> Option<Layout> {
		let start = model.get(..5)?;
		if start == "20GAA" {
			return Some(Layout::Standard); // before the MK.2
		}
		Layout::ALL.into_iter().find(|l| l.model().starts_with(start))
	}

	pub fn columns(self) -> usize {
		match self {
			Layout::Xl => 8,
			Layout::Standard => 5,
			Layout::Mini => 3,
			Layout::Plus | Layout::Neo => 4,
		}
	}

	/// Dials (OpenDeck `sliders`).
	pub fn encoders(self) -> usize {
		if self == Layout::Plus { 4 } else { 0 }
	}

	fn slots(self) -> Vec<Slot> {
		match self {
			Layout::Xl => (0..32).map(Fixed).collect(),
			Layout::Standard => [
				[Fixed(TOGGLE), Free, Free, Free, Free],
				[Free, Free, Free, Free, Fixed(SAVE)],
				[Fixed(SHIFT), Fixed(CTRL), Fixed(ALT), Fixed(UNDO), Fixed(REDO)],
			]
			.concat(),
			Layout::Mini => vec![Fixed(TOGGLE), Free, Free, Fixed(SHIFT), Fixed(UNDO), Fixed(REDO)],
			Layout::Plus | Layout::Neo => vec![
				Fixed(TOGGLE),
				Free,
				Free,
				Free,
				Fixed(SHIFT),
				Fixed(CTRL),
				Fixed(UNDO),
				Fixed(REDO),
			],
		}
	}

	pub fn keys(self) -> usize {
		self.slots().len()
	}

	/// Keys of an XL page placed for this model (`null`: empty slot).
	pub fn adapt(self, xl: &[Value]) -> Vec<Value> {
		let get = |i: usize| xl.get(i).cloned().unwrap_or(Value::Null);
		let editor = |key: &Value| key["action"]["uuid"] == crate::ids::ACTION_EDITOR;
		let mut own = (0..xl.len())
			.filter(|i| !SHARED.contains(i))
			.map(get)
			.filter(|k| !k.is_null() && !editor(k));
		self.slots()
			.into_iter()
			.map(|slot| match slot {
				Fixed(i) => get(i),
				Free => own.next().unwrap_or(Value::Null),
			})
			.collect()
	}

	/// Dials of a page for this model (`null`: empty); none on a model without dials.
	pub fn dials(self, page: &Value) -> Vec<Value> {
		(0..self.encoders()).map(|i| page["sliders"][i].clone()).collect()
	}

	/// OpenDeck page (`{keys, sliders, infobars}`) of an XL page, with each key's
	/// `context` renumbered.
	pub fn adapt_opendeck_page(self, page: &Value) -> Value {
		let xl = page["keys"].as_array().cloned().unwrap_or_default();
		let keys: Vec<Value> = self
			.adapt(&xl)
			.into_iter()
			.enumerate()
			.map(|(i, mut key)| {
				if let Some(k) = key.as_object_mut() {
					k.insert("context".into(), Value::String(format!("Keypad.{i}.0")));
				}
				key
			})
			.collect();
		serde_json::json!({
			"infobars": [],
			"keys": keys,
			"sliders": self.dials(page),
		})
	}
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use super::*;

	fn xl_page() -> Vec<Value> {
		(0..32)
			.map(|i| if i == 4 { Value::Null } else { json!({"id": i}) })
			.collect()
	}

	#[test]
	fn models_are_recognised() {
		assert_eq!(Layout::of_device(2, 4, 8), Some(Layout::Xl));
		assert_eq!(Layout::of_device(0, 3, 5), Some(Layout::Standard));
		assert_eq!(Layout::of_device(7, 2, 4), Some(Layout::Plus));
		assert_eq!(Layout::of_device(9, 2, 4), Some(Layout::Neo));
		assert_eq!(Layout::of_device(1, 2, 3), Some(Layout::Mini));
		assert_eq!(Layout::of_device(5, 1, 3), None, "pedal");
		assert_eq!(Layout::of_model("20GAA9902"), Some(Layout::Standard));
		assert_eq!(Layout::of_model("?"), None);
		for layout in Layout::ALL {
			assert_eq!(Layout::of_model(layout.model()), Some(layout));
			assert_eq!(layout.keys() % layout.columns(), 0);
		}
	}

	#[test]
	fn shared_keys_keep_their_place() {
		let ids = |keys: Vec<Value>| keys.iter().map(|k| k["id"].as_i64().unwrap_or(-1)).collect::<Vec<_>>();
		assert_eq!(ids(Layout::Xl.adapt(&xl_page())), ids(xl_page()), "XL unchanged");
		assert_eq!(ids(Layout::Plus.adapt(&xl_page())), vec![8, 0, 1, 2, 16, 24, 30, 31]);
		assert_eq!(
			ids(Layout::Standard.adapt(&xl_page())),
			vec![8, 0, 1, 2, 3, 5, 6, 9, 10, 29, 16, 24, 25, 30, 31]
		);
		assert_eq!(ids(Layout::Mini.adapt(&xl_page())), vec![8, 0, 1, 16, 30, 31]);
		// The Editor key stays on the XL.
		let mut with_editor = xl_page();
		with_editor[EDITOR] = json!({"id": 0, "action": {"uuid": crate::ids::ACTION_EDITOR}});
		assert_eq!(ids(Layout::Xl.adapt(&with_editor))[EDITOR], 0);
		assert_eq!(ids(Layout::Mini.adapt(&with_editor)), vec![8, 1, 2, 16, 30, 31]);
		// A page with few keys: empty slots stay empty.
		let mut sparse = vec![Value::Null; 32];
		sparse[8] = json!({"id": 8});
		assert_eq!(ids(Layout::Plus.adapt(&sparse)), vec![8, -1, -1, -1, -1, -1, -1, -1]);
	}

	#[test]
	fn shared_keys_are_placed_on_every_page() {
		let key = |id: usize| json!({"context": format!("Keypad.{id}.0"), "settings": {"id": id}});
		let reference = json!({"keys": (0..32).map(key).collect::<Vec<_>>()});
		// A page key on the Ctrl slot, and its own key instead of Esc.
		let mut keys = vec![Value::Null; 32];
		keys[0] = json!({"settings": {"id": "own"}});
		keys[ESC] = json!({"settings": {"id": "not esc"}});
		keys[CTRL] = json!({"context": "Keypad.24.0", "settings": {"id": "draw"}});
		let mut page = json!({ "keys": keys });
		place_shared_keys(&mut page, &reference);
		for slot in ON_EVERY_PAGE {
			assert_eq!(page["keys"][slot], reference["keys"][slot]);
		}
		assert_eq!(page["keys"][0]["settings"]["id"], "own");
		assert_eq!(page["keys"][ESC]["settings"]["id"], "not esc");
		assert_eq!(
			page["keys"][1]["settings"]["id"], "draw",
			"moved to the first free slot"
		);
		assert_eq!(page["keys"][1]["context"], "Keypad.1.0");
		let once = page.clone();
		place_shared_keys(&mut page, &reference);
		assert_eq!(page, once, "nothing moves the second time");
	}

	#[test]
	fn opendeck_page_is_renumbered() {
		let page = json!({"keys": [null, {"context": "Keypad.1.0"}, null, null, null, null, null, null,
			{"context": "Keypad.8.0", "settings": {"mode": ""}}], "sliders": [{"context": "Encoder.0.0"}]});
		let plus = Layout::Plus.adapt_opendeck_page(&page);
		assert_eq!(plus["keys"].as_array().unwrap().len(), 8);
		assert_eq!(plus["keys"][0]["settings"]["mode"], "");
		assert_eq!(plus["keys"][0]["context"], "Keypad.0.0");
		assert_eq!(plus["keys"][1]["context"], "Keypad.1.0");
		assert_eq!(
			plus["sliders"],
			json!([{"context": "Encoder.0.0"}, null, null, null]),
			"dial kept"
		);
		assert_eq!(Layout::Xl.adapt_opendeck_page(&page)["sliders"], json!([]));
	}
}
