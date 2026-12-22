//! Relays bridge catalogs to the inspectors.
//!
//! The bridge refuses HTTP requests coming from an inspector (CORS): each inspector
//! therefore goes through the plugin, with `sendToPlugin`. All actions share the same
//! protocol, used by the `pi/lib/pi.js` library:
//!
//! - `{request: "catalog", id, name, params}` → `{id, catalog: name, result}` or
//!   `{id, catalog: name, error, offline}`;
//! - `{request: "status", id}` → `{id, status: {online, server}}`;
//! - `{request: "icons", id}` → `{id, icons: [{name, label, d}], auto}`: the icon
//!   catalog (#31) and the icon derived for the inspector's key;
//! - `{request: "globals", id, set?}` → global settings (#38): `set` (fields of
//!   `Globals`) changes them, applies them and stores them in the host; the answer gives
//!   the connection state and the page table;
//! - `{request: "packs", id, do}` → `{packs: [{id, name, author, license, count, samples,
//!   problems, bundled}], active, folder}`: the icon packs (`packs`). `do`: `list`,
//!   `refresh` (the files changed), `add` (a `.zip` chosen in a file dialog → `added`, or
//!   `cancelled`), `create` (a pack with every built-in icon → `created`), `share` (a `.zip` of the
//!   user's pack in use → `shared: {file, count, notes}`), `open` (the folder of the packs). The pack in use is the global setting `icon_pack`;
//! - `{request: "key", id}` → `{id, key: {image, title}}`: what the inspector's key
//!   shows (live preview); the plugin also pushes `{key}` on every
//!   change.
//!
//! `name` is a known catalog (`brushes`, `brush_previews`, `ops`, `menus`,
//! `editors`, `radial_controls`, `keymap`): the inspector cannot run any other
//! command.
//!
//! Offline: the last known result of each catalog is kept (in memory and on disk,
//! in the OS cache folder) and returned with `stale: true` and `saved_at`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use openaction::{Instance, OpenActionResult};
use serde_json::{Value, json};

use crate::hub;
use crate::layouts::Layout;

/// Catalog → bridge op.
const CATALOGS: &[(&str, &str)] = &[
	("brushes", "query.brushes"),
	("brush_previews", "query.brush_previews"),
	("ops", "query.ops"),
	("menus", "query.menus"),
	("editors", "query.editors"),
	("radial_controls", "query.radial_controls"),
	("keymap", "query.keymap"),
];

/// A larger image of a pack is not sent to the icon list of an inspector.
const MAX_PREVIEW: usize = 96 * 1024;

const PACK_FILE: crate::dialog::Wanted = crate::dialog::Wanted {
	title: "Choose an icon pack",
	label: "Icon pack",
	extension: "zip",
	uti: "public.zip-archive",
};

/// Answer to a `packs` request of the settings, without its `id`.
async fn packs_request(payload: &Value) -> anyhow::Result<Value> {
	use crate::packs;
	let folder = packs::user_folder().ok_or_else(|| anyhow::anyhow!("no folder for the packs on this system"))?;
	let mut answer = json!({});
	match payload["do"].as_str().unwrap_or_default() {
		"list" => {}
		// The files of a pack changed: the keys are drawn again.
		"refresh" => hub::reload_pack().await,
		"add" => {
			let start = crate::scripts::data_base().unwrap_or_else(|| folder.clone());
			let Some(file) = crate::dialog::browse(&start, &PACK_FILE).await? else {
				return Ok(json!({"cancelled": true}));
			};
			let target = folder.clone();
			answer["added"] = json!(tokio::task::spawn_blocking(move || packs::add(file.as_ref(), &target)).await??);
		}
		"create" => {
			let target = folder.clone();
			let created = tokio::task::spawn_blocking(move || packs::create(&target, "")).await??;
			answer["created"] = json!(created.file_name().map(|n| n.to_string_lossy()));
			answer["path"] = json!(created);
			if payload["open"] != false {
				crate::dialog::open_folder(&created)?;
			}
		}
		// A .zip of the pack in use, next to the packs folder, shown in the file manager.
		"share" => {
			let id = hub::globals().icon_pack;
			let source =
				packs::find(&folder, &id).ok_or_else(|| anyhow::anyhow!("choose one of your own packs first"))?;
			let out = folder.with_file_name("shared-icon-packs");
			let shared = tokio::task::spawn_blocking(move || packs::share(&source, &out)).await??;
			answer["shared"] = json!({"file": shared.file, "count": shared.count, "notes": shared.notes});
			if let Some(parent) = shared.file.parent().filter(|_| payload["open"] != false) {
				crate::dialog::open_folder(parent)?;
			}
		}
		"open" => {
			std::fs::create_dir_all(&folder)?;
			crate::dialog::open_folder(&folder)?;
		}
		other => anyhow::bail!("unknown packs request: {other}"),
	}
	let list = tokio::task::spawn_blocking(packs::list).await?;
	let mut summaries = vec![packs::Pack::default().summary()];
	summaries.extend(list.iter().map(packs::Pack::summary));
	answer["packs"] = json!(summaries);
	answer["folder"] = json!(folder);
	answer["active"] = json!(hub::globals().icon_pack);
	Ok(answer)
}

