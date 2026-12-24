//! Radial Control action: runs `wm.radial_control` (size, strength, weight, angle…) on
//! the chosen property, and shows its effective value.
//!
//! No hard-coded RNA path: the bridge serves ready-made blocks
//! (`query.radial_controls {mode}` → `{MODE: {control: {idname, args, mode}}}`), which
//! follow the Blender version. The key requests them when it appears, watches
//! `data_path_primary`, `data_path_secondary` and `use_secondary`, and a press sends the
//! block as is to `operator.run` (which first switches to the right mode).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::modes;
use crate::render::{self, BG, BORDER, Key, MUTED, TEXT};
use crate::store::{Command, KeyLogic, View, Visual};
use crate::{hub, ids};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
	/// `mode.set` vocabulary (SCULPT, PAINT_GREASE_PENCIL…).
	pub mode: String,
	/// `size`, `strength`, `weight`, `angle`, `mask_angle`.
	pub control: String,
}

/// Circle and radius: radial control icon.
const ICON_RADIAL: &str = "M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16zM12 12l5-3";

pub fn control_label(control: &str) -> &str {
	match control {
		"size" => "Size",
		"strength" => "Strength",
		"weight" => "Weight",
		"angle" => "Angle",
		"mask_angle" => "Mask angle",
		other => other,
	}
}

pub struct RadialKey {
	settings: Settings,
	/// `{idname, args, mode}` block from the bridge; `None` until it is received.
	block: Option<Arc<Value>>,
}

impl RadialKey {
	pub fn new(settings: Settings, block: Option<Arc<Value>>) -> Self {
		Self { settings, block }
	}

	fn arg(&self, name: &str) -> Option<String> {
		let value = self.block.as_ref()?["args"][name].as_str()?;
		(!value.is_empty()).then(|| value.to_owned())
	}

	/// Effective path: secondary (unified) if `use_secondary` is true, otherwise primary.
	pub fn path(&self, view: &View) -> Option<String> {
		let secondary = self
			.arg("use_secondary")
			.and_then(|p| view.get(&p).as_bool())
			.unwrap_or(false);
		secondary
			.then(|| self.arg("data_path_secondary"))
			.flatten()
			.or_else(|| self.arg("data_path_primary"))
	}

	/// Effective value: secondary (unified) if `use_secondary` is true, otherwise primary.
	pub fn value(&self, view: &View) -> Option<f64> {
		view.get(&self.path(view)?).as_f64()
	}

	pub fn format(&self, value: f64) -> String {
		match self.settings.control.as_str() {
			"size" => format!("{value:.0}"),
			c if c.contains("angle") => format!("{:.0}°", value.to_degrees()),
			_ => format!("{value:.2}"),
		}
	}
}

impl KeyLogic for RadialKey {
	fn paths(&self) -> Vec<String> {
		let mut paths = vec!["mode".to_owned()];
		paths.extend(
			["data_path_primary", "data_path_secondary", "use_secondary"]
				.iter()
				.filter_map(|a| self.arg(a)),
		);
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
		let in_mode = view
			.get("mode")
			.as_str()
			.and_then(modes::from_context)
			.zip(mode)
			.is_some_and(|(current, target)| current.id == target.id);
		let color = mode.map_or(MUTED, |m| m.color);
		let value = self.value(view).map(|v| self.format(v));
		let label = format!(
			"{} · {}",
			control_label(&self.settings.control),
			mode.map_or("?", |m| m.label)
		);
		let image = Key {
			bg: BG,
			border: if in_mode { color } else { BORDER },
			fg: TEXT,
			icon: if value.is_none() { Some(ICON_RADIAL) } else { None },
			big: Some(value.as_deref().unwrap_or(control_label(&self.settings.control))),
			label: Some(&label),
			label_color: Some(if in_mode { color } else { MUTED }),
			opacity: if self.block.is_some() { 1.0 } else { 0.5 },
			..Default::default()
		};
		Visual {
			title: None,
			image: Some(image.data_url()),
		}
	}

	fn press(&self, view: &View) -> Option<Command> {
		let block = self.block.as_ref()?;
		if !view.online {
			return None;
		}
		Some(Command {
			op: "operator.run".into(),
			params: (**block).clone(),
		})
	}
}

/// Asks the bridge for the chosen control's block.
pub async fn fetch_block(settings: &Settings) -> Option<Arc<Value>> {
	if settings.mode.is_empty() || settings.control.is_empty() {
		return None;
	}
	let reply = hub::command("query.radial_controls", json!({"mode": settings.mode})).await;
	let block = reply.result?.get(&settings.mode)?.get(&settings.control)?.clone();
	Some(Arc::new(block))
}

