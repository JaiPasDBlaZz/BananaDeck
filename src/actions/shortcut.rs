//! Shortcut action: a key combination, played in two ways.
//!
//! - `clavier` (keyboard, default): a real keystroke sent to the system (enigo), like
//!   the old “input simulation”: also works during a modal operator (Esc, X/Y/Z during
//!   a move) and can be held (Shift, Ctrl…). Blender must have focus.
//! - `blender`: `keymap.run` through the bridge: the current mode's shortcut is resolved
//!   and run in Blender, without focus or system permission, but not during a modal.

use std::collections::HashSet;
use std::sync::Mutex;

use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::keyboard::{self, Stroke};
use crate::render::{BG, BORDER, Key, MUTED, TEXT};
use crate::store::{Command, KeyLogic, View, Visual};
use crate::{hub, icons, ids};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Via {
	#[default]
	#[serde(rename = "clavier")] // stored value, kept for existing profiles
	Keyboard,
	Blender,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
	/// Blender event name: `F`, `TAB`, `NUMPAD_7`, `ESC`, `LEFT_SHIFT`…
	pub key: String,
	pub ctrl: bool,
	pub shift: bool,
	pub alt: bool,
	pub oskey: bool,
	pub via: Via,
	/// Keyboard only: keep the key down as long as the deck key is.
	pub hold: bool,
	/// Blender only: switch to this mode before resolving the shortcut.
	pub mode: String,
	/// Label, empty: the combination.
	pub label: String,
	/// Forced icon, caption hidden (#37).
	#[serde(flatten)]
	pub look: icons::Look,
}

/// System key name per OS: Cmd (macOS), Win (Windows), Super (Linux).
pub const OSKEY: &str = if cfg!(target_os = "macos") {
	"Cmd"
} else if cfg!(windows) {
	"Win"
} else {
	"Super"
};

/// Readable label of a combination: “Ctrl Shift Z”, “Num 7”, “Esc”.
pub fn shortcut_text(s: &Settings) -> String {
	let mut parts: Vec<String> = Vec::new();
	for (on, name) in [(s.ctrl, "Ctrl"), (s.shift, "Shift"), (s.alt, "Alt"), (s.oskey, OSKEY)] {
		if on {
			parts.push(name.into());
		}
	}
	let key = s.key.trim().to_uppercase();
	let main = match key.as_str() {
		"ESC" => "Esc".into(),
		"DEL" => "Del".into(),
		"TAB" => "Tab".into(),
		"RET" => "Enter".into(),
		"SPACE" => "Space".into(),
		"BACK_SPACE" => "Backspace".into(),
		"LEFT_SHIFT" | "RIGHT_SHIFT" => "Shift".into(),
		"LEFT_CTRL" | "RIGHT_CTRL" => "Ctrl".into(),
		"LEFT_ALT" | "RIGHT_ALT" => "Alt".into(),
		"OSKEY" => OSKEY.into(),
		"UP_ARROW" => "↑".into(),
		"DOWN_ARROW" => "↓".into(),
		"LEFT_ARROW" => "←".into(),
		"RIGHT_ARROW" => "→".into(),
		"PAGE_UP" => "Pg ↑".into(),
		"PAGE_DOWN" => "Pg ↓".into(),
		"HOME" => "Home".into(),
		"END" => "End".into(),
		"ZERO" => "0".into(),
		"ONE" => "1".into(),
		"TWO" => "2".into(),
		"THREE" => "3".into(),
		"FOUR" => "4".into(),
		"FIVE" => "5".into(),
		"SIX" => "6".into(),
		"SEVEN" => "7".into(),
		"EIGHT" => "8".into(),
		"NINE" => "9".into(),
		"MINUS" => "-".into(),
		"PERIOD" => ".".into(),
		"COMMA" => ",".into(),
		"SLASH" => "/".into(),
		"ACCENT_GRAVE" => "`".into(),
		"SEMI_COLON" => ";".into(),
		"QUOTE" => "'".into(),
		"LEFT_BRACKET" => "[".into(),
		"RIGHT_BRACKET" => "]".into(),
		"BACK_SLASH" => "\\".into(),
		"EQUAL" => "=".into(),
		"NUMPAD_PLUS" => "Num +".into(),
		"NUMPAD_MINUS" => "Num −".into(),
		"NUMPAD_ASTERIX" => "Num *".into(),
		"NUMPAD_SLASH" => "Num /".into(),
		"NUMPAD_PERIOD" => "Num .".into(),
		"NUMPAD_ENTER" => "Num Enter".into(),
		k if k.starts_with("NUMPAD_") => format!("Num {}", &k[7..]),
		k => k.to_owned(),
	};
	if !parts.contains(&main) {
		parts.push(main);
	}
	parts.join(" ")
}

