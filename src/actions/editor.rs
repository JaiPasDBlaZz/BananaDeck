//! Editor action: shows the Blender editor under the mouse, and whether the pages follow
//! the editors.
//!
//! Watches `area.ui_type` and `space_data.ui_mode`, like the page switching (`pages`). The
//! key is lit while the pages follow the editors (global settings `follow` and
//! `follow_editors`). Press: turns that on or off, as “Pages follow” does in the plugin
//! settings and in the add-on. Nothing is sent to Blender, so it works offline too.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};

use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde_json::json;

use super::NoSettings;
use crate::icons::Icon;
use crate::pages::{PATH_EDITOR, PATH_SPACE_MODE, VIEW_3D};
use crate::render::{BG, BORDER, Key, MUTED, TEXT};
use crate::store::{Command, KeyLogic, View, Visual};
use crate::{hub, ids};

/// Color of the key while the pages follow the editors (the yellow of the logo).
pub const AUTO: &str = "#FFC145";

/// Editors by `area.ui_type`: label short enough for a key, icon.
const EDITORS: &[(&str, &str, &str)] = &[
	(VIEW_3D, "3D View", "editor-view3d"),
	("IMAGE_EDITOR", "Image", "editor-image"),
	("UV", "UV Editor", "editor-uv"),
	("GeometryNodeTree", "Geo Nodes", "editor-geometry"),
	("CompositorNodeTree", "Compositor", "editor-compositor"),
	("ShaderNodeTree", "Shader", "editor-shader"),
	("TextureNodeTree", "Tex Nodes", "editor-texture"),
	("SEQUENCE_EDITOR", "Sequencer", "editor-sequencer"),
	("CLIP_EDITOR", "Movie Clip", "editor-clip"),
	("DOPESHEET", "Dope Sheet", "editor-dopesheet"),
	("TIMELINE", "Timeline", "editor-timeline"),
	("FCURVES", "Graph", "editor-graph"),
	("DRIVERS", "Drivers", "editor-drivers"),
	("NLA_EDITOR", "NLA", "editor-nla"),
	("TEXT_EDITOR", "Text", "editor-text"),
	("CONSOLE", "Console", "editor-console"),
	("INFO", "Info", "editor-info"),
	("OUTLINER", "Outliner", "editor-outliner"),
	("PROPERTIES", "Properties", "editor-properties"),
	("FILES", "Files", "editor-files"),
	("ASSETS", "Assets", "editor-assets"),
	("SPREADSHEET", "Spreadsheet", "editor-spreadsheet"),
	("PREFERENCES", "Preferences", "editor-preferences"),
	("PROJECT", "Project", "editor-project"),
];

/// Dope Sheet sub-modes (`space_data.ui_mode`) with a name of their own.
const DOPESHEET_MODES: &[(&str, &str)] = &[
	("ACTION", "Action"),
	("SHAPEKEY", "Shape Keys"),
	("GPENCIL", "GP Sheet"),
	("MASK", "Mask"),
	("CACHEFILE", "Cache File"),
];

/// Label and icon of the editor `ui_type`, in its sub-mode `ui_mode`.
fn look(ui_type: &str, ui_mode: Option<&str>) -> (String, &'static str) {
	if let Some((_, label, icon)) = EDITORS.iter().find(|(id, _, _)| *id == ui_type) {
		let sub = ui_mode
			.filter(|_| ui_type == "DOPESHEET")
			.and_then(|mode| DOPESHEET_MODES.iter().find(|(id, _)| *id == mode));
		return (sub.map_or(*label, |(_, l)| *l).to_owned(), icon);
	}
	// Node editor of an add-on (`MyNodeTree`), or an editor of a newer Blender.
	if ui_type.ends_with("NodeTree") {
		return ("Nodes".to_owned(), "editor-nodes");
	}
	let name: String = ui_type.replace('_', " ").chars().take(12).collect();
	(name, "editor")
}

/// Whether the pages follow the editors now, for every Editor key. Kept by the hub from the
/// global settings (`set_auto`).
static FOLLOWING: LazyLock<Arc<AtomicBool>> = LazyLock::new(|| Arc::new(AtomicBool::new(true)));

