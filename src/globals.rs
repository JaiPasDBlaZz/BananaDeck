//! Global plugin settings (#38): bridge address and pages per mode. Stored in the
//! host's global settings (`setGlobalSettings`), so they persist across launches.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::imports;
use crate::layouts::Layout;
use crate::pages::{Config, EDITORS, GROUPS};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Globals {
	/// Bridge address; empty: `hub::DEFAULT_URL`.
	pub bridge: String,
	/// Switch pages when the mode changes.
	pub follow: bool,
	/// Also switch pages for the editor under the mouse; off: for the modes only.
	pub follow_editors: bool,
	/// Profile name (Elgato) or profile folder name (OpenDeck).
	pub profile: String,
	/// Page of each mode group; `null`: no page. Missing: the default page.
	pub modes: HashMap<String, Option<u32>>,
	/// Page of each editor (`pages::EDITORS`); `null`: follows the mode. Missing: the
	/// editor's default page.
	pub editors: HashMap<String, Option<u32>>,
	/// Stream Decks (device ids) left alone: no Blender page is created or shown on them.
	/// The add-on's installer writes this list too (OpenDeck).
	pub decks_off: Vec<String>,
	/// Pages not wanted on a Stream Deck (device id → page numbers): never created nor shown
	/// there, the deck keeps the page it shows. Chosen in the add-on (“Choose decks and pages”).
	pub pages_off: BTreeMap<String, Vec<u32>>,
	/// Elgato app: place of the last profile installed from Blender, per Stream Deck model
	/// (`Layout::suffix`), see `imports`.
	pub imports: BTreeMap<String, u32>,
	/// Show those profiles; off: the plugin's own pages.
	pub use_imports: bool,
	/// Icon pack in use on every page (`packs`); empty: the built-in icons.
	pub icon_pack: String,
}

impl Default for Globals {
	fn default() -> Self {
		let config = Config::default();
		Self {
			bridge: String::new(),
			follow: config.enabled,
			follow_editors: config.follow_editors,
			profile: config.profile,
			modes: HashMap::new(),
			editors: HashMap::new(),
			decks_off: Vec::new(),
			pages_off: BTreeMap::new(),
			imports: BTreeMap::new(),
			use_imports: true,
			icon_pack: String::new(),
		}
	}
}

impl Globals {
	/// Reads the host settings; an unreadable field falls back to its default.
	pub fn from_value(value: &serde_json::Value) -> Self {
		// Field by field: one unreadable value must not reset the bridge address, the pages
		// or the decks left alone.
		fn field<T: serde::de::DeserializeOwned>(value: &serde_json::Value, name: &str) -> Option<T> {
			serde_json::from_value(value.get(name)?.clone()).ok()
		}
		fn pages(value: &serde_json::Value, name: &str) -> HashMap<String, Option<u32>> {
			let entries = value.get(name).and_then(|v| v.as_object());
			entries
				.into_iter()
				.flatten()
				.filter_map(|(key, page)| Some((key.clone(), serde_json::from_value(page.clone()).ok()?)))
				.collect()
		}
		let defaults = Self::default();
		let mut globals = Self {
			bridge: field(value, "bridge").unwrap_or(defaults.bridge),
			follow: field(value, "follow").unwrap_or(defaults.follow),
			follow_editors: field(value, "follow_editors").unwrap_or(defaults.follow_editors),
			profile: field(value, "profile").unwrap_or(defaults.profile),
			modes: pages(value, "modes"),
			editors: pages(value, "editors"),
			decks_off: value
				.get("decks_off")
				.and_then(|v| v.as_array())
				.into_iter()
				.flatten()
				.filter_map(|id| id.as_str().map(str::to_owned))
				.collect(),
			pages_off: pages_off(value),
			imports: field(value, "imports").unwrap_or_default(),
			use_imports: field(value, "use_imports").unwrap_or(true),
			icon_pack: field::<String>(value, "icon_pack")
				.filter(|id| crate::packs::valid_id(id))
				.unwrap_or_default(),
		};
		globals.bridge = globals.bridge.trim().trim_end_matches('/').to_owned();
		if globals.profile.trim().is_empty() {
			globals.profile = Config::default().profile;
		}
		globals.imports.retain(|model, place| {
			(1..=imports::PLACES).contains(place) && Layout::ALL.iter().any(|l| l.suffix() == model)
		});
		// Known groups only, and the default page does not need to be stored.
		globals.modes.retain(|g, page| {
			GROUPS
				.iter()
				.any(|(known, default)| known == g && *page != Some(*default))
		});
		globals
			.editors
			.retain(|e, page| EDITORS.iter().any(|(known, _, default)| known == e && page != default));
		globals
	}

