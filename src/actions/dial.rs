//! Dial action (Stream Deck Plus dials, encoders). Two uses:
//!
//! - `value` (default): turning adjusts a Blender value, shown live on the touch strip.
//!   Targets: a brush setting (same blocks as the Radial Control action: size,
//!   strength, weight, angle… of a mode, following unified settings), the current
//!   frame, or any numeric path. Each tick sends `property.adjust` with
//!   `delta = ticks × step`; turning while the dial is held down uses a fine step (a
//!   coarse one for whole numbers like the frame).
//! - `actions`: turning right, turning left and pressing each run their own action: a
//!   key combination (real keystroke) or an operator. One tick = one run.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::actions::radial::{self, RadialKey};
use crate::keyboard::{self, Stroke};
use crate::render::{self, BG, BORDER, Key, MUTED, TEXT};
use crate::store::{Command, KeyLogic, View, Visual};
use crate::{hub, ids};

/// What the dial adjusts.
pub const TARGET_BRUSH: &str = "brush";
pub const TARGET_FRAME: &str = "frame";
pub const TARGET_PATH: &str = "path";
const FRAME_PATH: &str = "scene.frame_current";

/// Dial icon: knob with a mark.
const ICON_DIAL: &str = "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM12 7v5";

/// One action of the dial in `actions` use: a key combination or an operator.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Step {
	/// `shortcut`, `operator`; anything else: nothing.
	pub kind: String,
	/// Shortcut: Blender event name (`WHEELUPMOUSE` is not a key: use `NUMPAD_PLUS`…).
	pub key: String,
	pub ctrl: bool,
	pub shift: bool,
	pub alt: bool,
	pub oskey: bool,
	/// Operator `idname` (`screen.frame_offset`…) and its arguments.
	pub idname: String,
	pub args: serde_json::Map<String, Value>,
}

/// What a step does when run.
#[derive(Debug, PartialEq)]
pub enum Run {
	Keys(Vec<enigo::Key>),
	Command(Command),
}

impl Step {
	pub fn run(&self) -> Option<Run> {
		match self.kind.as_str() {
			"shortcut" if !self.key.trim().is_empty() => {
				keyboard::combo(self.key.trim(), self.ctrl, self.shift, self.alt, self.oskey)
					.ok()
					.map(Run::Keys)
			}
			"operator" if !self.idname.trim().is_empty() => Some(Run::Command(Command {
				op: "operator.run".into(),
				params: json!({"idname": self.idname.trim(), "args": self.args}),
			})),
			_ => None,
		}
	}
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
	/// `value` (default) or `actions`.
	pub kind: String,
	/// `actions`: turning right, turning left, pressing.
	pub right: Step,
	pub left: Step,
	pub press: Step,
	/// `brush` (default), `frame` or `path`.
	pub target: String,
	/// Brush: `mode.set` mode and control, as in the Radial Control action.
	pub mode: String,
	pub control: String,
	/// `path`: numeric data path from `bpy.context`.
	pub path: String,
	/// Change per tick; 0: the target's default step.
	pub step: f64,
	/// Caption on the strip; empty: derived from the target.
	pub label: String,
}

impl Settings {
	pub fn actions(&self) -> bool {
		self.kind == "actions"
	}

	fn target(&self) -> &str {
		match self.target.as_str() {
			TARGET_FRAME | TARGET_PATH => &self.target,
			_ => TARGET_BRUSH,
		}
	}
}

pub struct DialKey {
	settings: Settings,
	/// Brush target: Radial Control block (`None` until received).
	brush: Option<RadialKey>,
}

impl DialKey {
	pub fn new(settings: Settings, block: Option<Arc<Value>>) -> Self {
		let brush = (!settings.actions() && settings.target() == TARGET_BRUSH).then(|| {
			RadialKey::new(
				radial::Settings {
					mode: settings.mode.clone(),
					control: settings.control.clone(),
				},
				block,
			)
		});
		Self { settings, brush }
	}

