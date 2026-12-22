//! Link between the host (openaction keys), the store and the bridge.
//!
//! A single hub for the whole plugin. Actions tell it when a key appears, changes
//! settings, disappears or is pressed; it keeps the bridge's watch list up to date
//! and pushes to the host only the updates the store deems necessary.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use openaction::{get_connected_devices, get_instance};
use tokio::sync::broadcast::error::RecvError;

use crate::bridge::{Bridge, Event, Options, Reply, Values};
use crate::globals::Globals;
use crate::layouts::Layout;
use crate::pages::{
	BRUSH_TOOL, Brush, Config, Decision, Leave, PATH_BRUSH_TYPE, PATH_EDITOR, PATH_MODE, PATH_SPACE_MODE, PATH_TOOL,
	PATHS_BRUSH, Pages,
};
use crate::store::{KeyLogic, Store, Update};
use crate::{elgato_profile, host, imports};

/// Wait before following an editor change alone: going from the 3D viewport to the
/// Shader Editor, the mouse often crosses other editors.
const EDITOR_SETTLE: Duration = Duration::from_millis(150);
/// Time a Sculpt mask tool has to stay active before its page is shown: longer than a
/// shortcut with Ctrl, which brings the mask tools for a moment with the Bbrush add-on.
const MASK_HOLD: Duration = Duration::from_millis(350);
/// Paths of the active tool and of the Sculpt brush, for the mask page.
const TOOL_PATHS: [&str; 5] = [
	PATH_TOOL,
	PATH_BRUSH_TYPE,
	PATHS_BRUSH[0],
	PATHS_BRUSH[1],
	PATHS_BRUSH[2],
];

/// Default bridge address (the user's Blender). Global settings (#38) replace it;
/// `BANANA_DECK_BRIDGE` wins over them (development).
pub const DEFAULT_URL: &str = "ws://127.0.0.1:17112";

struct Hub {
	bridge: Bridge,
	store: Mutex<Store>,
	pages: Mutex<Pages>,
	/// Last page requested per device.
	applied: Mutex<HashMap<String, u32>>,
	/// Held during a page switch: one at a time, so that the last page wanted wins.
	switching: tokio::sync::Mutex<()>,
	/// Connected bridge: its name and version (`welcome`).
	server: Mutex<Option<String>>,
	/// Global settings in effect.
	globals: Mutex<Globals>,
	/// Decks left alone, as last read from the host's file (see `refresh_decks_off`).
	saved_decks_off: Mutex<Option<Vec<String>>>,
	/// Same for the pages left out per deck.
	saved_pages_off: Mutex<Option<BTreeMap<String, Vec<u32>>>>,
}

static HUB: OnceLock<Hub> = OnceLock::new();

/// Starts the bridge and the event loop. Call once, inside the tokio runtime.
pub fn start() {
	let url = std::env::var("BANANA_DECK_BRIDGE").unwrap_or_else(|_| DEFAULT_URL.into());
	log::info!("bridge: {url}");
	let bridge = Bridge::spawn(Options::new(url));
	let mut events = bridge.subscribe();
	if HUB
		.set(Hub {
			bridge,
			store: Mutex::new(Store::new()),
			pages: Mutex::new(Pages::new(Config::default())),
			applied: Mutex::new(HashMap::new()),
			switching: tokio::sync::Mutex::new(()),
			server: Mutex::new(None),
			globals: Mutex::new(Globals::default()),
			saved_decks_off: Mutex::new(None),
			saved_pages_off: Mutex::new(None),
		})
		.is_err()
	{
		log::warn!("hub already started");
		return;
	}
	{
		let mut store = hub().store.lock().unwrap();
		store.pin([PATH_MODE, PATH_EDITOR, PATH_SPACE_MODE]);
		store.pin(TOOL_PATHS);
		hub().bridge.watch(store.paths());
	}
	tokio::spawn(async move {
		loop {
			let event = match events.recv().await {
				Ok(event) => event,
				// Too far behind: start again from the full state known by the bridge.
				Err(RecvError::Lagged(missed)) => {
					log::warn!("hub: {missed} events skipped, resynchronizing");
					let values = hub().bridge.values();
					if values.is_empty() {
						Event::Disconnected
					} else {
						Event::State(values)
					}
				}
				Err(RecvError::Closed) => break,
			};
			match &event {
				Event::Connected { server } => {
					*hub().server.lock().unwrap() = Some(server.clone());
					crate::actions::slot::decks_changed().await;
					crate::actions::slot::announce();
					tokio::spawn(crate::actions::brush::fill_previews());
					crate::actions::radial::refresh();
					crate::actions::dial::refresh();
				}
				Event::DeckAdd { id, slot, item } => {
					tokio::spawn(crate::actions::slot::fill(id.clone(), slot.clone(), item.clone()));
				}
				Event::ProfileInstall { id, file, pages } => {
					tokio::spawn(install_profile(id.clone(), file.clone(), pages.clone()));
				}
				Event::PluginSettings { id, set } => {
					tokio::spawn(plugin_settings(id.clone(), set.clone()));
				}
				Event::Disconnected => *hub().server.lock().unwrap() = None,
				_ => {}
			}
			let updates = hub().store.lock().unwrap().apply(&event);
			follow_context(&event);
			push(updates).await;
		}
	});
}

