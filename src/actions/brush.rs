//! Brush action: activates a brush (asset), shows its name and, when it is active, its
//! effective size and strength.
//!
//! Effective: `tool_settings.<paint>.unified_paint_settings.size` if the size is
//! unified, otherwise `tool_settings.<paint>.brush.size` (same for strength). Since
//! Blender 5.3 the “unified” choice is on the brush (`brush.use_unified_size`); before,
//! on `unified_paint_settings.use_unified_size` (deprecated, no longer read in 5.3). Same
//! rule as the `use_secondary` of `wm.radial_control` served by the bridge.
//! `<paint>` depends on the brush mode (sculpt, gpencil_paint…).
//! Press outside the right mode: `mode.set` first, then `brush.activate`.
//!
//! Automatic preview (#40): a key without a preview (converted profile, old addition)
//! fetches it from `query.brush_previews` (disk cache of the offline catalog) and
//! saves it in its settings: the key then keeps it, even offline.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock};

use openaction::{Action, Instance, OpenActionResult, async_trait, get_instance};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::modes;
use crate::render::{self, BG, BORDER, ICON_BRUSH, Key, MUTED, TEXT};
use crate::store::{Command, KeyLogic, View, Visual};
use crate::{hub, ids};

/// Fields of `/brushes` (query.brushes), passed as is to `brush.activate`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
	pub name: String,
	/// `mode.set` vocabulary (SCULPT, PAINT_GREASE_PENCIL…).
	pub mode: String,
	pub asset_library_type: String,
	pub asset_library_identifier: String,
	pub relative_asset_identifier: String,
	/// On the key: `preview` (Blender preview, default, if known) or `icon`
	/// (line brush).
	pub look: String,
	/// Brush preview (PNG data URL from `query.brush_previews`), chosen in the inspector.
	pub preview: String,
	/// Label instead of the name.
	pub label: String,
	/// Forced icon, caption hidden (#37).
	#[serde(flatten)]
	pub custom: crate::icons::Look,
}

pub struct BrushKey {
	settings: Settings,
	paint: Option<&'static str>,
}

const PATH_MODE: &str = "mode";
const PATH_OBJECT: &str = "active_object.type";

impl BrushKey {
	pub fn new(settings: Settings) -> Self {
		let paint = modes::paint_attr(&settings.mode);
		Self { settings, paint }
	}

	fn path(&self, tail: &str) -> Option<String> {
		Some(format!("tool_settings.{}.{tail}", self.paint?))
	}

	/// Effective value (`size` or `strength`) from the unified setting.
	fn effective(&self, view: &View, field: &str) -> Option<f64> {
		let on_brush = view.get(&self.path(&format!("brush.use_unified_{field}"))?).as_bool();
		let unified = match on_brush {
			Some(unified) => unified,
			// Before Blender 5.3, Grease Pencil drawing ignores the unified settings: its
			// panel and its F key edit the brush itself (same rule as the bridge's radial
			// controls).
			None if self.settings.mode == "PAINT_GREASE_PENCIL" => false,
			None => view
				.get(&self.path(&format!("unified_paint_settings.use_unified_{field}"))?)
				.as_bool()?,
		};
		let path = if unified {
			self.path(&format!("unified_paint_settings.{field}"))?
		} else {
			self.path(&format!("brush.{field}"))?
		};
		view.get(&path).as_f64()
	}

	fn active(&self, view: &View) -> bool {
		let in_mode = view
			.get(PATH_MODE)
			.as_str()
			.and_then(modes::from_context)
			.is_some_and(|m| m.id == self.settings.mode);
		let name = self.path("brush.name").map(|p| view.get(&p).clone());
		in_mode && name.as_ref().and_then(Value::as_str) == Some(self.settings.name.as_str())
	}
}