pub fn op_for(name: &str) -> Option<&'static str> {
	CATALOGS.iter().find(|(n, _)| *n == name).map(|(_, op)| *op)
}

/// Answer to an inspector request; `None` if it is not about catalogs.
/// `instance`: id of the inspector's key (`key` request).
pub async fn answer(payload: &Value) -> Option<Value> {
	answer_for(payload, "").await
}

/// Global settings state for the inspector (#38).
async fn globals_answer(id: Value) -> Value {
	let globals = hub::globals();
	let server = hub::server();
	let mut decks: Vec<Value> = openaction::get_connected_devices()
		.await
		.iter()
		.map(|(deck, info)| {
			let layout = Layout::of_device(info.r#type, info.size.rows, info.size.columns);
			json!({
				"id": deck,
				"name": info.name,
				"model": layout.map(Layout::suffix),
				"on": !globals.decks_off.contains(deck),
			})
		})
		.collect();
	decks.sort_by_key(|d| d["id"].to_string());
	json!({
		"id": id,
		"host": if crate::host::IS_OPENDECK { "opendeck" } else { "elgato" },
		"decks": decks,
		"globals": {
			"bridge": globals.bridge,
			"follow": globals.follow,
			"follow_editors": globals.follow_editors,
			"profile": globals.profile,
			"modes": globals.table(),
			"editors": globals.editor_table(),
			"decks_off": globals.decks_off,
			"pages_off": globals.pages_off,
			"imports": globals.imports,
			"use_imports": globals.use_imports,
			"icon_pack": globals.icon_pack,
		},
		"url": hub::bridge_url(),
		"default_url": hub::DEFAULT_URL,
		"env": std::env::var("BANANA_DECK_BRIDGE").ok().filter(|u| !u.trim().is_empty()),
		"status": {"online": server.is_some(), "server": server},
		"log": crate::logging::path().map(|p| p.display().to_string()),
		"keystrokes": crate::keyboard::status(),
	})
}

/// Global settings and connected Stream Decks, after changing the fields of `set` (fields of
/// `Globals`): applied and stored in the host. For the inspectors and for the add-on.
pub async fn globals_state(set: Option<&serde_json::Map<String, Value>>) -> Value {
	hub::refresh_decks_off();
	if let Some(patch) = set {
		let mut value = serde_json::to_value(hub::globals()).unwrap_or_default();
		if let Some(current) = value.as_object_mut() {
			for (k, v) in patch {
				current.insert(k.clone(), v.clone());
			}
		}
		let globals = crate::globals::Globals::from_value(&value);
		hub::apply_globals(globals.clone());
		if let Err(error) = openaction::set_global_settings(&globals).await {
			log::warn!("global settings not saved: {error}");
		}
	}
	globals_answer(Value::Null).await
}

async fn answer_for(payload: &Value, instance: &str) -> Option<Value> {
	let id = payload["id"].clone();
	match payload["request"].as_str()? {
		"icons" => {
			// `image`: what the icon pack in use shows instead of the drawing `d`.
			let pack = crate::packs::active();
			let icons: Vec<Value> = crate::icons::PATHS
				.iter()
				.map(|(name, d)| {
					let image = pack.icon(name).or_else(|| pack.key(name));
					let image = image
						.map(|i| i.preview(crate::render::TEXT))
						.filter(|url| url.len() < MAX_PREVIEW);
					json!({"name": name, "label": crate::icons::label(name), "d": d, "image": image})
				})
				.collect();
			Some(json!({"id": id, "icons": icons, "auto": hub::auto_icon(instance)}))
		}
		"globals" => {
			let mut state = globals_state(payload.get("set").and_then(Value::as_object)).await;
			state["id"] = id;
			Some(state)
		}
		"key" => {
			let shown = hub::shown(instance);
			Some(json!({"id": id, "key": shown.map(|v| json!({"image": v.image, "title": v.title}))}))
		}
		"status" => {
			let server = hub::server();
			Some(json!({"id": id, "status": {"online": server.is_some(), "server": server}}))
		}
		"catalog" => {
			let name = payload["name"].as_str().unwrap_or_default();
			let Some(op) = op_for(name) else {
				return Some(json!({"id": id, "catalog": name, "error": format!("unknown catalog: {name}")}));
			};
			let params = match &payload["params"] {
				Value::Object(_) => payload["params"].clone(),
				_ => json!({}),
			};
			let key = cache_key(name, &params);
			let reply = hub::command(op, params).await;
			Some(match reply.result {
				Some(result) if reply.ok => {
					remember(&key, &result);
					json!({"id": id, "catalog": name, "result": result})
				}
				_ => {
					let offline = hub::server().is_none();
					match recall(&key).filter(|_| offline) {
						Some((result, saved_at)) => json!({
							"id": id, "catalog": name, "result": result, "stale": true, "saved_at": saved_at,
						}),
						None => json!({
							"id": id,
							"catalog": name,
							"error": reply.error.unwrap_or_else(|| "catalog unavailable".into()),
							"offline": offline,
						}),
					}
				}
			})
		}
		_ => None,
	}
}

/// Call from `send_to_plugin` of every action. Answered in the background, in order: a
/// catalog waits for Blender, the keys must not.
pub async fn relay(instance: &Instance, payload: &Value) -> OpenActionResult<()> {
	let (id, payload) = (instance.instance_id.clone(), payload.clone());
	if payload["request"] == "packs" {
		// On its own: the file dialog stays open as long as the user wants.
		tokio::spawn(async move {
			let mut answer = packs_request(&payload)
				.await
				.unwrap_or_else(|error| json!({"error": format!("{error:#}")}));
			answer["id"] = payload["id"].clone();
			if let Some(instance) = openaction::get_instance(id).await {
				let _ = instance.send_to_property_inspector(answer).await;
			}
		});
		return Ok(());
	}
	hub::in_order("inspector", async move {
		let Some(reply) = answer_for(&payload, &id).await else {
			return;
		};
		if let Some(instance) = openaction::get_instance(id).await
			&& let Err(error) = instance.send_to_property_inspector(reply).await
		{
			log::warn!("inspector: {error}");
		}
	});
	Ok(())
}

// --- Last known catalog ------------------------------------------------------------------

type Saved = (Value, u64);

fn memory() -> &'static Mutex<HashMap<String, Saved>> {
	static MEMORY: OnceLock<Mutex<HashMap<String, Saved>>> = OnceLock::new();
	MEMORY.get_or_init(Default::default)
}