	/// Whether page `page` is wanted on the Stream Deck `device`.
	pub fn page_wanted(&self, device: &str, page: u32) -> bool {
		!self.pages_off.get(device).is_some_and(|off| off.contains(&page))
	}

	/// Effective address: `BANANA_DECK_BRIDGE` (development) wins over the settings.
	pub fn url(&self, env: Option<String>, default: &str) -> String {
		env.filter(|u| !u.trim().is_empty())
			.or_else(|| (!self.bridge.is_empty()).then(|| self.bridge.clone()))
			.unwrap_or_else(|| default.to_owned())
	}

	/// Profile installed from Blender to show on this model, instead of the plugin's own.
	pub fn imported(&self, layout: Layout) -> Option<String> {
		let wanted = self.use_imports && self.profile == Config::default().profile;
		let place = self.imports.get(layout.suffix()).filter(|_| wanted)?;
		Some(imports::place(*place))
	}

	pub fn pages(&self) -> Config {
		Config {
			enabled: self.follow,
			follow_editors: self.follow_editors,
			profile: self.profile.clone(),
			editors: self.editors.clone(),
			modes: self.modes.clone(),
		}
	}

	/// Full mode table for the inspector: `[{mode, page, default}]`.
	pub fn table(&self) -> Vec<serde_json::Value> {
		GROUPS
			.iter()
			.map(|(group, default)| {
				let page = self.modes.get(*group).copied().unwrap_or(Some(*default));
				serde_json::json!({"mode": group, "page": page, "default": default})
			})
			.collect()
	}

	/// Full editor table for the inspector: `[{editor, label, page, default}]`.
	pub fn editor_table(&self) -> Vec<serde_json::Value> {
		EDITORS
			.iter()
			.map(|(editor, label, default)| {
				let page = self.editors.get(*editor).copied().unwrap_or(*default);
				serde_json::json!({"editor": editor, "label": label, "page": page, "default": default})
			})
			.collect()
	}
}

