//! Operator action: runs a Blender operator with its arguments, opens a menu, or
//! picks a 3D viewport tool (and lights up when that tool is active).
//!
//! - operator: `operator.run {idname, args, execute, editor?, mode?}`;
//! - menu: `menu.call {name}`;
//! - tool: `operator.run wm.tool_set_by_id {name}`; active state read from
//!   `workspace.tools.from_space_view3d_mode(mode).idname`. On the Sculpt mask page, the
//!   brush tool is the Back key: it leaves the page (`hub::leave_mask_page`).

use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::modes;
use crate::render::{self, BG, BORDER, ICON_MENU, ICON_OPERATOR, ICON_TOOL, Key, MUTED, OPERATOR, TEXT};
use crate::store::{Command, KeyLogic, View, Visual};
use crate::{hub, icons, ids};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
	#[default]
	Operator,
	Menu,
	Tool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
	pub kind: Kind,
	/// Operator (`mesh.bevel`), menu (`VIEW3D_MT_object`) or tool (`builtin.move`).
	pub idname: String,
	/// Operator arguments (JSON object).
	pub args: Map<String, Value>,
	/// `true`: EXEC_DEFAULT (args applied right away); `false`: like a click.
	pub execute: bool,
	/// Editor where the operator runs (`Area.ui_type`), empty: 3D viewport.
	pub editor: String,
	/// Mode to switch to first (`mode.set` vocabulary), empty: none.
	pub mode: String,
	/// Label shown, empty: derived from the idname.
	pub label: String,
	/// Forced icon, caption hidden (#37).
	#[serde(flatten)]
	pub look: icons::Look,
}

pub use crate::pages::PATH_TOOL;
const PATH_MODE: &str = "mode";

pub struct OperatorKey {
	settings: Settings,
}

impl OperatorKey {
	/// Icon derived from the action (#31).
	fn auto(&self) -> Option<icons::Icon> {
		let idname = self.settings.idname.trim();
		(!idname.is_empty()).then(|| match self.settings.kind {
			Kind::Operator => icons::for_operator(idname),
			Kind::Menu => icons::for_menu(idname),
			Kind::Tool => icons::for_tool(idname),
		})
	}

	pub fn new(settings: Settings) -> Self {
		Self { settings }
	}

	/// Readable label: `transform.translate` → “Move”, `mesh.bevel` → “Bevel”, `builtin.select_box` → “Select box”,
	/// `VIEW3D_MT_object` → “Object”.
	pub fn label(&self) -> String {
		let s = &self.settings;
		if !s.label.trim().is_empty() {
			return s.label.trim().to_owned();
		}
		if let Some(name) = icons::operator_name(s.idname.trim()).filter(|_| s.kind == Kind::Operator) {
			return name.to_owned();
		}
		let tail = match s.kind {
			Kind::Menu => s.idname.rsplit("_MT_").next().unwrap_or(&s.idname),
			_ => s.idname.rsplit('.').next().unwrap_or(&s.idname),
		};
		let words = tail.replace('_', " ").to_lowercase();
		let mut chars = words.chars();
		chars
			.next()
			.map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
	}

	fn tool_active(&self, view: &View) -> bool {
		self.settings.kind == Kind::Tool && view.get(PATH_TOOL).as_str() == Some(self.settings.idname.as_str())
	}
}

impl KeyLogic for OperatorKey {
	fn auto_icon(&self) -> Option<&'static str> {
		self.auto().and_then(|i| i.name())
	}

	fn paths(&self) -> Vec<String> {
		match self.settings.kind {
			Kind::Tool => vec![PATH_MODE.into(), PATH_TOOL.into()],
			_ => Vec::new(),
		}
	}

	fn render(&self, view: &View) -> Visual {
		if !view.online {
			return Visual {
				title: None,
				image: Some(render::offline("offline")),
			};
		}
		let label = self.label();
		let (icon, detail) = match self.settings.kind {
			Kind::Operator => (ICON_OPERATOR, None),
			Kind::Menu => (ICON_MENU, Some("Menu")),
			Kind::Tool => (ICON_TOOL, Some("Tool")),
		};
		let art = self.settings.look.art(self.auto(), OPERATOR);
		let detail = self.settings.look.detail(detail);
		let image = if self.tool_active(view) {
			let color = view
				.get(PATH_MODE)
				.as_str()
				.and_then(modes::from_context)
				.map_or(OPERATOR, |m| m.color);
			Key {
				bg: "#26252A",
				border: color,
				fg: TEXT,
				icon: Some(icon),
				art: art.as_ref(),
				big: Some(&label),
				label: self.settings.look.detail(Some("active")),
				label_color: Some(color),
				dot: Some(color),
				opacity: 1.0,
				..Default::default()
			}
		} else {
			Key {
				bg: BG,
				border: BORDER,
				fg: OPERATOR,
				icon: Some(icon),
				art: art.as_ref(),
				big: Some(&label),
				label: detail,
				label_color: Some(MUTED),
				opacity: 1.0,
				..Default::default()
			}
		};
		Visual {
			title: None,
			image: Some(image.data_url()),
		}
	}

	fn press(&self, view: &View) -> Option<Command> {
		let s = &self.settings;
		if !view.online || s.idname.trim().is_empty() {
			return None;
		}
		let command = match s.kind {
			Kind::Menu => Command {
				op: "menu.call".into(),
				params: json!({"name": s.idname}),
			},
			Kind::Tool => Command {
				op: "operator.run".into(),
				params: json!({
					"idname": "wm.tool_set_by_id",
					"args": {"name": s.idname, "space_type": "VIEW_3D"},
					"execute": true,
				}),
			},
			Kind::Operator => {
				let mut params = json!({"idname": s.idname, "args": s.args, "execute": s.execute});
				if !s.editor.is_empty() {
					params["editor"] = json!(s.editor);
				}
				if !s.mode.is_empty() {
					params["mode"] = json!(modes::command_id(&s.mode));
				}
				Command {
					op: "operator.run".into(),
					params,
				}
			}
		};
		Some(command)
	}
}

