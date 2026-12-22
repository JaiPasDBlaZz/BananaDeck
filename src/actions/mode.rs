//! Mode action: one key per Blender mode (or “current mode”).
//!
//! Watches `mode` (`bpy.context.mode`) and `active_object.type`. The key of the active
//! mode lights up in the mode color; a mode not possible with the active object is
//! greyed out. Press: `mode.set`.
//!
//! With no mode chosen (“Toggle mode” key), the key shows the current mode and is
//! exactly a Tab key: it presses Tab when the key goes down and releases it when the
//! key comes up, so
//! Blender does whatever Tab does in the user's keymap (mode pie menu, Edit toggle…),
//! holding included. Blender must have focus, as for keyboard shortcuts.

use std::collections::HashSet;
use std::sync::Mutex;

use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::icons::Icon;
use crate::keyboard::{self, Stroke};
use crate::modes::{self, Mode};
use crate::render::{self, BG, BORDER, Key, ON_ACCENT};
use crate::store::{Command, KeyLogic, View, Visual};
use crate::{hub, ids};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
	/// `mode.set` value (OBJECT, EDIT, SCULPT…). Empty: current mode.
	pub mode: String,
	/// Second press on the active mode: back to the previous mode (as in Blender).
	pub toggle: bool,
}

pub struct ModeKey {
	target: Option<&'static Mode>,
	toggle: bool,
}

impl ModeKey {
	pub fn new(settings: &Settings) -> Self {
		Self {
			target: modes::by_id(&settings.mode),
			toggle: settings.toggle,
		}
	}
}

const PATH_MODE: &str = "mode";
const PATH_OBJECT: &str = "active_object.type";

impl KeyLogic for ModeKey {
	fn paths(&self) -> Vec<String> {
		vec![PATH_MODE.into(), PATH_OBJECT.into()]
	}

	fn render(&self, view: &View) -> Visual {
		if !view.online {
			return Visual {
				title: None,
				image: Some(render::offline("offline")),
			};
		}
		let context = view.get(PATH_MODE).as_str().unwrap_or("");
		let object = view.get(PATH_OBJECT).as_str();
		let current = modes::from_context(context);
		// On the color of the mode (lit key), the icon is dark like the text.
		let art = match self.target {
			Some(target) if current.is_none_or(|c| c.id != target.id) => {
				Icon::path_named(target.icon(object), target.look(object).1)
			}
			target => target
				.or(current)
				.and_then(|m| Icon::path_named(m.icon(object), ON_ACCENT)),
		};
		let image = match self.target {
			None => {
				let (label, color) = current.map_or((context, render::MUTED), |m| m.look(object));
				Key {
					art: art.as_ref(),
					bg: color,
					border: color,
					fg: ON_ACCENT,
					big: Some(label),
					label: Some("Toggle mode"),
					label_color: Some("#2E2A24"),
					opacity: 1.0,
					..Default::default()
				}
			}
			Some(target) => {
				let (label, color) = target.look(object);
				let active = current.is_some_and(|c| c.id == target.id);
				let allowed = target.allowed(object);
				if active {
					Key {
						art: art.as_ref(),
						bg: color,
						border: color,
						fg: ON_ACCENT,
						big: Some(label),
						label: Some("active"),
						label_color: Some("#2E2A24"),
						opacity: 1.0,
						..Default::default()
					}
				} else {
					Key {
						art: art.as_ref(),
						bg: BG,
						border: BORDER,
						fg: color,
						big: Some(label),
						label: Some("Mode"),
						label_color: Some(render::MUTED),
						opacity: if allowed { 1.0 } else { 0.35 },
						..Default::default()
					}
				}
			}
		};
		Visual {
			title: None,
			image: Some(image.data_url()),
		}
	}

	fn press(&self, view: &View) -> Option<Command> {
		if !view.online {
			return None;
		}
		// The current-mode key sends a real Tab (see `ModeAction`), never a command.
		let target = self.target?;
		if !target.allowed(view.get(PATH_OBJECT).as_str()) {
			return None;
		}
		Some(Command {
			op: "mode.set".into(),
			params: json!({"mode": target.id, "toggle": self.toggle}),
		})
	}
}

/// No (known) mode chosen: the key is a Tab key.
fn is_tab(settings: &Settings) -> bool {
	modes::by_id(&settings.mode).is_none()
}

#[derive(Default)]
pub struct ModeAction {
	/// Keys currently holding Tab down.
	held: Mutex<HashSet<String>>,
}

/// Sends Tab without holding the next events back.
fn tab(instance: &Instance, stroke: Stroke) {
	let id = instance.instance_id.clone();
	hub::in_order(&instance.instance_id, async move {
		let result = match keyboard::combo("TAB", false, false, false, false) {
			Ok(keys) => keyboard::send(keys, stroke).await,
			Err(error) => Err(error),
		};
		if let Err(error) = result {
			log::warn!("mode key, Tab: {error:#}");
			hub::alert(&id).await;
		}
	});
}

#[async_trait]
impl Action for ModeAction {
	const UUID: &'static str = ids::ACTION_MODE;
	type Settings = Settings;

	async fn will_appear(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		hub::show(&instance.instance_id, Box::new(ModeKey::new(settings))).await;
		Ok(())
	}

