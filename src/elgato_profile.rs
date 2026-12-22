//! Elgato profiles (`.streamDeckProfile`), one per Stream Deck model, built from the
//! OpenDeck XL pages (#27, `layouts`). Pure part:
//! the archive's files as (path, JSON text); the example `build_elgato_profiles` zips them.
//!
//! Format of Stream Deck 6.5+ (profile version 3.0, read from an exported profile):
//! `package.json`, `Profiles/<P>.sdProfile/manifest.json` (page list) and one
//! `Profiles/<P>.sdProfile/Profiles/<PAGE>/manifest.json` per page, keys addressed
//! `"column,row"`. The “Default” page is an extra empty page outside the list: page N
//! of `switchToProfile` is the N-th entry of the list.

use serde_json::{Map, Value, json};

use crate::layouts::Layout;

/// Profile name for a model, as declared in the manifest: “Blender XL”…
pub fn name(profile: &str, layout: Layout) -> String {
	format!("{profile} {}", layout.suffix())
}

/// Stable identifier of a page (`index`) or of the profile (`u32::MAX`), so that
/// rebuilding gives the same archive.
pub fn uuid(kind: u16, index: u32) -> String {
	format!("B3D5E000-{kind:04X}-4000-8000-{index:012X}")
}

/// Elgato action of an OpenDeck key (`None`: key not from this plugin, or empty).
pub fn action(key: &Value, plugin_name: &str, version: &str, page: u32, slot: usize) -> Option<Value> {
	let action = key.get("action")?;
	let uuid = action["uuid"].as_str()?;
	if !uuid.starts_with(crate::ids::PLUGIN) {
		return None;
	}
	Some(json!({
		"ActionID": self::uuid(2, page * 100 + slot as u32).to_lowercase(),
		"LinkedTitle": true,
		"Name": action["name"].as_str().unwrap_or(""),
		"Plugin": {"Name": plugin_name, "UUID": crate::ids::PLUGIN, "Version": version},
		"Resources": null,
		"Settings": key.get("settings").cloned().unwrap_or_else(|| json!({})),
		"State": 0,
		"States": [{
			"FontFamily": "", "FontSize": 12, "FontStyle": "", "FontUnderline": false,
			"OutlineThickness": 2, "ShowTitle": true, "TitleAlignment": "bottom",
			"TitleColor": "#ffffff"
		}],
		"UUID": uuid,
	}))
}

fn page_manifest(keys: Map<String, Value>, dials: Map<String, Value>, name: &str) -> String {
	let controller = |actions: Map<String, Value>, kind: &str| {
		let actions = if actions.is_empty() {
			Value::Null
		} else {
			Value::Object(actions)
		};
		json!({"Actions": actions, "Type": kind})
	};
	let mut controllers = Vec::new();
	if !dials.is_empty() {
		controllers.push(controller(dials, "Encoder"));
	}
	controllers.push(controller(keys, "Keypad"));
	json!({"Controllers": controllers, "Icon": "", "Name": name}).to_string()
}