pub struct ShortcutKey {
	settings: Settings,
	held: bool,
}

impl ShortcutKey {
	pub fn new(settings: Settings, held: bool) -> Self {
		Self { settings, held }
	}
}

impl KeyLogic for ShortcutKey {
	fn auto_icon(&self) -> Option<&'static str> {
		let s = &self.settings;
		icons::for_shortcut(&s.key, s.ctrl, s.shift, s.alt, s.oskey, &s.mode).and_then(|i| i.name())
	}

	fn paths(&self) -> Vec<String> {
		Vec::new()
	}

	fn render(&self, view: &View) -> Visual {
		let s = &self.settings;
		let combo = shortcut_text(s);
		let label = if s.label.trim().is_empty() {
			None
		} else {
			Some(s.label.trim())
		};
		let detail = match (s.hold, self.held, label) {
			(true, true, _) => "held".to_owned(),
			(true, false, _) => "hold".to_owned(),
			(false, _, Some(_)) => combo.clone(),
			(false, _, None) => if s.via == Via::Blender {
				"in Blender"
			} else {
				"shortcut"
			}
			.to_owned(),
		};
		let art = icons::for_shortcut(&s.key, s.ctrl, s.shift, s.alt, s.oskey, &s.mode);
		// Forced icon: it also replaces a letter (X, Shift…).
		let art = if s.look.icon.trim().is_empty() {
			art
		} else {
			s.look
				.art(art.filter(|a| !matches!(a.glyph, icons::Glyph::Letter(_))), icons::KEY)
		};
		let letter = match art.as_ref().map(|a| &a.glyph) {
			Some(icons::Glyph::Letter(text)) => Some((*text, art.as_ref().unwrap().color)),
			_ => None,
		};
		let art = art.filter(|_| letter.is_none());
		// Offline: only the Blender mode depends on it.
		let dim = s.via == Via::Blender && !view.online;
		let image = Key {
			bg: if self.held { "#2E3037" } else { BG },
			border: if self.held { "#E6E7EA" } else { BORDER },
			fg: if self.held { "#FFFFFF" } else { TEXT },
			big: Some(
				label
					.or(letter.map(|l| l.0))
					.unwrap_or(if combo.is_empty() { "?" } else { &combo }),
			),
			big_color: letter.filter(|_| label.is_none() && !self.held).map(|l| l.1),
			art: art.as_ref(),
			label: s.look.detail(Some(&detail)),
			label_color: Some(MUTED),
			opacity: if dim { 0.5 } else { 1.0 },
			..Default::default()
		};
		Visual {
			title: None,
			image: Some(image.data_url()),
		}
	}

	/// Blender mode only: keyboard mode is played directly by the action.
	fn press(&self, view: &View) -> Option<Command> {
		let s = &self.settings;
		if s.via != Via::Blender || !view.online || s.key.trim().is_empty() {
			return None;
		}
		let mut params = json!({
			"type": s.key.trim().to_uppercase(),
			"ctrl": s.ctrl, "shift": s.shift, "alt": s.alt, "oskey": s.oskey,
		});
		if !s.mode.is_empty() {
			params["mode"] = json!(crate::modes::command_id(&s.mode));
		}
		Some(Command {
			op: "keymap.run".into(),
			params,
		})
	}
}

#[derive(Default)]
pub struct ShortcutAction {
	/// Deck keys currently holding a keyboard key down.
	held: Mutex<HashSet<String>>,
}

impl ShortcutAction {
	async fn show(&self, instance: &Instance, settings: &Settings) {
		let held = self.held.lock().unwrap().contains(&instance.instance_id);
		hub::show(
			&instance.instance_id,
			Box::new(ShortcutKey::new(settings.clone(), held)),
		)
		.await;
	}
}

/// A key of the deck is holding its keystroke down (Shift, Ctrl…).
pub fn holding() -> bool {
	HOLDING.load(std::sync::atomic::Ordering::SeqCst) > 0
}