/// `pages_off` of the host settings: unreadable entries are left out, empty lists too.
pub fn pages_off(value: &serde_json::Value) -> BTreeMap<String, Vec<u32>> {
	let decks = value.get("pages_off").and_then(|v| v.as_object());
	decks
		.into_iter()
		.flatten()
		.filter_map(|(deck, pages)| {
			let mut pages: Vec<u32> = pages
				.as_array()?
				.iter()
				.filter_map(|p| p.as_u64()?.try_into().ok())
				.collect();
			pages.sort_unstable();
			pages.dedup();
			(!pages.is_empty()).then(|| (deck.clone(), pages))
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use serde_json::json;

	use super::*;

	#[test]
	fn defaults_and_tolerant_reading() {
		let g = Globals::from_value(&json!(null));
		assert_eq!(g, Globals::default());
		assert!(g.follow);
		let g = Globals::from_value(
			&json!({"bridge": " ws://10.0.0.2:17112/ ", "modes": {"SCULPT": 4, "POSE": null, "UNKNOWN": 1, "EDIT": 1}}),
		);
		assert_eq!(g.bridge, "ws://10.0.0.2:17112");
		assert_eq!(g.modes.get("SCULPT"), Some(&Some(4)));
		assert_eq!(g.modes.get("POSE"), Some(&None));
		assert!(!g.modes.contains_key("UNKNOWN"));
		assert!(!g.modes.contains_key("EDIT"), "default page not stored");
	}

	#[test]
	fn one_unreadable_field_does_not_reset_the_others() {
		let g = Globals::from_value(&json!({
			"bridge": "ws://pc:17112", "follow": "yes", "profile": 3,
			"modes": {"SCULPT": 4, "POSE": "x", "WEIGHT_PAINT": -1},
			"editors": ["ShaderNodeTree"],
			"decks_off": ["sd-A", 7, null, "sd-B"]
		}));
		assert_eq!(g.bridge, "ws://pc:17112");
		assert!(g.follow, "default");
		assert_eq!(g.profile, Config::default().profile);
		assert_eq!(g.modes.get("SCULPT"), Some(&Some(4)));
		assert!(!g.modes.contains_key("POSE") && !g.modes.contains_key("WEIGHT_PAINT"));
		assert!(g.editors.is_empty());
		assert_eq!(g.decks_off, ["sd-A", "sd-B"]);
	}

	#[test]
	fn decks_left_alone() {
		assert!(Globals::default().decks_off.is_empty(), "every deck by default");
		let g = Globals::from_value(&json!({"decks_off": ["sd-A"]}));
		assert_eq!(g.decks_off, ["sd-A"]);
		assert_eq!(Globals::from_value(&serde_json::to_value(&g).unwrap()), g);
	}

	#[test]
	fn pages_left_out_per_deck() {
		assert!(Globals::default().page_wanted("sd-A", 2), "every page by default");
		let g = Globals::from_value(&json!({
			"pages_off": {"sd-A": [5, 2, 2, "x", -1], "sd-B": [], "sd-C": "all"}
		}));
		assert_eq!(g.pages_off, BTreeMap::from([("sd-A".to_owned(), vec![2, 5])]));
		assert!(!g.page_wanted("sd-A", 2));
		assert!(g.page_wanted("sd-A", 3));
		assert!(g.page_wanted("sd-B", 2));
		// Written back as it was read.
		let again = Globals::from_value(&serde_json::to_value(&g).unwrap());
		assert_eq!(again, g);
	}

	#[test]
	fn profile_installed_from_blender() {
		let mut g = Globals::from_value(&json!({"imports": {"XL": 2, "Plus": 99, "?": 1}}));
		assert_eq!(g.imported(Layout::Xl).as_deref(), Some("My Blender 2"));
		assert_eq!(g.imported(Layout::Plus), None, "no such place");
		assert_eq!(Globals::from_value(&serde_json::to_value(&g).unwrap()), g);
		g.use_imports = false;
		assert_eq!(g.imported(Layout::Xl), None);
		g.use_imports = true;
		g.profile = "Mine".into();
		assert_eq!(g.imported(Layout::Xl), None, "a profile chosen by hand wins");
	}

	#[test]
	fn icon_pack_in_use() {
		assert_eq!(Globals::default().icon_pack, "", "built-in icons");
		let g = Globals::from_value(&json!({"icon_pack": "banana"}));
		assert_eq!(g.icon_pack, "banana");
		assert_eq!(Globals::from_value(&serde_json::to_value(&g).unwrap()), g);
		for bad in [json!("../x"), json!(3), json!(""), json!("a/b")] {
			assert_eq!(Globals::from_value(&json!({"icon_pack": bad})).icon_pack, "");
		}
	}

	#[test]
	fn effective_address() {
		let g = Globals {
			bridge: "ws://pc:17112".into(),
			..Default::default()
		};
		assert_eq!(g.url(None, "ws://d"), "ws://pc:17112");
		assert_eq!(g.url(Some("ws://env".into()), "ws://d"), "ws://env");
		assert_eq!(Globals::default().url(None, "ws://d"), "ws://d");
	}

	#[test]
	fn table_round_trip() {
		let g = Globals::from_value(&json!({"modes": {"SCULPT": 4, "POSE": null}, "follow": false}));
		let table = g.table();
		assert_eq!(table.len(), GROUPS.len());
		assert_eq!(table[2], json!({"mode": "SCULPT", "page": 4, "default": 2}));
		assert_eq!(table[3], json!({"mode": "SCULPT/MASK", "page": 40, "default": 40}));
		assert_eq!(table[4]["page"], json!(null));
		let again = Globals::from_value(&serde_json::to_value(&g).unwrap());
		assert_eq!(again, g, "persistence: what is stored reads back the same");
		assert!(!again.pages().enabled);
		assert_eq!(again.pages().page_for_mode("SCULPT"), Some(4));
	}

	#[test]
	fn editor_table_round_trip() {
		// Older settings stored plain numbers; unknown editors and defaults are dropped.
		let g = Globals::from_value(&json!({"editors": {
			"ShaderNodeTree": 16, "GeometryNodeTree": 13, "VIEW_3D": 3, "TextureNodeTree": null
		}}));
		assert_eq!(g.editors.get("ShaderNodeTree"), Some(&Some(16)));
		assert!(!g.editors.contains_key("GeometryNodeTree"), "default page not stored");
		assert!(!g.editors.contains_key("VIEW_3D"));
		assert!(
			!g.editors.contains_key("CompositorNodeTree"),
			"default (none) not stored"
		);
		let table = g.editor_table();
		assert_eq!(table.len(), EDITORS.len());
		assert_eq!(
			table[0],
			json!({"editor": "GeometryNodeTree", "label": "Geometry Nodes", "page": 13, "default": 13})
		);
		assert_eq!(table[1]["page"], json!(16));
		assert_eq!(table[2]["page"], json!(15), "Compositor default");
		let off = Globals::from_value(&json!({"editors": {"GeometryNodeTree": null}}));
		assert_eq!(off.pages().page_for_editor("GeometryNodeTree"), None);
		let again = Globals::from_value(&serde_json::to_value(&off).unwrap());
		assert_eq!(again, off);
	}
}