fn cache_key(name: &str, params: &Value) -> String {
	let mut key = name.to_owned();
	if let Value::Object(map) = params {
		let mut pairs: Vec<_> = map.iter().collect();
		pairs.sort_by(|a, b| a.0.cmp(b.0));
		for (k, v) in pairs {
			key += &format!("-{k}-{}", v.as_str().map_or_else(|| v.to_string(), str::to_owned));
		}
	}
	key.chars()
		.map(|c| {
			if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
				c
			} else {
				'_'
			}
		})
		.collect()
}

/// OS cache folder: `%LOCALAPPDATA%`, `~/Library/Caches`, `$XDG_CACHE_HOME`
/// or `~/.cache`, then `banana-deck/catalogs`.
fn cache_dir() -> Option<PathBuf> {
	let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
	let base = if cfg!(windows) {
		env("LOCALAPPDATA")
	} else if cfg!(target_os = "macos") {
		env("HOME").map(|h| h.join("Library/Caches"))
	} else {
		env("XDG_CACHE_HOME").or_else(|| env("HOME").map(|h| h.join(".cache")))
	}?;
	Some(base.join("banana-deck").join("catalogs"))
}

fn remember(key: &str, result: &Value) {
	let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
	memory().lock().unwrap().insert(key.to_owned(), (result.clone(), now));
	let Some(dir) = cache_dir() else { return };
	let body = json!({"saved_at": now, "result": result}).to_string();
	if let Err(error) =
		std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join(format!("{key}.json")), body))
	{
		log::debug!("catalog cache {key}: {error}");
	}
}

fn recall(key: &str) -> Option<Saved> {
	if let Some(saved) = memory().lock().unwrap().get(key) {
		return Some(saved.clone());
	}
	let text = std::fs::read_to_string(cache_dir()?.join(format!("{key}.json"))).ok()?;
	let mut saved: Value = serde_json::from_str(&text).ok()?;
	let saved = (saved["result"].take(), saved["saved_at"].as_u64().unwrap_or(0));
	memory().lock().unwrap().insert(key.to_owned(), saved.clone());
	Some(saved)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn only_known_catalogs() {
		assert_eq!(op_for("brushes"), Some("query.brushes"));
		assert_eq!(op_for("radial_controls"), Some("query.radial_controls"));
		assert_eq!(op_for("operator.run"), None);
		assert_eq!(op_for("context"), None);
		assert_eq!(op_for("brush_previews"), Some("query.brush_previews"));
	}

	#[test]
	fn stable_and_safe_cache_key() {
		assert_eq!(cache_key("ops", &json!({})), "ops");
		assert_eq!(cache_key("ops", &json!({"category": "mesh"})), "ops-category-mesh");
		assert_eq!(
			cache_key("x", &json!({"b": "../..", "a": 1})),
			cache_key("x", &json!({"a": 1, "b": "../.."}))
		);
		assert!(!cache_key("x", &json!({"b": "../../etc"})).contains('/'));
	}
}