	/// Path adjusted now.
	fn path(&self, view: &View) -> Option<String> {
		if self.settings.actions() {
			return None;
		}
		match self.settings.target() {
			TARGET_FRAME => Some(FRAME_PATH.to_owned()),
			TARGET_PATH => Some(self.settings.path.trim().to_owned()).filter(|p| !p.is_empty()),
			_ => self.brush.as_ref()?.path(view),
		}
	}

	/// Default step per tick of the target.
	fn default_step(&self) -> f64 {
		match self.settings.target() {
			TARGET_FRAME | TARGET_PATH => 1.0,
			_ => match self.settings.control.as_str() {
				"size" => 5.0,
				c if c.contains("angle") => 5f64.to_radians(),
				_ => 0.05,
			},
		}
	}

	/// Step per tick; `pressed`: fine step, or ×10 for whole-number targets.
	pub fn step(&self, pressed: bool) -> f64 {
		let step = if self.settings.step > 0.0 {
			self.settings.step
		} else {
			self.default_step()
		};
		match (pressed, self.settings.target()) {
			(false, _) => step,
			(true, TARGET_FRAME) => step * 10.0,
			// A brush size is a whole number of pixels: a smaller step would be rounded away.
			(true, TARGET_BRUSH) if self.settings.control == "size" => (step / 10.0).max(1.0),
			(true, _) => step / 10.0,
		}
	}

	fn caption(&self) -> String {
		if !self.settings.label.trim().is_empty() {
			return self.settings.label.trim().to_owned();
		}
		if self.settings.actions() {
			return "Dial".to_owned();
		}
		match self.settings.target() {
			TARGET_FRAME => "Frame".to_owned(),
			TARGET_PATH => {
				let path = self.settings.path.trim();
				path.rsplit('.').next().unwrap_or(path).to_owned()
			}
			_ => {
				let mode = crate::modes::by_id(&self.settings.mode).map_or("?", |m| m.label);
				format!("{} · {mode}", radial::control_label(&self.settings.control))
			}
		}
	}

	fn value_text(&self, view: &View) -> Option<String> {
		let value = view.get(&self.path(view)?).as_f64()?;
		Some(match (&self.brush, self.settings.target()) {
			(Some(brush), _) => brush.format(value),
			(None, TARGET_FRAME) => format!("{value:.0}"),
			_ if value.fract() == 0.0 => format!("{value:.0}"),
			_ => format!("{value:.2}"),
		})
	}
}

impl KeyLogic for DialKey {
	fn paths(&self) -> Vec<String> {
		if self.settings.actions() {
			return Vec::new();
		}
		match &self.brush {
			Some(brush) => brush.paths(),
			None => self.path(&View::empty()).into_iter().collect(),
		}
	}

	fn render(&self, view: &View) -> Visual {
		if !view.online {
			return Visual {
				title: None,
				image: Some(render::offline("offline")),
			};
		}
		let value = self.value_text(view);
		let caption = self.caption();
		let image = Key {
			bg: BG,
			border: BORDER,
			fg: TEXT,
			icon: if value.is_none() { Some(ICON_DIAL) } else { None },
			big: value.as_deref(),
			label: Some(&caption),
			label_color: Some(MUTED),
			opacity: if self.settings.actions() || self.path(view).is_some() {
				1.0
			} else {
				0.5
			},
			..Default::default()
		};
		Visual {
			title: None,
			image: Some(image.data_url()),
		}
	}

	/// A dial has no press of its own (see `rotate`).
	fn press(&self, _view: &View) -> Option<Command> {
		None
	}

	fn rotate(&self, view: &View, ticks: i16, pressed: bool) -> Option<Command> {
		if !view.online || ticks == 0 {
			return None;
		}
		let path = self.path(view)?;
		let delta = f64::from(ticks) * self.step(pressed);
		Some(Command {
			op: "property.adjust".into(),
			params: json!({"path": path, "delta": delta}),
		})
	}
}

