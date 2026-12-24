//! What each visible key watches, and what it shows.
//!
//! Pure part, with no network or host: keys are added and removed, bridge events are
//! passed in, and it returns the minimal list of updates to send to the host. A
//! change only wakes the keys that watch one of the changed paths, and an image or a
//! title identical to the one already shown is never sent again.
//!

use std::collections::{BTreeSet, HashMap};

use serde_json::Value;

use crate::bridge::{Event, Values};

/// What a key shows. `None`: nothing enforced (empty title, manifest image).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Visual {
	pub title: Option<String>,
	/// Image as a data URL (`data:image/svg+xml;base64,…`).
	pub image: Option<String>,
}

/// A bridge command (ops from COMMANDS.md).
#[derive(Clone, Debug, PartialEq)]
pub struct Command {
	pub op: String,
	pub params: Value,
}

/// Bridge state seen by a key at render time.
pub struct View<'a> {
	pub values: &'a Values,
	/// Connected to Blender and state received.
	pub online: bool,
}

impl View<'static> {
	/// No value, offline: for paths that do not depend on the state.
	pub fn empty() -> Self {
		static NONE: std::sync::LazyLock<Values> = std::sync::LazyLock::new(Values::default);
		View {
			values: &NONE,
			online: false,
		}
	}
}

impl View<'_> {
	pub fn get(&self, path: &str) -> &Value {
		self.values.get(path).unwrap_or(&Value::Null)
	}
}

/// A key's logic, built from its settings. Pure: it says which paths it watches,
/// what it shows and what a press sends.
pub trait KeyLogic: Send + Sync {
	fn paths(&self) -> Vec<String>;
	fn render(&self, view: &View) -> Visual;
	fn press(&self, view: &View) -> Option<Command>;

	/// Commands of a press, sent in order (stops at the first error). By default, the
	/// single command from `press`; empty: press refused.
	fn press_all(&self, view: &View) -> Vec<Command> {
		self.press(view).into_iter().collect()
	}

	/// Command of a dial turned by `ticks` (`pressed`: turned while held down); `None`:
	/// not a dial, or nothing to adjust.
	fn rotate(&self, _view: &View, _ticks: i16, _pressed: bool) -> Option<Command> {
		None
	}

	/// Name of the icon derived from the action (#31), for the inspector; `None`: no
	/// catalog icon (initials, the action's own rendering).
	fn auto_icon(&self) -> Option<&'static str> {
		None
	}
}

/// Key update: only the `Some` fields changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
	pub id: String,
	pub title: Option<Option<String>>,
	pub image: Option<Option<String>>,
}

struct Key {
	logic: Box<dyn KeyLogic>,
	paths: Vec<String>,
	shown: Option<Visual>,
}

#[derive(Default)]
pub struct Store {
	keys: HashMap<String, Key>,
	values: Values,
	online: bool,
	/// Paths watched outside keys (page switching…).
	pinned: BTreeSet<String>,
}

impl Store {
	pub fn new() -> Self {
		Self::default()
	}

	/// Adds a key that appears, or replaces its logic (settings changed).
	/// Returns what must be shown right away.
	pub fn set(&mut self, id: &str, logic: Box<dyn KeyLogic>) -> Option<Update> {
		let paths = logic.paths();
		let shown = self.keys.remove(id).and_then(|key| key.shown);
		self.keys.insert(id.to_owned(), Key { logic, paths, shown });
		self.refresh(id)
	}

	/// The key disappeared (page change): the host forgets what it showed.
	pub fn remove(&mut self, id: &str) {
		self.keys.remove(id);
	}

	/// Paths always watched, even without a visible key.
	pub fn pin<I: IntoIterator<Item = S>, S: Into<String>>(&mut self, paths: I) {
		self.pinned.extend(paths.into_iter().map(Into::into));
	}

	/// Sorted union of the paths watched by visible keys and of the pinned paths.
	pub fn paths(&self) -> Vec<String> {
		let all: BTreeSet<&String> = self
			.keys
			.values()
			.flat_map(|key| &key.paths)
			.chain(&self.pinned)
			.collect();
		all.into_iter().cloned().collect()
	}