static HOLDING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Sends the keystroke without holding the next events back.
fn stroke(instance: &Instance, settings: &Settings, stroke: Stroke) {
	let id = instance.instance_id.clone();
	let settings = settings.clone();
	hub::in_order(&instance.instance_id, async move {
		let keys = keyboard::combo(
			&settings.key,
			settings.ctrl,
			settings.shift,
			settings.alt,
			settings.oskey,
		);
		let result = match keys {
			Ok(keys) => keyboard::send(keys, stroke).await,
			Err(error) => Err(error),
		};
		if let Err(error) = result {
			log::warn!("shortcut {}: {error:#}", shortcut_text(&settings));
			hub::alert(&id).await;
		}
	});
}

#[async_trait]
impl Action for ShortcutAction {
	const UUID: &'static str = ids::ACTION_SHORTCUT;
	type Settings = Settings;

	async fn will_appear(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		self.show(instance, settings).await;
		Ok(())
	}

	async fn did_receive_settings(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		self.show(instance, settings).await;
		Ok(())
	}

	/// A held key that disappears (page change) is released.
	async fn will_disappear(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		if self.held.lock().unwrap().remove(&instance.instance_id) {
			HOLDING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
			stroke(instance, settings, Stroke::Release);
		}
		hub::hide(&instance.instance_id);
		Ok(())
	}

	async fn key_down(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		if settings.via == Via::Keyboard && settings.hold {
			if self.held.lock().unwrap().insert(instance.instance_id.clone()) {
				HOLDING.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
			}
			stroke(instance, settings, Stroke::Press);
			self.show(instance, settings).await;
		}
		Ok(())
	}

	async fn key_up(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		match (settings.via, settings.hold) {
			(Via::Blender, _) => {
				hub::press_later(&instance.instance_id);
			}
			(Via::Keyboard, false) => stroke(instance, settings, Stroke::Click),
			(Via::Keyboard, true) => {
				if self.held.lock().unwrap().remove(&instance.instance_id) {
					HOLDING.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
				}
				stroke(instance, settings, Stroke::Release);
				self.show(instance, settings).await;
			}
		}
		Ok(())
	}

	/// Catalogs and bridge state for the inspector (see `catalog`).
	async fn send_to_plugin(&self, instance: &Instance, _: &Settings, payload: &Value) -> OpenActionResult<()> {
		crate::catalog::relay(instance, payload).await
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::bridge::Values;

	fn s(key: &str) -> Settings {
		Settings {
			key: key.into(),
			..Default::default()
		}
	}

	#[test]
	fn labels() {
		assert_eq!(
			shortcut_text(&Settings {
				ctrl: true,
				shift: true,
				..s("z")
			}),
			"Ctrl Shift Z"
		);
		assert_eq!(shortcut_text(&s("NUMPAD_7")), "Num 7");
		assert_eq!(shortcut_text(&s("ESC")), "Esc");
		assert_eq!(
			shortcut_text(&Settings {
				shift: true,
				..s("LEFT_SHIFT")
			}),
			"Shift"
		);
	}

	#[test]
	fn blender_goes_through_keymap_run() {
		let v = Values::new();
		let view = View {
			values: &v,
			online: true,
		};
		let k = ShortcutKey::new(
			Settings {
				via: Via::Blender,
				shift: true,
				mode: "SCULPT".into(),
				..s("f")
			},
			false,
		);
		let c = k.press(&view).unwrap();
		assert_eq!(c.op, "keymap.run");
		assert_eq!(
			c.params,
			json!({"type": "F", "ctrl": false, "shift": true, "alt": false, "oskey": false, "mode": "SCULPT"})
		);
		assert!(
			ShortcutKey::new(s("f"), false).press(&view).is_none(),
			"the keyboard does not go through the bridge"
		);
	}

	#[test]
	fn held_rendering() {
		use base64::Engine;
		let v = Values::new();
		let view = View {
			values: &v,
			online: false,
		};
		let k = ShortcutKey::new(
			Settings {
				hold: true,
				shift: true,
				..s("LEFT_SHIFT")
			},
			true,
		);
		let url = k.render(&view).image.unwrap();
		let svg = String::from_utf8(
			base64::engine::general_purpose::STANDARD
				.decode(url.split_once(',').unwrap().1)
				.unwrap(),
		)
		.unwrap();
		assert!(
			svg.contains("held") && svg.contains(r#"opacity="1""#),
			"the keyboard works without Blender"
		);
	}
}