impl KeyLogic for BrushKey {
	fn paths(&self) -> Vec<String> {
		let mut paths = vec![PATH_MODE.to_owned(), PATH_OBJECT.to_owned()];
		for tail in [
			"brush.name",
			"brush.size",
			"brush.strength",
			"brush.use_unified_size",
			"brush.use_unified_strength",
			"unified_paint_settings.size",
			"unified_paint_settings.strength",
			"unified_paint_settings.use_unified_size",
			"unified_paint_settings.use_unified_strength",
		] {
			paths.extend(self.path(tail));
		}
		paths
	}

	fn render(&self, view: &View) -> Visual {
		if !view.online {
			return Visual {
				title: None,
				image: Some(render::offline("offline")),
			};
		}
		let mode = modes::by_id(&self.settings.mode);
		let object = view.get(PATH_OBJECT).as_str();
		let color = mode.map_or(MUTED, |m| m.look(object).1);
		let name = if !self.settings.label.is_empty() {
			&self.settings.label
		} else if self.settings.name.is_empty() {
			"Brush"
		} else {
			&self.settings.name
		};
		let art = self.settings.custom.art(
			crate::icons::for_brush(&self.settings.name, &self.settings.mode, color),
			color,
		);
		let picture = (self.settings.look != "icon" && self.settings.preview.starts_with("data:image/png;base64,"))
			.then_some(self.settings.preview.as_str());
		let image = if self.active(view) {
			let size = self.effective(view, "size").map_or("–".into(), |v| format!("{v:.0}"));
			let strength = self
				.effective(view, "strength")
				.map_or("–".into(), |v| format!("{v:.2}"));
			let label = format!("{size} · {strength}");
			Key {
				bg: "#26252A",
				border: color,
				fg: TEXT,
				icon: Some(ICON_BRUSH),
				art: art.as_ref(),
				big_color: None,
				picture,
				big: Some(name),
				label: self.settings.custom.detail(Some(&label)),
				label_color: Some(color),
				dot: Some(color),
				opacity: 1.0,
			}
			.data_url()
		} else {
			let allowed = mode.is_some_and(|m| m.allowed(object));
			Key {
				bg: BG,
				border: BORDER,
				fg: TEXT,
				icon: Some(ICON_BRUSH),
				art: art.as_ref(),
				picture,
				big: Some(name),
				label: self.settings.custom.detail(mode.map(|m| m.label)),
				label_color: Some(MUTED),
				opacity: if allowed { 1.0 } else { 0.35 },
				..Default::default()
			}
			.data_url()
		};
		Visual {
			title: None,
			image: Some(image),
		}
	}

	fn press(&self, _: &View) -> Option<Command> {
		None
	}

	fn auto_icon(&self) -> Option<&'static str> {
		crate::icons::for_brush(&self.settings.name, &self.settings.mode, MUTED).and_then(|i| i.name())
	}

	fn press_all(&self, view: &View) -> Vec<Command> {
		let s = &self.settings;
		let Some(mode) = modes::by_id(&s.mode) else {
			return Vec::new();
		};
		if !view.online || s.relative_asset_identifier.is_empty() || !mode.allowed(view.get(PATH_OBJECT).as_str()) {
			return Vec::new();
		}
		let mut commands = Vec::new();
		let current = view.get(PATH_MODE).as_str().and_then(modes::from_context);
		if current.is_none_or(|c| c.id != mode.id) {
			commands.push(Command {
				op: "mode.set".into(),
				params: json!({"mode": mode.id}),
			});
		}
		commands.push(Command {
			op: "brush.activate".into(),
			params: json!({
				"mode": mode.id,
				"asset_library_type": s.asset_library_type,
				"asset_library_identifier": s.asset_library_identifier,
				"relative_asset_identifier": s.relative_asset_identifier,
			}),
		});
		commands
	}
}

pub struct BrushAction;

// --- Automatic preview (#40) ------------------------------------------------------------------

/// Visible keys waiting for their preview, by instance.
fn waiting() -> &'static Mutex<BTreeMap<String, Settings>> {
	static WAITING: OnceLock<Mutex<BTreeMap<String, Settings>>> = OnceLock::new();
	WAITING.get_or_init(Default::default)
}