/// Runs a step `times` times (actions use).
async fn run_step(step: &Step, times: u16) {
	let Some(run) = step.run() else {
		return;
	};
	for _ in 0..times.min(20) {
		let result = match &run {
			Run::Keys(keys) => keyboard::send(keys.clone(), Stroke::Click).await,
			Run::Command(command) => {
				let reply = hub::command(&command.op, command.params.clone()).await;
				if reply.ok {
					Ok(())
				} else {
					Err(anyhow::anyhow!("{} ({})", reply.error.unwrap_or_default(), reply.code))
				}
			}
		};
		if let Err(error) = result {
			log::warn!("dial: {error:#}");
			return;
		}
	}
}

async fn show(id: &str, settings: &Settings) {
	let block = if !settings.actions() && settings.target() == TARGET_BRUSH {
		radial::fetch_block(&radial::Settings {
			mode: settings.mode.clone(),
			control: settings.control.clone(),
		})
		.await
	} else {
		None
	};
	// Gone while Blender was answering.
	if VISIBLE.lock().unwrap().contains_key(id) {
		hub::show(id, Box::new(DialKey::new(settings.clone(), block))).await;
	}
}

/// Visible dials, by instance.
static VISIBLE: Mutex<BTreeMap<String, Settings>> = Mutex::new(BTreeMap::new());

fn show_later(id: &str, settings: &Settings) {
	let (key, settings) = (id.to_owned(), settings.clone());
	hub::in_order(id, async move { show(&key, &settings).await });
}

/// Connected to Blender: the dials that appeared before ask for their control again.
pub fn refresh() {
	for (id, settings) in VISIBLE.lock().unwrap().iter() {
		show_later(id, settings);
	}
}

/// `turned`: dials turned since they were pressed down (their release is not a press).
#[derive(Default)]
pub struct DialAction {
	turned: std::sync::Mutex<std::collections::HashSet<String>>,
}

#[async_trait]
impl Action for DialAction {
	const UUID: &'static str = ids::ACTION_DIAL;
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

	async fn dial_rotate(
		&self,
		instance: &Instance,
		settings: &Settings,
		ticks: i16,
		pressed: bool,
	) -> OpenActionResult<()> {
		if pressed {
			self.turned.lock().unwrap().insert(instance.instance_id.clone());
		}
		let (id, settings) = (instance.instance_id.clone(), settings.clone());
		hub::in_order(&instance.instance_id, async move {
			if settings.actions() {
				let step = if ticks > 0 { &settings.right } else { &settings.left };
				run_step(step, ticks.unsigned_abs()).await;
				return;
			}
			// Brush block missing (Blender closed when the dial appeared): ask again.
			if settings.target() == TARGET_BRUSH && hub::rotate_ready(&id).is_none() {
				show(&id, &settings).await;
			}
			hub::rotate(&id, ticks, pressed).await;
		});
		Ok(())
	}

	async fn dial_down(&self, instance: &Instance, _: &Settings) -> OpenActionResult<()> {
		self.turned.lock().unwrap().remove(&instance.instance_id);
		Ok(())
	}