/// The global settings changed. Returns whether the Editor keys must be drawn again.
pub fn set_auto(on: bool) -> bool {
	FOLLOWING.swap(on, Ordering::SeqCst) != on
}

pub struct EditorKey {
	auto: Arc<AtomicBool>,
}

impl EditorKey {
	pub fn new() -> Self {
		Self {
			auto: FOLLOWING.clone(),
		}
	}
}

impl Default for EditorKey {
	fn default() -> Self {
		Self::new()
	}
}

impl KeyLogic for EditorKey {
	fn paths(&self) -> Vec<String> {
		vec![PATH_EDITOR.into(), PATH_SPACE_MODE.into()]
	}

	fn render(&self, view: &View) -> Visual {
		let auto = self.auto.load(Ordering::SeqCst);
		let editor = view.get(PATH_EDITOR).as_str().filter(|_| view.online);
		let (label, icon) = match editor {
			Some(editor) => look(editor, view.get(PATH_SPACE_MODE).as_str()),
			// Blender closed, or the mouse outside its windows.
			None => (if view.online { "—" } else { "offline" }.to_owned(), "editor"),
		};
		let color = if auto { AUTO } else { MUTED };
		let art = Icon::path_named(icon, color);
		let image = Key {
			art: art.as_ref(),
			bg: BG,
			border: if auto { AUTO } else { BORDER },
			fg: color,
			big: Some(&label),
			big_color: Some(if editor.is_some() { TEXT } else { MUTED }),
			label: Some(if auto { "Auto on" } else { "Auto off" }),
			label_color: Some(color),
			dot: auto.then_some(AUTO),
			opacity: 1.0,
			..Default::default()
		};
		Visual {
			title: None,
			image: Some(image.data_url()),
		}
	}

	/// The press changes a setting of the plugin (see `toggle`), never Blender.
	fn press(&self, _: &View) -> Option<Command> {
		None
	}

	fn auto_icon(&self) -> Option<&'static str> {
		Some("editor")
	}
}

/// Global settings to change on a press: off for the editors, or on again (page switching
/// included, without which the editors are not followed).
fn toggle(follow: bool, follow_editors: bool) -> serde_json::Map<String, serde_json::Value> {
	let patch = if follow && follow_editors {
		json!({"follow_editors": false})
	} else {
		json!({"follow": true, "follow_editors": true})
	};
	patch.as_object().cloned().unwrap_or_default()
}

pub struct EditorAction;

#[async_trait]
impl Action for EditorAction {
	const UUID: &'static str = ids::ACTION_EDITOR;
	type Settings = NoSettings;

	async fn will_appear(&self, instance: &Instance, _: &NoSettings) -> OpenActionResult<()> {
		hub::show(&instance.instance_id, Box::new(EditorKey::new())).await;
		Ok(())
	}

	async fn will_disappear(&self, instance: &Instance, _: &NoSettings) -> OpenActionResult<()> {
		hub::hide(&instance.instance_id);
		Ok(())
	}

	async fn key_up(&self, instance: &Instance, _: &NoSettings) -> OpenActionResult<()> {
		// Off the event loop: the host stores the settings.
		hub::in_order(&instance.instance_id, async {
			let globals = hub::globals();
			let patch = toggle(globals.follow, globals.follow_editors);
			log::info!("editor key: {}", serde_json::Value::Object(patch.clone()));
			crate::catalog::globals_state(Some(&patch)).await;
		});
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use serde_json::Value;

	use super::*;
	use crate::bridge::Values;

	fn key(auto: bool) -> EditorKey {
		EditorKey {
			auto: Arc::new(AtomicBool::new(auto)),
		}
	}

	fn values(editor: Option<&str>, mode: Option<&str>) -> Values {
		let mut v = Values::new();
		v.insert(PATH_EDITOR.into(), editor.map_or(Value::Null, Value::from));
		v.insert(PATH_SPACE_MODE.into(), mode.map_or(Value::Null, Value::from));
		v
	}

	fn svg(key: &EditorKey, values: &Values, online: bool) -> String {
		use base64::Engine;
		let url = key.render(&View { values, online }).image.unwrap();
		let b64 = url.strip_prefix("data:image/svg+xml;base64,").unwrap();
		String::from_utf8(base64::engine::general_purpose::STANDARD.decode(b64).unwrap()).unwrap()
	}

	fn path(name: &str) -> &'static str {
		crate::icons::by_name(name).unwrap()
	}