async fn show(id: &str, settings: &Settings) {
	let block = fetch_block(settings).await;
	// Gone while Blender was answering.
	if VISIBLE.lock().unwrap().contains_key(id) {
		hub::show(id, Box::new(RadialKey::new(settings.clone(), block))).await;
	}
}

/// Visible keys, by instance.
static VISIBLE: Mutex<BTreeMap<String, Settings>> = Mutex::new(BTreeMap::new());

fn show_later(id: &str, settings: &Settings) {
	let (key, settings) = (id.to_owned(), settings.clone());
	hub::in_order(id, async move { show(&key, &settings).await });
}

/// Connected to Blender: the keys that appeared before ask for their control again.
pub fn refresh() {
	for (id, settings) in VISIBLE.lock().unwrap().iter() {
		show_later(id, settings);
	}
}

pub struct RadialAction;

#[async_trait]
impl Action for RadialAction {
	const UUID: &'static str = ids::ACTION_RADIAL;
	type Settings = Settings;

	async fn will_appear(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		VISIBLE
			.lock()
			.unwrap()
			.insert(instance.instance_id.clone(), settings.clone());
		show_later(&instance.instance_id, settings);
		Ok(())
	}

	async fn did_receive_settings(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		VISIBLE
			.lock()
			.unwrap()
			.insert(instance.instance_id.clone(), settings.clone());
		show_later(&instance.instance_id, settings);
		Ok(())
	}

	async fn will_disappear(&self, instance: &Instance, _: &Settings) -> OpenActionResult<()> {
		VISIBLE.lock().unwrap().remove(&instance.instance_id);
		hub::hide(&instance.instance_id);
		Ok(())
	}

	/// The block may be missing (Blender closed when the key appeared): it is
	/// requested again before the press.
	async fn key_up(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		let (id, settings) = (instance.instance_id.clone(), settings.clone());
		hub::in_order(&instance.instance_id, async move {
			if hub::press_ready(&id).is_none() {
				show(&id, &settings).await;
			}
			hub::press(&id).await;
		});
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

	fn block() -> Arc<Value> {
		Arc::new(json!({
			"idname": "wm.radial_control",
			"mode": "SCULPT",
			"args": {
				"data_path_primary": "tool_settings.sculpt.brush.size",
				"data_path_secondary": "tool_settings.sculpt.unified_paint_settings.size",
				"use_secondary": "tool_settings.sculpt.brush.use_unified_size",
				"fill_color_path": ""
			}
		}))
	}

	fn key() -> RadialKey {
		RadialKey::new(
			Settings {
				mode: "SCULPT".into(),
				control: "size".into(),
			},
			Some(block()),
		)
	}

	fn values(unified: bool) -> Values {
		[
			("mode", json!("SCULPT")),
			("tool_settings.sculpt.brush.size", json!(35)),
			("tool_settings.sculpt.unified_paint_settings.size", json!(80)),
			("tool_settings.sculpt.brush.use_unified_size", json!(unified)),
		]
		.into_iter()
		.map(|(k, v)| (k.to_owned(), v))
		.collect()
	}

	#[test]
	fn block_paths() {
		assert_eq!(
			key().paths(),
			[
				"mode",
				"tool_settings.sculpt.brush.size",
				"tool_settings.sculpt.unified_paint_settings.size",
				"tool_settings.sculpt.brush.use_unified_size"
			]
		);
		let empty = RadialKey::new(Settings::default(), None);
		assert_eq!(empty.paths(), ["mode"]);
	}

	#[test]
	fn effective_value() {
		let v = values(true);
		assert_eq!(
			key().value(&View {
				values: &v,
				online: true
			}),
			Some(80.0)
		);
		let v = values(false);
		assert_eq!(
			key().value(&View {
				values: &v,
				online: true
			}),
			Some(35.0)
		);
	}

	#[test]
	fn press_sends_the_block_as_is() {
		let v = values(true);
		let command = key()
			.press(&View {
				values: &v,
				online: true,
			})
			.unwrap();
		assert_eq!(command.op, "operator.run");
		assert_eq!(command.params, *block());
		let missing = RadialKey::new(
			Settings {
				mode: "SCULPT".into(),
				control: "size".into(),
			},
			None,
		);
		assert!(
			missing
				.press(&View {
					values: &v,
					online: true
				})
				.is_none()
		);
	}

	#[test]
	fn angle_in_degrees() {
		let k = RadialKey::new(
			Settings {
				mode: "SCULPT".into(),
				control: "angle".into(),
			},
			None,
		);
		assert_eq!(k.format(std::f64::consts::FRAC_PI_2), "90°");
	}
}