	/// Applies a bridge event and returns the keys to redraw.
	pub fn apply(&mut self, event: &Event) -> Vec<Update> {
		let changed: Option<Vec<String>> = match event {
			Event::Connected { .. }
			| Event::DeckAdd { .. }
			| Event::ProfileInstall { .. }
			| Event::PluginSettings { .. } => return Vec::new(),
			Event::Disconnected => {
				self.values.clear();
				self.online = false;
				None
			}
			Event::State(values) => {
				self.values = values.clone();
				self.online = true;
				None
			}
			Event::Changes(values) => {
				self.values.extend(values.iter().map(|(k, v)| (k.clone(), v.clone())));
				Some(values.keys().cloned().collect())
			}
		};
		let mut ids: Vec<String> = self
			.keys
			.iter()
			.filter(|(_, key)| changed.as_ref().is_none_or(|c| key.paths.iter().any(|p| c.contains(p))))
			.map(|(id, _)| id.clone())
			.collect();
		ids.sort();
		ids.iter().filter_map(|id| self.refresh(id)).collect()
	}

	/// Draws every key again (the icon pack changed).
	pub fn refresh_all(&mut self) -> Vec<Update> {
		let mut ids: Vec<String> = self.keys.keys().cloned().collect();
		ids.sort();
		ids.iter().filter_map(|id| self.refresh(id)).collect()
	}

	/// Icon derived from the key's action.
	pub fn auto_icon(&self, id: &str) -> Option<&'static str> {
		self.keys.get(id)?.logic.auto_icon()
	}

	/// What the key shows (last render).
	pub fn shown(&self, id: &str) -> Option<Visual> {
		self.keys.get(id)?.shown.clone()
	}

	/// Commands to send for a press on the key (empty: refused).
	pub fn press(&self, id: &str) -> Vec<Command> {
		let Some(key) = self.keys.get(id) else {
			return Vec::new();
		};
		key.logic.press_all(&View {
			values: &self.values,
			online: self.online,
		})
	}

	/// Command for a dial turned on the key `id`.
	pub fn rotate(&self, id: &str, ticks: i16, pressed: bool) -> Option<Command> {
		self.keys.get(id)?.logic.rotate(
			&View {
				values: &self.values,
				online: self.online,
			},
			ticks,
			pressed,
		)
	}

	fn refresh(&mut self, id: &str) -> Option<Update> {
		let view = View {
			values: &self.values,
			online: self.online,
		};
		let key = self.keys.get_mut(id)?;
		let next = key.logic.render(&view);
		let before = key.shown.replace(next.clone());
		let title = (before.as_ref().map(|v| &v.title) != Some(&next.title)).then_some(next.title);
		let image = (before.as_ref().map(|v| &v.image) != Some(&next.image)).then_some(next.image);
		(title.is_some() || image.is_some()).then(|| Update {
			id: id.to_owned(),
			title,
			image,
		})
	}
}

#[cfg(test)]
mod tests {
	use std::sync::Arc;
	use std::sync::atomic::{AtomicUsize, Ordering};

	use serde_json::json;

	use super::*;

	/// Test key: shows the value of its paths, counts its renders.
	struct Probe {
		paths: Vec<&'static str>,
		renders: Arc<AtomicUsize>,
	}

	impl KeyLogic for Probe {
		fn paths(&self) -> Vec<String> {
			self.paths.iter().map(|p| p.to_string()).collect()
		}
		fn render(&self, view: &View) -> Visual {
			self.renders.fetch_add(1, Ordering::SeqCst);
			if !view.online {
				return Visual {
					title: Some("offline".into()),
					image: None,
				};
			}
			let text: Vec<String> = self.paths.iter().map(|p| view.get(p).to_string()).collect();
			Visual {
				title: Some(text.join(" ")),
				image: Some("img".into()),
			}
		}
		fn press(&self, view: &View) -> Option<Command> {
			view.online.then(|| Command {
				op: "mode.set".into(),
				params: json!({"mode": view.get("mode")}),
			})
		}
	}