pub struct OperatorAction;

#[async_trait]
impl Action for OperatorAction {
	const UUID: &'static str = ids::ACTION_OPERATOR;
	type Settings = Settings;

	async fn will_appear(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		hub::show(&instance.instance_id, Box::new(OperatorKey::new(settings.clone()))).await;
		Ok(())
	}

	async fn did_receive_settings(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		hub::show(&instance.instance_id, Box::new(OperatorKey::new(settings.clone()))).await;
		Ok(())
	}

	async fn will_disappear(&self, instance: &Instance, _: &Settings) -> OpenActionResult<()> {
		hub::hide(&instance.instance_id);
		Ok(())
	}

	async fn key_up(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		// The brush tool, picked on the Sculpt mask page, is its Back key.
		let back = settings.kind == Kind::Tool && settings.idname.trim() == crate::pages::BRUSH_TOOL;
		if !(back && hub::leave_mask_page(&instance.instance_id)) {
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
	use super::*;
	use crate::bridge::Values;

	fn key(kind: Kind, idname: &str) -> OperatorKey {
		OperatorKey::new(Settings {
			kind,
			idname: idname.into(),
			..Default::default()
		})
	}

	#[test]
	fn derived_labels() {
		assert_eq!(key(Kind::Operator, "mesh.bevel").label(), "Bevel");
		assert_eq!(key(Kind::Tool, "builtin.select_box").label(), "Select box");
		assert_eq!(key(Kind::Menu, "VIEW3D_MT_object").label(), "Object");
		let custom = OperatorKey::new(Settings {
			idname: "mesh.bevel".into(),
			label: " Custom Bevel ".into(),
			..Default::default()
		});
		assert_eq!(custom.label(), "Custom Bevel");
	}

	#[test]
	fn operator_with_enum() {
		let mut args = Map::new();
		args.insert("type".into(), json!("FILL"));
		let k = OperatorKey::new(Settings {
			idname: "grease_pencil.set_stroke_type".into(),
			args,
			execute: true,
			mode: "EDIT".into(),
			..Default::default()
		});
		let v = Values::new();
		let c = k
			.press(&View {
				values: &v,
				online: true,
			})
			.unwrap();
		assert_eq!(c.op, "operator.run");
		assert_eq!(
			c.params,
			json!({"idname": "grease_pencil.set_stroke_type", "args": {"type": "FILL"}, "execute": true, "mode": "EDIT"})
		);
	}

	#[test]
	fn menu_and_tool() {
		let v = Values::new();
		let view = View {
			values: &v,
			online: true,
		};
		assert_eq!(
			key(Kind::Menu, "VIEW3D_MT_object").press(&view).unwrap().op,
			"menu.call"
		);
		let tool = key(Kind::Tool, "builtin.move").press(&view).unwrap();
		assert_eq!(tool.params["args"]["name"], "builtin.move");
		assert!(key(Kind::Operator, " ").press(&view).is_none());
	}

	#[test]
	fn active_tool() {
		let mut v = Values::new();
		v.insert(PATH_MODE.into(), json!("OBJECT"));
		v.insert(PATH_TOOL.into(), json!("builtin.move"));
		let view = View {
			values: &v,
			online: true,
		};
		assert!(key(Kind::Tool, "builtin.move").tool_active(&view));
		assert!(!key(Kind::Tool, "builtin.rotate").tool_active(&view));
		assert!(
			key(Kind::Operator, "x.y").paths().is_empty(),
			"an operator watches nothing"
		);
	}
}