/// Files of the archive for `pages` = (number, name, OpenDeck XL page), sorted by number.
pub fn build(manifest: &Value, layout: Layout, pages: &[(u32, String, Value)]) -> Vec<(String, String)> {
	let plugin_name = manifest["Name"].as_str().unwrap_or("");
	let version = manifest["Version"].as_str().unwrap_or("");
	let profile = format!("Profiles/{}.sdProfile", uuid(0, 0));
	let default_page = uuid(3, 0);
	let mut files = vec![(
		"package.json".to_owned(),
		json!({
			"AppVersion": "6.5.0", "DeviceModel": layout.model(), "DeviceSettings": null,
			"FormatVersion": 1, "OSType": "Windows", "OSVersion": "10.0",
			"RequiredPlugins": [crate::ids::PLUGIN],
		})
		.to_string(),
	)];
	let ids: Vec<String> = pages.iter().map(|(n, _, _)| uuid(1, *n)).collect();
	files.push((
		format!("{profile}/manifest.json"),
		json!({
			"Device": {"Model": layout.model()},
			"Name": name("Blender", layout),
			"Pages": {
				"Current": "00000000-0000-0000-0000-000000000000",
				"Default": default_page.to_lowercase(),
				"Pages": ids.iter().map(|i| i.to_lowercase()).collect::<Vec<_>>(),
			},
			"Version": "3.0",
		})
		.to_string(),
	));
	files.push((
		format!("{profile}/Profiles/{default_page}/manifest.json"),
		page_manifest(Map::new(), Map::new(), ""),
	));
	for ((n, name, page), id) in pages.iter().zip(&ids) {
		let mut actions = Map::new();
		let xl = page["keys"].as_array().cloned().unwrap_or_default();
		let columns = layout.columns();
		for (slot, key) in layout.adapt(&xl).iter().enumerate() {
			if let Some(a) = action(key, plugin_name, version, *n, slot) {
				actions.insert(format!("{},{}", slot % columns, slot / columns), a);
			}
		}
		let mut dials = Map::new();
		for (i, dial) in layout.dials(page).iter().enumerate() {
			// Slots after the keys, for a distinct `ActionID`.
			if let Some(a) = action(dial, plugin_name, version, *n, layout.keys() + i) {
				dials.insert(format!("{i},0"), a);
			}
		}
		files.push((
			format!("{profile}/Profiles/{id}/manifest.json"),
			page_manifest(actions, dials, name),
		));
	}
	files
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn pages_keep_their_numbers_and_keys() {
		let manifest = json!({"Name": "BananaDeck", "Version": "0.1.0.0"});
		let key = |uuid: &str, settings: Value| json!({"action": {"uuid": uuid, "name": "Mode"}, "settings": settings});
		let mut keys = vec![Value::Null; 32];
		keys[8] = key("jaipasdblazz.banana-deck.mode", json!({"mode": "", "toggle": false}));
		keys[31] = key("com.elgato.other", json!({}));
		let pages = vec![
			(0, "Object".to_owned(), json!({"keys": keys})),
			(
				1,
				"Edit".to_owned(),
				json!({"keys": [], "sliders": [key("jaipasdblazz.banana-deck.dial", json!({"control": "size"}))]}),
			),
		];
		let files = build(&manifest, Layout::Xl, &pages);
		assert_eq!(files.len(), 2 + 1 + 2, "package, profile, default page, 2 pages");
		let profile: Value = serde_json::from_str(&files[1].1).unwrap();
		let list = profile["Pages"]["Pages"].as_array().unwrap();
		assert_eq!(list.len(), 2);
		assert!(
			!list.contains(&profile["Pages"]["Default"]),
			"default page outside the list"
		);
		let first: Value = serde_json::from_str(&files[3].1).unwrap();
		assert!(files[3].0.ends_with(&format!("{}/manifest.json", uuid(1, 0))));
		let actions = first["Controllers"][0]["Actions"].as_object().unwrap();
		assert_eq!(actions.len(), 1, "only this plugin's keys");
		assert_eq!(actions["0,1"]["UUID"], "jaipasdblazz.banana-deck.mode");
		assert_eq!(actions["0,1"]["Settings"]["mode"], "");
		assert_eq!(first["Name"], "Object");
		assert_eq!(profile["Name"], "Blender XL");
		let plus = build(&manifest, Layout::Plus, &pages);
		let first: Value = serde_json::from_str(&plus[3].1).unwrap();
		let actions = first["Controllers"][0]["Actions"].as_object().unwrap();
		assert_eq!(
			actions["0,0"]["UUID"], "jaipasdblazz.banana-deck.mode",
			"Toggle mode top left"
		);
		let dial: Value = serde_json::from_str(&plus[4].1).unwrap();
		assert_eq!(dial["Controllers"][0]["Type"], "Encoder");
		assert_eq!(dial["Controllers"][0]["Actions"]["0,0"]["Settings"]["control"], "size");
		let empty: Value = serde_json::from_str(&files[4].1).unwrap();
		assert_eq!(empty["Controllers"].as_array().unwrap().len(), 1, "no dial on the XL");
		assert_eq!(empty["Controllers"][0]["Actions"], Value::Null);
	}
}