	/// Actions use: the press step, unless the dial was turned while held down.
	async fn dial_up(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		let turned = self.turned.lock().unwrap().remove(&instance.instance_id);
		if settings.actions() && !turned {
			let step = settings.press.clone();
			hub::in_order(&instance.instance_id, async move { run_step(&step, 1).await });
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

	fn block() -> Arc<Value> {
		Arc::new(json!({
			"idname": "wm.radial_control",
			"mode": "SCULPT",
			"args": {
				"data_path_primary": "tool_settings.sculpt.brush.size",
				"data_path_secondary": "tool_settings.sculpt.unified_paint_settings.size",
				"use_secondary": "tool_settings.sculpt.brush.use_unified_size",
			}
		}))
	}

	fn values(pairs: &[(&str, Value)]) -> Values {
		pairs.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect()
	}

	#[test]
	fn brush_size_follows_unified_settings() {
		let dial = DialKey::new(
			Settings {
				mode: "SCULPT".into(),
				control: "size".into(),
				..Default::default()
			},
			Some(block()),
		);
		let v = values(&[
			("tool_settings.sculpt.brush.use_unified_size", json!(true)),
			("tool_settings.sculpt.unified_paint_settings.size", json!(50)),
		]);
		let view = View {
			values: &v,
			online: true,
		};
		let command = dial.rotate(&view, 2, false).unwrap();
		assert_eq!(command.op, "property.adjust");
		assert_eq!(
			command.params,
			json!({"path": "tool_settings.sculpt.unified_paint_settings.size", "delta": 10.0})
		);
		assert_eq!(
			dial.rotate(&view, -1, true).unwrap().params["delta"],
			json!(-1.0),
			"fine step: at least one pixel"
		);
		assert!(
			dial.paths()
				.contains(&"tool_settings.sculpt.brush.use_unified_size".to_owned())
		);
		assert_eq!(dial.value_text(&view).as_deref(), Some("50"));
	}

	#[test]
	fn actions_use() {
		let settings: Settings = serde_json::from_value(json!({
			"kind": "actions",
			"right": {"kind": "shortcut", "key": "RIGHT_ARROW"},
			"left": {"kind": "operator", "idname": "screen.frame_offset", "args": {"delta": -1}},
			"press": {"kind": "shortcut", "key": ""},
		}))
		.unwrap();
		assert!(settings.actions());
		assert!(matches!(settings.right.run(), Some(Run::Keys(_))));
		assert_eq!(
			settings.left.run(),
			Some(Run::Command(Command {
				op: "operator.run".into(),
				params: json!({"idname": "screen.frame_offset", "args": {"delta": -1}}),
			}))
		);
		assert_eq!(settings.press.run(), None, "empty key");
		let dial = DialKey::new(settings, None);
		assert!(dial.paths().is_empty());
		let v = Values::default();
		let view = View {
			values: &v,
			online: true,
		};
		assert!(
			dial.rotate(&view, 1, false).is_none(),
			"actions do not go through the store"
		);
		assert_eq!(dial.caption(), "Dial");
	}

	#[test]
	fn frame_and_custom_path() {
		let frame = DialKey::new(
			Settings {
				target: TARGET_FRAME.into(),
				..Default::default()
			},
			None,
		);
		let v = values(&[(FRAME_PATH, json!(12))]);
		let view = View {
			values: &v,
			online: true,
		};
		assert_eq!(frame.paths(), vec![FRAME_PATH.to_owned()]);
		assert_eq!(frame.rotate(&view, 1, false).unwrap().params["delta"], json!(1.0));
		assert_eq!(
			frame.rotate(&view, 1, true).unwrap().params["delta"],
			json!(10.0),
			"coarse"
		);
		assert_eq!(frame.caption(), "Frame");
		let custom = DialKey::new(
			Settings {
				target: TARGET_PATH.into(),
				path: " active_object.location[2] ".into(),
				step: 0.1,
				..Default::default()
			},
			None,
		);
		assert_eq!(custom.paths(), vec!["active_object.location[2]".to_owned()]);
		assert_eq!(
			custom.rotate(&view, 3, false).unwrap().params["delta"]
				.as_f64()
				.map(|d| (d * 10.0).round()),
			Some(3.0)
		);
		let empty = DialKey::new(
			Settings {
				target: TARGET_PATH.into(),
				..Default::default()
			},
			None,
		);
		assert!(empty.rotate(&view, 1, false).is_none(), "no path");
		let offline = View {
			values: &v,
			online: false,
		};
		assert!(frame.rotate(&offline, 1, false).is_none());
	}
}
