//! Script action: runs a Python file in Blender (`script.run {path}`) in one press.
//!
//! `target` says where: empty (Auto) for the editor under the mouse, `mode:<mode.set mode>` or
//! `editor:<Area.ui_type>`, sent as the `mode` or `editor` param.
//!
//! A key of the bundled pages names a script of the plugin (`scripts::BUNDLED_PREFIX`): it is
//! copied to the scripts folder when the key first shows, and the key then holds its path.
//!
//! The file is read by Blender on every press: the key always runs the saved version. The
//! inspector picks, creates, edits and runs the script through the `script` request
//! (files: `scripts`), and shows what the last run printed or its error.
//!
//! Inspector requests, `{request: "script", id, do, …}`:
//! - `list` → `{folder, scripts: [{path, name}]}`;
//! - `read {path}` → `{source}`; `save {path, source, base}`; `new {name}` → `{path}`;
//! - `browse` → `{path}` (system file dialog, `null`: cancelled);
//! - `run {path, target}` → `{run}`, like a press.
//!
//! A refused request answers `{error}`. After a press, the plugin pushes `{run}` without
//! `id`: `{path, ok, error, line, traceback, output}`.

use openaction::{Action, Instance, OpenActionResult, async_trait};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::bridge::{Reply, SCRIPT_OP};
use crate::render::{self, BG, BORDER, Key, MUTED, TEXT};
use crate::store::{Command, KeyLogic, View, Visual};
use crate::{dialog, hub, icons, ids, scripts};

/// Color of the Script keys.
const COLOR: &str = "#7FD6B5";
const ICON: &str = "script";

const SCRIPT_FILE: dialog::Wanted = dialog::Wanted {
	title: "Choose a Blender script",
	label: "Python",
	extension: "py",
	uti: "public.python-script",
};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
	/// Absolute path of the `.py` file.
	pub path: String,
	/// Where it runs: empty (Auto), `mode:SCULPT`, `editor:ShaderNodeTree`.
	pub target: String,
	/// Label shown, empty: the file name.
	pub label: String,
	/// Forced icon, caption hidden (#37).
	#[serde(flatten)]
	pub look: icons::Look,
}

pub struct ScriptKey {
	settings: Settings,
}

impl ScriptKey {
	pub fn new(settings: Settings) -> Self {
		Self { settings }
	}

	fn label(&self) -> &str {
		match self.settings.label.trim() {
			"" => scripts::stem(&self.settings.path),
			label => label,
		}
	}
}

fn run_command(path: &str, target: &str) -> Command {
	let mut params = json!({"path": path.trim()});
	// Anything else is Auto: the add-on chooses the editor under the mouse.
	if let Some((kind @ ("mode" | "editor"), value)) = target.trim().split_once(':')
		&& !value.is_empty()
	{
		params[kind] = value.into();
	}
	Command {
		op: SCRIPT_OP.into(),
		params,
	}
}

impl KeyLogic for ScriptKey {
	fn auto_icon(&self) -> Option<&'static str> {
		Some(ICON)
	}

	fn paths(&self) -> Vec<String> {
		Vec::new()
	}

	fn render(&self, view: &View) -> Visual {
		if !view.online {
			return Visual {
				title: None,
				image: Some(render::offline("offline")),
			};
		}
		let empty = self.settings.path.trim().is_empty();
		let art = self.settings.look.art(icons::Icon::path_named(ICON, COLOR), COLOR);
		let image = Key {
			bg: BG,
			border: BORDER,
			fg: TEXT,
			art: art.as_ref(),
			big: Some(if empty { "Script" } else { self.label() }),
			label: if empty {
				Some("choose a file")
			} else {
				self.settings.look.detail(Some("Script"))
			},
			label_color: Some(MUTED),
			opacity: if empty { 0.6 } else { 1.0 },
			..Default::default()
		};
		Visual {
			title: None,
			image: Some(image.data_url()),
		}
	}

	fn press(&self, view: &View) -> Option<Command> {
		(view.online && !self.settings.path.trim().is_empty())
			.then(|| run_command(&self.settings.path, &self.settings.target))
	}
}

/// Outcome of a run, for the inspector.
fn outcome(path: &str, reply: &Reply) -> Value {
	let details = reply.result.as_ref().unwrap_or(&Value::Null);
	let error = (!reply.ok).then(|| match &reply.error {
		Some(error) if error.contains("unknown op") => {
			"the BananaDeck add-on is too old to run scripts: update it in Blender".into()
		}
		Some(error) => error.clone(),
		None => "the script failed".to_owned(),
	});
	json!({
		"path": path,
		"ok": reply.ok,
		"error": error,
		"line": details["line"],
		"traceback": details["traceback"],
		"output": details["output"],
	})
}

/// Answer to a `script` request of the inspector, without its `id`.
async fn request(payload: &Value) -> anyhow::Result<Value> {
	let text = |key: &str| payload[key].as_str().unwrap_or_default();
	let folder = || scripts::folder().ok_or_else(|| anyhow::anyhow!("no folder for the scripts on this system"));
	Ok(match text("do") {
		"list" => {
			let folder = folder()?;
			let found: Vec<Value> = scripts::list(&folder)
				.iter()
				.filter_map(|path| path.to_str())
				.map(|path| json!({"path": path, "name": scripts::stem(path)}))
				.collect();
			json!({"folder": folder, "scripts": found})
		}
		"read" => json!({"source": scripts::read(text("path"))?}),
		"save" => {
			scripts::save(text("path"), text("source"), text("base"))?;
			json!({})
		}
		"new" => json!({"path": scripts::create(&folder()?, text("name"))?}),
		"browse" => {
			let folder = folder()?;
			std::fs::create_dir_all(&folder)?;
			json!({"path": dialog::browse(&folder, &SCRIPT_FILE).await?})
		}
		"run" => {
			let path = text("path");
			let command = run_command(path, text("target"));
			json!({"run": outcome(path, &hub::command(&command.op, command.params).await)})
		}
		other => anyhow::bail!("unknown script request: {other}"),
	})
}