	fn probe(paths: &[&'static str]) -> (Box<dyn KeyLogic>, Arc<AtomicUsize>) {
		let renders = Arc::new(AtomicUsize::new(0));
		(
			Box::new(Probe {
				paths: paths.to_vec(),
				renders: renders.clone(),
			}),
			renders,
		)
	}

	fn values(v: serde_json::Value) -> Values {
		v.as_object()
			.unwrap()
			.iter()
			.map(|(k, v)| (k.clone(), v.clone()))
			.collect()
	}

	fn ids(updates: &[Update]) -> Vec<&str> {
		updates.iter().map(|u| u.id.as_str()).collect()
	}

	#[test]
	fn sorted_path_union_without_duplicates() {
		let mut store = Store::new();
		store.set("a", probe(&["mode", "area.ui_type"]).0);
		store.set("b", probe(&["mode", "tool_settings.sculpt.brush"]).0);
		assert_eq!(store.paths(), ["area.ui_type", "mode", "tool_settings.sculpt.brush"]);
		store.remove("a");
		assert_eq!(store.paths(), ["mode", "tool_settings.sculpt.brush"]);
		store.pin(["area.ui_type", "mode"]);
		store.remove("b");
		assert_eq!(store.paths(), ["area.ui_type", "mode"]);
	}

	#[test]
	fn a_key_that_appears_is_drawn_right_away() {
		let mut store = Store::new();
		let update = store.set("a", probe(&["mode"]).0).unwrap();
		assert_eq!(update.title, Some(Some("offline".into())));
		assert_eq!(update.image, Some(None));
	}

	#[test]
	fn a_delta_only_wakes_the_affected_keys() {
		let mut store = Store::new();
		let (a, renders_a) = probe(&["mode"]);
		let (b, renders_b) = probe(&["tool_settings.sculpt.brush.size"]);
		store.set("a", a);
		store.set("b", b);
		let state = store.apply(&Event::State(values(
			json!({"mode": "OBJECT", "tool_settings.sculpt.brush.size": 50}),
		)));
		assert_eq!(ids(&state), ["a", "b"]);

		let before_b = renders_b.load(Ordering::SeqCst);
		let updates = store.apply(&Event::Changes(values(json!({"mode": "SCULPT"}))));
		assert_eq!(ids(&updates), ["a"]);
		assert_eq!(updates[0].title, Some(Some("\"SCULPT\"".into())));
		assert_eq!(updates[0].image, None, "image unchanged: not sent");
		assert_eq!(renders_b.load(Ordering::SeqCst), before_b, "b is not redrawn");
		assert!(renders_a.load(Ordering::SeqCst) >= 3);
	}

	#[test]
	fn nothing_identical_is_sent_again() {
		let mut store = Store::new();
		store.set("a", probe(&["mode"]).0);
		store.apply(&Event::State(values(json!({"mode": "OBJECT"}))));
		assert!(
			store
				.apply(&Event::Changes(values(json!({"mode": "OBJECT"}))))
				.is_empty()
		);
		assert!(store.apply(&Event::State(values(json!({"mode": "OBJECT"})))).is_empty());
		assert!(
			store.set("a", probe(&["mode"]).0).is_none(),
			"new settings, same render"
		);
	}

	#[test]
	fn disconnect_then_back() {
		let mut store = Store::new();
		store.set("a", probe(&["mode"]).0);
		store.apply(&Event::State(values(json!({"mode": "EDIT"}))));
		assert_eq!(store.press("a").len(), 1);

		let lost = store.apply(&Event::Disconnected);
		assert_eq!(lost[0].title, Some(Some("offline".into())));
		assert!(store.press("a").is_empty());

		let back = store.apply(&Event::State(values(json!({"mode": "EDIT"}))));
		assert_eq!(back[0].title, Some(Some("\"EDIT\"".into())));
		assert_eq!(
			store.press("a"),
			vec![Command {
				op: "mode.set".into(),
				params: json!({"mode": "EDIT"})
			}]
		);
	}

	#[test]
	fn reappearing_key_is_redrawn() {
		let mut store = Store::new();
		store.set("a", probe(&["mode"]).0);
		store.apply(&Event::State(values(json!({"mode": "EDIT"}))));
		store.remove("a");
		assert!(
			store.set("a", probe(&["mode"]).0).is_some(),
			"the host forgot the image"
		);
	}
}