	async fn did_receive_settings(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		hub::show(&instance.instance_id, Box::new(ModeKey::new(settings))).await;
		Ok(())
	}

	/// A key holding Tab that disappears (page change) releases it.
	async fn will_disappear(&self, instance: &Instance, _: &Settings) -> OpenActionResult<()> {
		if self.held.lock().unwrap().remove(&instance.instance_id) {
			tab(instance, Stroke::Release);
		}
		hub::hide(&instance.instance_id);
		Ok(())
	}

	async fn key_down(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		if is_tab(settings) {
			self.held.lock().unwrap().insert(instance.instance_id.clone());
			tab(instance, Stroke::Press);
		}
		Ok(())
	}

	async fn key_up(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		if is_tab(settings) {
			self.held.lock().unwrap().remove(&instance.instance_id);
			tab(instance, Stroke::Release);
		} else {
			hub::press_later(&instance.instance_id);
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
	use serde_json::Value;

	use super::*;
	use crate::bridge::Values;

	fn view(values: &Values, online: bool) -> View<'_> {
		View { values, online }
	}

	fn values(mode: &str, object: Option<&str>) -> Values {
		let mut v = Values::new();
		v.insert(PATH_MODE.into(), Value::from(mode));
		v.insert(PATH_OBJECT.into(), object.map_or(Value::Null, Value::from));
		v
	}

	fn key(mode: &str, toggle: bool) -> ModeKey {
		ModeKey::new(&Settings {
			mode: mode.into(),
			toggle,
		})
	}

	fn svg(visual: Visual) -> String {
		use base64::Engine;
		let url = visual.image.unwrap();
		let b64 = url.strip_prefix("data:image/svg+xml;base64,").unwrap();
		String::from_utf8(base64::engine::general_purpose::STANDARD.decode(b64).unwrap()).unwrap()
	}

	#[test]
	fn active_mode_lights_up() {
		let v = values("SCULPT", Some("MESH"));
		let on = svg(key("SCULPT", false).render(&view(&v, true)));
		let off = svg(key("EDIT", false).render(&view(&v, true)));
		assert!(on.contains(r##"fill="#F08A66""##) && on.contains("active"));
		assert!(off.contains(r##"fill="#1C1D22""##) && off.contains("Edit"));
	}

	#[test]
	fn edit_recognized_for_each_object_type() {
		let v = values("EDIT_ARMATURE", Some("ARMATURE"));
		assert!(svg(key("EDIT", false).render(&view(&v, true))).contains("active"));
		let gp = values("EDIT_GREASE_PENCIL", Some("GREASEPENCIL"));
		assert!(svg(key("EDIT", false).render(&view(&gp, true))).contains("GP Edit"));
	}

	#[test]
	fn impossible_mode_greyed_out_without_command() {
		let v = values("POSE", Some("ARMATURE"));
		let k = key("SCULPT", false);
		assert!(svg(k.render(&view(&v, true))).contains(r#"opacity="0.35""#));
		assert!(k.press(&view(&v, true)).is_none());
	}

	#[test]
	fn press_sends_mode_set() {
		let v = values("OBJECT", Some("MESH"));
		let cmd = key("SCULPT", true).press(&view(&v, true)).unwrap();
		assert_eq!(cmd.op, "mode.set");
		assert_eq!(cmd.params, json!({"mode": "SCULPT", "toggle": true}));
	}

	#[test]
	fn current_mode_key_is_a_tab_key() {
		let v = values("OBJECT", Some("MESH"));
		assert!(key("", false).press(&view(&v, true)).is_none());
		assert!(is_tab(&Settings::default()));
		assert!(!is_tab(&Settings {
			mode: "EDIT".into(),
			toggle: false
		}));
		assert!(keyboard::combo("TAB", false, false, false, false).is_ok());
	}

	#[test]
	fn offline() {
		let v = Values::new();
		let k = key("SCULPT", false);
		assert!(svg(k.render(&view(&v, false))).contains("offline"));
		assert!(k.press(&view(&v, false)).is_none());
	}

	#[test]
	fn current_mode_key_shows_the_mode() {
		let v = values("PAINT_WEIGHT", Some("MESH"));
		let s = svg(key("", false).render(&view(&v, true)));
		assert!(s.contains("Weight") && s.contains(r##"fill="#EE8FC0""##));
		assert!(s.contains("Toggle mode"));
	}

	#[test]
	fn mode_keys_have_their_icon() {
		let path = |name| crate::icons::by_name(name).unwrap();
		let v = values("SCULPT", Some("MESH"));
		for k in [key("", false), key("SCULPT", false)] {
			let s = svg(k.render(&view(&v, true)));
			assert!(s.contains(path("mode-sculpt")) && s.contains(&format!(r#"stroke="{ON_ACCENT}""#)));
		}
		let off = svg(key("EDIT", false).render(&view(&v, true)));
		assert!(off.contains(path("mode-edit")) && off.contains(r##"stroke="#7FD3F2""##));
		let gp = values("EDIT_GREASE_PENCIL", Some("GREASEPENCIL"));
		assert!(svg(key("", false).render(&view(&gp, true))).contains(path("mode-gp-edit")));
		// Unknown mode: text only.
		let unknown = values("NEW_MODE", Some("MESH"));
		assert!(!svg(key("", false).render(&view(&unknown, true))).contains("<path"));
	}
}