/// Settings with the script of the plugin they name installed (`scripts::install_bundled`),
/// saved on the key; unchanged for any other path.
async fn with_bundled(instance: &Instance, settings: &Settings) -> Settings {
	let installed = crate::host::plugin_folder()
		.ok()
		.zip(scripts::folder())
		.and_then(|(plugin, folder)| scripts::install_bundled(&settings.path, &plugin.join("scripts"), &folder));
	let Some(path) = installed.as_deref().and_then(|path| path.to_str()) else {
		return settings.clone();
	};
	let settings = Settings {
		path: path.to_owned(),
		..settings.clone()
	};
	if let Err(error) = instance.set_settings(&settings).await {
		log::warn!("bundled script path not saved: {error}");
	}
	settings
}

pub struct ScriptAction;

#[async_trait]
impl Action for ScriptAction {
	const UUID: &'static str = ids::ACTION_SCRIPT;
	type Settings = Settings;

	async fn will_appear(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		let settings = with_bundled(instance, settings).await;
		hub::show(&instance.instance_id, Box::new(ScriptKey::new(settings))).await;
		Ok(())
	}

	async fn did_receive_settings(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		hub::show(&instance.instance_id, Box::new(ScriptKey::new(settings.clone()))).await;
		Ok(())
	}

	async fn will_disappear(&self, instance: &Instance, _: &Settings) -> OpenActionResult<()> {
		hub::hide(&instance.instance_id);
		Ok(())
	}

	/// In the background: host events are handled one at a time, and a script can be long.
	async fn key_up(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		let id = instance.instance_id.clone();
		let path = settings.path.clone();
		tokio::spawn(async move {
			let Some(reply) = hub::press(&id).await else {
				return;
			};
			let Some(instance) = openaction::get_instance(id).await else {
				return;
			};
			if reply.ok {
				let _ = instance.show_ok().await;
			}
			// Ignored by the host when the inspector is closed.
			let _ = instance
				.send_to_property_inspector(json!({"run": outcome(&path, &reply)}))
				.await;
		});
		Ok(())
	}

	/// In the background too: the file dialog stays open as long as the user wants.
	async fn send_to_plugin(&self, instance: &Instance, _: &Settings, payload: &Value) -> OpenActionResult<()> {
		if payload["request"] != "script" {
			return crate::catalog::relay(instance, payload).await;
		}
		let id = instance.instance_id.clone();
		let payload = payload.clone();
		tokio::spawn(async move {
			let mut answer = request(&payload)
				.await
				.unwrap_or_else(|error| json!({"error": error.to_string()}));
			answer["id"] = payload["id"].clone();
			if let Some(instance) = openaction::get_instance(id).await {
				let _ = instance.send_to_property_inspector(answer).await;
			}
		});
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::bridge::Values;

	fn key(path: &str, label: &str) -> ScriptKey {
		ScriptKey::new(Settings {
			path: path.into(),
			label: label.into(),
			..Default::default()
		})
	}

	#[test]
	fn label_from_the_file_name() {
		assert_eq!(key("/home/me/clean_up.py", "").label(), "clean_up");
		assert_eq!(key("/home/me/clean_up.py", " Clean ").label(), "Clean");
	}

	#[test]
	fn press_sends_the_path() {
		let values = Values::new();
		let view = |online| View {
			values: &values,
			online,
		};
		let command = key(" /s/x.py ", "").press(&view(true)).unwrap();
		assert_eq!(
			(command.op.as_str(), command.params),
			("script.run", json!({"path": "/s/x.py"}))
		);
		for (target, params) in [
			("mode:SCULPT", json!({"path": "/s/x.py", "mode": "SCULPT"})),
			(
				"editor:ShaderNodeTree",
				json!({"path": "/s/x.py", "editor": "ShaderNodeTree"}),
			),
			("mode:", json!({"path": "/s/x.py"})),
			("elsewhere:UV", json!({"path": "/s/x.py"})),
		] {
			let mut key = key("/s/x.py", "");
			key.settings.target = target.into();
			assert_eq!(key.press(&view(true)).unwrap().params, params, "{target}");
		}
		assert!(key("", "").press(&view(true)).is_none());
		assert!(key("/s/x.py", "").press(&view(false)).is_none());
	}

	#[test]
	fn outcome_for_the_inspector() {
		let failed = outcome(
			"/s/x.py",
			&Reply {
				ok: false,
				code: 500,
				result: Some(json!({"line": 3, "traceback": "…", "output": "a\n"})),
				error: Some("ValueError: no (line 3)".into()),
			},
		);
		assert_eq!((&failed["line"], &failed["output"]), (&json!(3), &json!("a\n")));
		let old = outcome(
			"/s/x.py",
			&Reply {
				ok: false,
				code: 400,
				result: None,
				error: Some("unknown op: 'script.run'".into()),
			},
		);
		assert!(old["error"].as_str().unwrap().contains("update it"));
	}
}