/// Page switching from the mode, the hovered editor and the active tool.
fn follow_context(event: &Event) {
	/// Last values of `TOOL_PATHS`: a change only brings the paths that changed.
	static TOOL: Mutex<BTreeMap<&'static str, String>> = Mutex::new(BTreeMap::new());
	let text = |values: &Values, path: &str| values.get(path).and_then(|v| v.as_str()).map(String::from);
	let (decision, wait) = {
		let mut pages = hub().pages.lock().unwrap();
		match event {
			Event::Disconnected => {
				pages.forget();
				hub().applied.lock().unwrap().clear();
				TOOL.lock().unwrap().clear();
				return;
			}
			Event::State(values) | Event::Changes(values) => {
				let (mode, editor) = (text(values, PATH_MODE), text(values, PATH_EDITOR));
				// Present but not a string (editor without sub-mode): cleared.
				let space_mode = values.get(PATH_SPACE_MODE).map(|v| v.as_str().map(String::from));
				// Same for the tool and the brush: a mode without tools clears them.
				let mut tool = TOOL.lock().unwrap();
				let mut tool_changed = false;
				for path in TOOL_PATHS {
					let Some(value) = values.get(path) else { continue };
					tool_changed = true;
					match value.as_str() {
						Some(value) => tool.insert(path, value.to_owned()),
						None => tool.remove(path),
					};
				}
				if mode.is_none() && editor.is_none() && space_mode.is_none() && !tool_changed {
					return;
				}
				if tool_changed {
					let get = |path: &str| tool.get(path).map(String::as_str);
					let brush = get(PATHS_BRUSH[2]).map(|identifier| Brush {
						library_type: get(PATHS_BRUSH[0]).unwrap_or_default().to_owned(),
						library_identifier: get(PATHS_BRUSH[1]).unwrap_or_default().to_owned(),
						identifier: identifier.to_owned(),
					});
					pages.set_tool(get(PATH_TOOL), get(PATH_BRUSH_TYPE), brush);
				}
				drop(tool);
				let decision = pages.update_with_space_mode(
					mode.as_deref(),
					editor.as_deref(),
					space_mode.as_ref().map(|m| m.as_deref()),
				);
				if let Decision::Now(page) = decision {
					pages.shown(page);
				}
				(decision, pages.wait())
			}
			Event::Connected { .. }
			| Event::DeckAdd { .. }
			| Event::ProfileInstall { .. }
			| Event::PluginSettings { .. } => return,
		}
	};
	match decision {
		Decision::Nothing => {}
		Decision::Now(_) => {
			tokio::spawn(show_page());
		}
		Decision::Settle(_) | Decision::Hold(_) => {
			let hold = matches!(decision, Decision::Hold(_));
			tokio::spawn(async move {
				tokio::time::sleep(if hold { MASK_HOLD } else { EDITOR_SETTLE }).await;
				let settled = hub().pages.lock().unwrap().settled(wait);
				if !settled {
					return;
				}
				// A key held on the deck (Ctrl…) would be released by the page change.
				while hold && crate::actions::shortcut::holding() {
					tokio::time::sleep(EDITOR_SETTLE).await;
				}
				show_page().await;
			});
		}
	}
}