/// Key of a preview in `query.brush_previews`: the activation reference.
pub fn preview_key(s: &Settings) -> String {
	format!(
		"{}|{}|{}",
		s.asset_library_type, s.asset_library_identifier, s.relative_asset_identifier
	)
}

/// The key wants the Blender preview and does not have it yet.
pub fn wants_preview(s: &Settings) -> bool {
	s.look != "icon" && s.preview.is_empty() && !s.relative_asset_identifier.is_empty()
}

fn track(instance: &str, settings: &Settings) {
	let mut waiting = waiting().lock().unwrap();
	if wants_preview(settings) {
		waiting.insert(instance.to_owned(), settings.clone());
	} else {
		waiting.remove(instance);
	}
}

/// Fills the preview of the waiting keys (a single pass at a time). Call when a key
/// appears and on every connection to the bridge.
pub async fn fill_previews() {
	static RUNNING: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
	let _guard = RUNNING.get_or_init(Default::default).lock().await;
	let pending: Vec<String> = waiting().lock().unwrap().keys().cloned().collect();
	if pending.is_empty() {
		return;
	}
	let request = json!({"id": 0, "request": "catalog", "name": "brush_previews"});
	let Some(reply) = crate::catalog::answer(&request).await else {
		return;
	};
	let Some(previews) = reply["result"]["previews"].as_object() else {
		log::debug!("brush previews unavailable: {}", reply["error"]);
		return;
	};
	for id in pending {
		// Settings as they are now: the user may have changed the key during the request.
		let Some(mut settings) = waiting().lock().unwrap().remove(&id) else {
			continue;
		};
		let Some(url) = previews.get(&preview_key(&settings)).and_then(Value::as_str) else {
			continue; // no preview for this brush: not requested again before it next appears
		};
		settings.preview = url.to_owned();
		let Some(instance) = get_instance(id.clone()).await else {
			continue;
		};
		if let Err(error) = instance.set_settings(&settings).await {
			log::warn!("brush preview not saved: {error}");
		}
		hub::show(&id, Box::new(BrushKey::new(settings))).await;
		log::info!("Blender preview set on {id}");
	}
}

#[async_trait]
impl Action for BrushAction {
	const UUID: &'static str = ids::ACTION_BRUSH;
	type Settings = Settings;

	async fn will_appear(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		hub::show(&instance.instance_id, Box::new(BrushKey::new(settings.clone()))).await;
		track(&instance.instance_id, settings);
		if wants_preview(settings) {
			tokio::spawn(fill_previews());
		}
		Ok(())
	}

	async fn did_receive_settings(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		hub::show(&instance.instance_id, Box::new(BrushKey::new(settings.clone()))).await;
		track(&instance.instance_id, settings);
		if wants_preview(settings) {
			tokio::spawn(fill_previews());
		}
		Ok(())
	}

	async fn will_disappear(&self, instance: &Instance, _: &Settings) -> OpenActionResult<()> {
		waiting().lock().unwrap().remove(&instance.instance_id);
		hub::hide(&instance.instance_id);
		Ok(())
	}