	#[test]
	fn shows_the_editor_under_the_mouse() {
		let s = svg(&key(true), &values(Some("ShaderNodeTree"), None), true);
		assert!(s.contains(">Shader<") && s.contains(path("editor-shader")));
		let s = svg(&key(true), &values(Some(VIEW_3D), None), true);
		assert!(s.contains(">3D View<") && s.contains(path("editor-view3d")));
	}

	#[test]
	fn dope_sheet_modes_have_their_name() {
		let s = svg(&key(true), &values(Some("DOPESHEET"), Some("ACTION")), true);
		assert!(s.contains(">Action<") && s.contains(path("editor-dopesheet")));
		let s = svg(&key(true), &values(Some("DOPESHEET"), Some("DOPESHEET")), true);
		assert!(s.contains(">Dope Sheet<"));
		// The sub-mode of another editor is not a name.
		let s = svg(&key(true), &values(Some("FCURVES"), Some("ACTION")), true);
		assert!(s.contains(">Graph<"));
	}

	#[test]
	fn lit_while_the_pages_follow_the_editors() {
		let v = values(Some("OUTLINER"), None);
		let on = svg(&key(true), &v, true);
		assert!(on.contains("Auto on") && on.contains(&format!(r#"stroke="{AUTO}""#)));
		assert!(on.contains("<circle"));
		let off = svg(&key(false), &v, true);
		assert!(off.contains("Auto off") && !off.contains(AUTO) && !off.contains("<circle"));
		assert!(off.contains(">Outliner<"));
	}

	#[test]
	fn drawn_again_when_the_setting_changes() {
		let k = key(true);
		let v = values(Some("OUTLINER"), None);
		let before = svg(&k, &v, true);
		k.auto.store(false, Ordering::SeqCst);
		assert_ne!(before, svg(&k, &v, true));
	}

	#[test]
	fn unknown_editors() {
		let s = svg(&key(true), &values(Some("MyAddonNodeTree"), None), true);
		assert!(s.contains(">Nodes<") && s.contains(path("editor-nodes")));
		let s = svg(&key(true), &values(Some("NEW_EDITOR"), None), true);
		assert!(s.contains(">NEW EDITOR<") && s.contains(path("editor")));
		let s = svg(&key(true), &values(None, None), true);
		assert!(s.contains(">—<"));
	}

	#[test]
	fn offline_still_shows_the_setting() {
		let s = svg(&key(false), &Values::new(), false);
		assert!(s.contains(">offline<") && s.contains("Auto off"));
	}

	#[test]
	fn every_editor_has_its_icon_and_a_label_that_fits() {
		for (id, label, icon) in EDITORS {
			assert!(crate::icons::by_name(icon).is_some(), "{id}: no icon {icon}");
			assert!(label.chars().count() <= 11, "{label} too long for a key");
		}
		// Every editor that can have a page is known here (sub-modes: `DOPESHEET_MODES`).
		for (id, _, _) in crate::pages::EDITORS {
			match id.split_once('/') {
				Some((_, mode)) => assert!(DOPESHEET_MODES.iter().any(|(m, _)| m == &mode), "{id}"),
				None => assert!(EDITORS.iter().any(|(e, _, _)| e == id), "{id}"),
			}
		}
	}

	#[test]
	fn press_toggles_the_editors() {
		assert_eq!(Value::Object(toggle(true, true)), json!({"follow_editors": false}));
		let on = json!({"follow": true, "follow_editors": true});
		assert_eq!(Value::Object(toggle(true, false)), on);
		// Page switching off: the editors are not followed, the press turns both on.
		assert_eq!(Value::Object(toggle(false, true)), on);
		assert!(key(true).press(&View::empty()).is_none());
	}
}