/// The Back key (the brush tool) was pressed while the Sculpt mask page is the one wanted: the
/// Sculpt page comes back, and Blender leaves the mask tool. `false`: the key does what it
/// always does.
pub fn leave_mask_page(id: &str) -> bool {
	let leave = {
		let mut pages = hub().pages.lock().unwrap();
		let Some(leave) = pages.leave_mask() else {
			return false;
		};
		if let Decision::Now(page) = pages.update(None, None) {
			pages.shown(page);
		}
		leave
	};
	let (op, params) = match leave {
		Leave::Nothing => (None, serde_json::Value::Null),
		Leave::Tool => (
			Some("operator.run"),
			serde_json::json!({
				"idname": "wm.tool_set_by_id",
				"args": {"name": BRUSH_TOOL, "space_type": "VIEW_3D"},
				"execute": true,
			}),
		),
		Leave::Brush(brush) => {
			// Unknown (the plugin started on a mask brush): the Draw brush of Blender.
			let brush = brush.unwrap_or_else(|| Brush {
				library_type: "ESSENTIALS".into(),
				library_identifier: String::new(),
				identifier: "brushes/essentials_brushes-mesh_sculpt.blend/Brush/Draw".into(),
			});
			(
				Some("brush.activate"),
				serde_json::json!({
					"mode": "SCULPT",
					"asset_library_type": brush.library_type,
					"asset_library_identifier": brush.library_identifier,
					"relative_asset_identifier": brush.identifier,
				}),
			)
		}
	};
	let key = id.to_owned();
	in_order(id, async move {
		show_page().await;
		let Some(op) = op else { return };
		let reply = hub().bridge.command(op, params).await;
		if !reply.ok {
			log::warn!(
				"leaving the mask page, {op} refused ({}): {}",
				reply.code,
				reply.error.unwrap_or_default()
			);
			alert(&key).await;
		}
	});
	true
}

/// Shows the page wanted now on every deck. The page is read once the previous switch is
/// over: the last one wanted always wins.
async fn show_page() {
	let _turn = hub().switching.lock().await;
	let (page, profile) = {
		let pages = hub().pages.lock().unwrap();
		let Some(page) = pages.wanted() else { return };
		(page, pages.config.profile.clone())
	};
	let devices = get_connected_devices().await;
	if devices.is_empty() {
		log::warn!("page {page}: no device connected");
	}
	refresh_decks_off();
	let globals = globals();
	for (device, info) in &devices {
		if globals.decks_off.contains(device) {
			// Turned on again later: its page is requested.
			hub().applied.lock().unwrap().remove(device);
			continue;
		}
		if !globals.page_wanted(device, page) {
			// Not one of the pages chosen for this deck: it keeps the page it shows.
			log::debug!("page {page}: not wanted on {device}");
			continue;
		}
		if hub().applied.lock().unwrap().get(device) == Some(&page) {
			continue;
		}
		let layout = Layout::of_device(info.r#type, info.size.rows, info.size.columns);
		let shown = layout
			.and_then(|l| globals.imported(l))
			.unwrap_or_else(|| profile.clone());
		match host::switch_page(device, layout, &shown, page).await {
			Ok(Some(name)) => log::info!("page: {name} on {device}"),
			Ok(None) => log::info!("page: no profile “{profile}/{page}” on {device}, create it in the host"),
			Err(error) => {
				log::warn!("page {page} on {device}: {error:#}");
				continue;
			}
		}
		hub().applied.lock().unwrap().insert(device.clone(), page);
	}
}

/// A deck was plugged in: it gets the current page.
pub fn device_connected() {
	tokio::spawn(crate::actions::slot::decks_changed());
	tokio::spawn(show_page());
}

/// A deck was unplugged: its page is requested when it comes back.
pub fn device_disconnected(device: &str) {
	hub().applied.lock().unwrap().remove(device);
	tokio::spawn(crate::actions::slot::decks_changed());
}

/// Runs `work` in the background, after the previous work of the same `queue` (an instance
/// id). The host's events are handled one at a time: waiting for Blender or for the system
/// keyboard in an event handler would freeze every other key.
pub fn in_order(queue: &str, work: impl Future<Output = ()> + Send + 'static) {
	static LAST: Mutex<BTreeMap<String, tokio::task::JoinHandle<()>>> = Mutex::new(BTreeMap::new());
	let mut last = LAST.lock().unwrap();
	last.retain(|_, task| !task.is_finished());
	let previous = last.remove(queue);
	let task = tokio::spawn(async move {
		if let Some(previous) = previous {
			let _ = previous.await;
		}
		work.await;
	});
	last.insert(queue.to_owned(), task);
}

fn hub() -> &'static Hub {
	HUB.get().expect("hub::start was not called")
}

/// A key appears or its settings change.
pub async fn show(id: &str, logic: Box<dyn KeyLogic>) {
	let update = {
		let mut store = hub().store.lock().unwrap();
		let update = store.set(id, logic);
		hub().bridge.watch(store.paths());
		update
	};
	push(update).await;
}