	async fn key_up(&self, instance: &Instance, _: &Settings) -> OpenActionResult<()> {
		hub::press_later(&instance.instance_id);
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

	fn clay() -> BrushKey {
		BrushKey::new(Settings {
			name: "Clay Strips".into(),
			mode: "SCULPT".into(),
			asset_library_type: "ESSENTIALS".into(),
			relative_asset_identifier: "brushes/essentials_brushes-mesh_sculpt.blend/Brush/Clay Strips".into(),
			..Default::default()
		})
	}

	fn values(pairs: &[(&str, Value)]) -> Values {
		pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
	}

	#[test]
	fn automatic_preview_only_when_missing() {
		let mut s = Settings {
			asset_library_type: "ESSENTIALS".into(),
			relative_asset_identifier: "a.blend/Brush/Clay".into(),
			..Default::default()
		};
		assert!(wants_preview(&s));
		assert_eq!(
			preview_key(&s),
			"ESSENTIALS||a.blend/Brush/Clay",
			"same key as the bridge"
		);
		s.look = "icon".into();
		assert!(!wants_preview(&s), "line icon chosen: no preview");
		s.look = String::new();
		s.preview = "data:image/png;base64,AA==".into();
		assert!(!wants_preview(&s), "preview already there");
	}

	fn svg(visual: Visual) -> String {
		use base64::Engine;
		let url = visual.image.unwrap();
		let b64 = url.split_once(',').unwrap().1;
		String::from_utf8(base64::engine::general_purpose::STANDARD.decode(b64).unwrap()).unwrap()
	}

	fn sculpt(unified: bool) -> Values {
		values(&[
			("mode", json!("SCULPT")),
			("active_object.type", json!("MESH")),
			("tool_settings.sculpt.brush.name", json!("Clay Strips")),
			("tool_settings.sculpt.brush.size", json!(35)),
			("tool_settings.sculpt.brush.strength", json!(0.7)),
			("tool_settings.sculpt.unified_paint_settings.size", json!(80)),
			("tool_settings.sculpt.unified_paint_settings.strength", json!(0.25)),
			(
				"tool_settings.sculpt.unified_paint_settings.use_unified_size",
				json!(unified),
			),
			(
				"tool_settings.sculpt.unified_paint_settings.use_unified_strength",
				json!(false),
			),
		])
	}

	#[test]
	fn brush_mode_paths() {
		let gp = BrushKey::new(Settings {
			mode: "PAINT_GREASE_PENCIL".into(),
			..Default::default()
		});
		assert!(
			gp.paths()
				.contains(&"tool_settings.gpencil_paint.brush.size".to_owned())
		);
		let weight = BrushKey::new(Settings {
			mode: "WEIGHT_PAINT".into(),
			..Default::default()
		});
		assert!(
			weight
				.paths()
				.contains(&"tool_settings.weight_paint.unified_paint_settings.use_unified_size".to_owned())
		);
	}

	#[test]
	fn effective_size_and_strength() {
		let v = sculpt(true);
		let view = View {
			values: &v,
			online: true,
		};
		assert_eq!(clay().effective(&view, "size"), Some(80.0), "unified size");
		assert_eq!(clay().effective(&view, "strength"), Some(0.7), "brush strength");
		let v = sculpt(false);
		let view = View {
			values: &v,
			online: true,
		};
		assert_eq!(clay().effective(&view, "size"), Some(35.0));
		let image = svg(clay().render(&view));
		assert!(image.contains("35 · 0.70"), "{image}");
	}

	#[test]
	fn blender_5_3_unified_choice_is_on_the_brush() {
		// The brush setting wins over the deprecated one in unified_paint_settings.
		let mut v = sculpt(false);
		v.insert("tool_settings.sculpt.brush.use_unified_size".into(), json!(true));
		let view = View {
			values: &v,
			online: true,
		};
		assert_eq!(clay().effective(&view, "size"), Some(80.0));
		v.insert("tool_settings.sculpt.brush.use_unified_size".into(), json!(false));
		v.insert(
			"tool_settings.sculpt.unified_paint_settings.use_unified_size".into(),
			json!(true),
		);
		let view = View {
			values: &v,
			online: true,
		};
		assert_eq!(clay().effective(&view, "size"), Some(35.0));
	}

	#[test]
	fn grease_pencil_drawing_before_5_3_ignores_the_unified_size() {
		// Values read on Blender 5.0.1: unified size on by default, never used by GP drawing.
		let pencil = BrushKey::new(Settings {
			name: "Pencil".into(),
			mode: "PAINT_GREASE_PENCIL".into(),
			..Default::default()
		});
		let mut v = values(&[
			("mode", json!("PAINT_GREASE_PENCIL")),
			("tool_settings.gpencil_paint.brush.size", json!(40)),
			("tool_settings.gpencil_paint.unified_paint_settings.size", json!(100)),
			(
				"tool_settings.gpencil_paint.unified_paint_settings.use_unified_size",
				json!(true),
			),
		]);
		let view = View {
			values: &v,
			online: true,
		};
		assert_eq!(pencil.effective(&view, "size"), Some(40.0));
		// Blender 5.3: the brush says so itself, and Grease Pencil drawing follows it.
		v.insert("tool_settings.gpencil_paint.brush.use_unified_size".into(), json!(true));
		let view = View {
			values: &v,
			online: true,
		};
		assert_eq!(pencil.effective(&view, "size"), Some(100.0));
	}

	#[test]
	fn active_only_in_its_mode() {
		let mut v = sculpt(true);
		assert!(clay().active(&View {
			values: &v,
			online: true
		}));
		v.insert("mode".into(), json!("OBJECT"));
		assert!(!clay().active(&View {
			values: &v,
			online: true
		}));
		v.insert("mode".into(), json!("SCULPT"));
		v.insert("tool_settings.sculpt.brush.name".into(), json!("Draw"));
		let view = View {
			values: &v,
			online: true,
		};
		assert!(!clay().active(&view));
		assert!(!svg(clay().render(&view)).contains(" · "));
	}

	#[test]
	fn press_first_switches_to_the_right_mode() {
		let mut v = sculpt(true);
		v.insert("mode".into(), json!("OBJECT"));
		let ops: Vec<String> = clay()
			.press_all(&View {
				values: &v,
				online: true,
			})
			.into_iter()
			.map(|c| c.op)
			.collect();
		assert_eq!(ops, ["mode.set", "brush.activate"]);
		let v = sculpt(true);
		let commands = clay().press_all(&View {
			values: &v,
			online: true,
		});
		assert_eq!(commands.len(), 1);
		assert_eq!(
			commands[0].params["relative_asset_identifier"],
			"brushes/essentials_brushes-mesh_sculpt.blend/Brush/Clay Strips"
		);
	}

	#[test]
	fn refusal() {
		let mut v = sculpt(true);
		v.insert("active_object.type".into(), json!("ARMATURE"));
		assert!(
			clay()
				.press_all(&View {
					values: &v,
					online: true
				})
				.is_empty(),
			"no sculpt on an armature"
		);
		let v = sculpt(true);
		assert!(
			clay()
				.press_all(&View {
					values: &v,
					online: false
				})
				.is_empty()
		);
		let empty = BrushKey::new(Settings {
			mode: "SCULPT".into(),
			..Default::default()
		});
		assert!(
			empty
				.press_all(&View {
					values: &v,
					online: true
				})
				.is_empty()
		);
	}

	#[test]
	fn blender_preview_on_the_key() {
		let png = "data:image/png;base64,iVBORw0KGgo=";
		let key = |look: &str, preview: &str| {
			BrushKey::new(Settings {
				look: look.into(),
				preview: preview.into(),
				label: "Custom Clay".into(),
				..clay().settings
			})
		};
		let v = sculpt(true);
		let view = View {
			values: &v,
			online: true,
		};
		let with = svg(key("preview", png).render(&view));
		assert!(with.contains(png) && with.contains("<image") && with.contains("Custom Clay"));
		assert!(!svg(key("icon", png).render(&view)).contains("<image"));
		// By default: the preview if known, otherwise the icon.
		assert!(svg(key("", png).render(&view)).contains("<image"));
		assert!(!svg(key("", "").render(&view)).contains("<image"));
		// Only a PNG image as a data URL is kept (no external link).
		assert!(!svg(key("preview", "https://example.test/a.png").render(&view)).contains("<image"));
		if let Ok(path) = std::env::var("BANANA_DECK_SVG_OUT") {
			std::fs::write(path, with).unwrap();
		}
	}
}