/// The key leaves the screen (page change, removal).
pub fn hide(id: &str) {
	let mut store = hub().store.lock().unwrap();
	store.remove(id);
	hub().bridge.watch(store.paths());
}

/// Press from a key event: sends its commands without holding the next events back.
pub fn press_later(id: &str) {
	let key = id.to_owned();
	in_order(id, async move {
		press(&key).await;
	});
}

/// Press: sends the key's commands in order; an error shows as an alert on the
/// key. Returns the last answer (`None`: press refused).
pub async fn press(id: &str) -> Option<Reply> {
	let commands = hub().store.lock().unwrap().press(id);
	if commands.is_empty() {
		alert(id).await;
		return None;
	}
	let mut last = None;
	for command in commands {
		let reply = hub().bridge.command(&command.op, command.params).await;
		if !reply.ok {
			log::warn!(
				"{} refused ({}): {}",
				command.op,
				reply.code,
				reply.error.as_deref().unwrap_or_default()
			);
			alert(id).await;
			return Some(reply);
		}
		last = Some(reply);
	}
	last
}

/// The dial has something to adjust now (brush block received…).
pub fn rotate_ready(id: &str) -> Option<()> {
	hub().store.lock().unwrap().rotate(id, 1, false).map(|_| ())
}

/// Dial turned: sends its adjustment (errors are only logged: a dial sends many).
pub async fn rotate(id: &str, ticks: i16, pressed: bool) {
	let command = hub().store.lock().unwrap().rotate(id, ticks, pressed);
	let Some(command) = command else {
		return;
	};
	let reply = hub().bridge.command(&command.op, command.params).await;
	if !reply.ok {
		log::warn!(
			"{} refused ({}): {}",
			command.op,
			reply.code,
			reply.error.unwrap_or_default()
		);
	}
}

/// Icon derived from the key's action (inspector).
pub fn auto_icon(id: &str) -> Option<&'static str> {
	hub().store.lock().unwrap().auto_icon(id)
}

/// What the key shows now (preview in the inspector).
pub fn shown(id: &str) -> Option<crate::store::Visual> {
	hub().store.lock().unwrap().shown(id)
}

/// Raw message to the bridge (`deck_slots`).
pub fn send(message: serde_json::Value) {
	if let Some(hub) = HUB.get() {
		hub.bridge.send(message);
	}
}

/// Acknowledgement of a `deck_add`.
pub fn reply(id: serde_json::Value, result: Result<serde_json::Value, (u16, String)>) {
	hub().bridge.reply(id, result);
}

/// Global settings in effect.
pub fn globals() -> Globals {
	hub().globals.lock().unwrap().clone()
}

/// Takes the decks and the pages chosen in the add-on. Only a file that changed counts: a
/// choice made in an inspector is in effect before the host has saved it.
pub fn refresh_decks_off() {
	let saved = host::saved_decks_off();
	let mut last = hub().saved_decks_off.lock().unwrap();
	if *last != saved {
		if let Some(decks_off) = &saved {
			hub().globals.lock().unwrap().decks_off = decks_off.clone();
		}
		*last = saved;
	}
	drop(last);
	let saved = host::saved_pages_off();
	let mut last = hub().saved_pages_off.lock().unwrap();
	if *last != saved {
		if let Some(pages_off) = &saved {
			hub().globals.lock().unwrap().pages_off = pages_off.clone();
		}
		*last = saved;
	}
}

/// Bridge address in use now.
pub fn bridge_url() -> String {
	globals().url(std::env::var("BANANA_DECK_BRIDGE").ok(), DEFAULT_URL)
}

/// Applies global settings (read from the host or sent by an inspector): new
/// address tried right away, page table in effect, page reviewed.
pub fn apply_globals(globals: Globals) {
	let url = globals.url(std::env::var("BANANA_DECK_BRIDGE").ok(), DEFAULT_URL);
	let decks_changed = {
		let current = hub().globals.lock().unwrap();
		// A page turned on again is shown if it is the one wanted now.
		current.decks_off != globals.decks_off || current.pages_off != globals.pages_off
	};
	let pages_config = globals.pages();
	let decision = {
		let mut pages = hub().pages.lock().unwrap();
		let profiles = |g: &Globals| (g.profile.clone(), g.imports.clone(), g.use_imports);
		if profiles(&hub().globals.lock().unwrap()) != profiles(&globals) {
			hub().applied.lock().unwrap().clear(); // same page, in another profile
			pages.forget();
		}
		pages.config = pages_config;
		if decks_changed {
			pages.forget(); // a deck turned on gets the current page
		}
		let decision = pages.update(None, None);
		if let Decision::Now(page) = decision {
			pages.shown(page);
		}
		decision
	};
	// The Editor keys show whether the pages follow the editors.
	if crate::actions::editor::set_auto(globals.follow && globals.follow_editors) {
		tokio::spawn(redraw());
	}
	let pack = globals.icon_pack.clone();
	let pack_changed = hub().globals.lock().unwrap().icon_pack != pack;
	*hub().globals.lock().unwrap() = globals;
	if pack_changed {
		tokio::spawn(use_pack(pack));
	}
	hub().bridge.set_url(url);
	if decision != Decision::Nothing {
		tokio::spawn(show_page());
	}
}

/// Draws every key again: only the ones that changed are sent to the host.
async fn redraw() {
	let updates = hub().store.lock().unwrap().refresh_all();
	push(updates).await;
}

/// Reads the icon pack `id` (again) and draws every key with it. Off the event loop: a pack
/// is a folder of files.
async fn use_pack(id: String) {
	let changed = tokio::task::spawn_blocking(move || crate::packs::activate(&id)).await;
	if changed.unwrap_or(false) {
		redraw().await;
	}
}

/// The files of the pack in use changed: read them again.
pub async fn reload_pack() {
	use_pack(globals().icon_pack).await;
}

/// Connected bridge: its name and version; `None` when offline.
pub fn server() -> Option<String> {
	hub().server.lock().unwrap().clone()
}

/// `profile_install` received: the pages become a profile the plugin can show (`imports`).
async fn install_profile(id: serde_json::Value, file: String, pages: Vec<u32>) {
	let result = async {
		if host::IS_OPENDECK {
			anyhow::bail!("OpenDeck: the add-on installs the pages itself");
		}
		let plugin = host::plugin_folder()?;
		let done = tokio::task::spawn_blocking(move || {
			let last = globals().imports;
			imports::install(&plugin, file.as_ref(), &pages, |l| last.get(l.suffix()).copied())
		})
		.await??;
		let mut globals = globals();
		// Every place was used: the app still has an older profile of that name.
		let again = globals.imports.contains_key(done.layout.suffix()) && done.place == 1;
		globals.imports.insert(done.layout.suffix().to_owned(), done.place);
		globals.use_imports = true;
		openaction::set_global_settings(&globals).await?;
		let name = elgato_profile::name(&imports::place(done.place), done.layout);
		log::info!("profile installed: {name}, {} pages", done.pages);
		// Switching to the new profile makes the app install it.
		apply_globals(globals);
		Ok(serde_json::json!({"profile": name, "pages": done.pages, "used_before": again}))
	}
	.await
	.map_err(|error: anyhow::Error| (500, format!("{error:#}")));
	if let Err((_, error)) = &result {
		log::warn!("profile not installed: {error}");
	}
	reply(id, result);
}

/// `plugin_settings` received: the add-on reads the global settings and the connected Stream
/// Decks, and changes the fields of `set` like an inspector does.
async fn plugin_settings(id: serde_json::Value, set: Option<serde_json::Map<String, serde_json::Value>>) {
	let state = crate::catalog::globals_state(set.as_ref()).await;
	reply(id, Ok(state));
}

/// Commands a press would send now (`None`: press refused).
pub fn press_ready(id: &str) -> Option<()> {
	(!hub().store.lock().unwrap().press(id).is_empty()).then_some(())
}

/// One-off command (inspectors: catalogs…).
pub async fn command(op: &str, params: serde_json::Value) -> Reply {
	hub().bridge.command(op, params).await
}

/// Shows the host's alert on a key.
pub async fn alert(id: &str) {
	if let Some(instance) = get_instance(id.to_owned()).await
		&& let Err(error) = instance.show_alert().await
	{
		log::warn!("alert on {id}: {error}");
	}
}

async fn push(updates: impl IntoIterator<Item = Update>) {
	for update in updates {
		let Some(instance) = get_instance(update.id.clone()).await else {
			continue;
		};
		if let Some(title) = update.title
			&& let Err(error) = instance.set_title(title, None).await
		{
			log::warn!("title of {}: {error}", update.id);
		}
		if let Some(image) = update.image {
			if let Err(error) = instance.set_image(image.clone(), None).await {
				log::warn!("image of {}: {error}", update.id);
			}
			// Live preview in the inspector, if it is open (ignored otherwise).
			let _ = instance
				.send_to_property_inspector(serde_json::json!({"key": {"image": image}}))
				.await;
		}
	}
}
