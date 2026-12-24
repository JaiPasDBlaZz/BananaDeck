//! The bundled Elgato profiles are up to date with the OpenDeck pages: rebuild them with
//! `cargo run --example build_elgato_profiles` after changing a page.

use std::io::Read;
use std::path::Path;

use banana_deck::elgato_profile;
use banana_deck::layouts::{EDITOR, Layout, ON_EVERY_PAGE};
use banana_deck::scripts::BUNDLED_PREFIX;
use serde_json::Value;

const PLUGIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/plugin/jaipasdblazz.banana-deck.sdPlugin");

fn pages() -> Vec<(u32, String, Value)> {
	let mut pages: Vec<(u32, String, Value)> = std::fs::read_dir(Path::new(PLUGIN).join("profiles/opendeck/Blender"))
		.unwrap()
		.map(|e| {
			let path = e.unwrap().path();
			let stem = path.file_stem().unwrap().to_string_lossy().to_string();
			let (number, name) = stem.split_once(' ').unwrap_or((&stem, ""));
			let page = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
			(number.parse().unwrap(), name.to_owned(), page)
		})
		.collect();
	pages.sort_by_key(|(n, _, _)| *n);
	pages
}

/// A key of another plugin would be dropped from the Elgato profiles, and by OpenDeck
/// where that plugin is not installed.
#[test]
fn pages_only_use_this_plugin() {
	let plugin = format!("{}.sdPlugin", banana_deck::ids::PLUGIN);
	for (number, name, page) in pages() {
		for key in page["keys"].as_array().unwrap().iter().filter(|k| !k.is_null()) {
			assert_eq!(key["action"]["plugin"], plugin.as_str(), "page {number} {name}");
		}
	}
}

/// Toggle mode, Shift, Ctrl, Alt, Save, Undo and Redo never move from one page to another,
/// on any model. The Elgato profiles are built from the same pages (test below).
#[test]
fn shared_keys_at_the_same_place_on_every_page() {
	let pages = pages();
	let reference = &pages[0].2["keys"];
	let shortcut = |slot: usize| {
		let s = &reference[slot]["settings"];
		(s["key"].as_str().unwrap_or(""), s["ctrl"] == true, s["shift"] == true)
	};
	assert_eq!(reference[ON_EVERY_PAGE[0]]["settings"]["mode"], "", "Toggle mode");
	let expected = [
		("LEFT_SHIFT", false, false),
		("LEFT_CTRL", false, false),
		("LEFT_ALT", false, false),
		("S", true, false),
		("Z", true, false),
		("Z", true, true),
	];
	assert_eq!(
		ON_EVERY_PAGE[1..].iter().map(|s| shortcut(*s)).collect::<Vec<_>>(),
		expected
	);
	for layout in Layout::ALL {
		let adapt = |page: &Value| layout.adapt(page["keys"].as_array().unwrap());
		let first = adapt(&pages[0].2);
		for (number, name, page) in &pages {
			let keys = adapt(page);
			for shared in ON_EVERY_PAGE.map(|slot| &reference[slot]["settings"]) {
				let place = |keys: &[Value]| keys.iter().position(|k| &k["settings"] == shared);
				assert_eq!(
					place(&keys),
					place(&first),
					"{layout:?}, page {number} {name}: {shared}"
				);
			}
		}
	}
}

/// The Editor key is the first key of every XL page, and a script key of the pages runs a
/// script that comes with the plugin.
#[test]
fn editor_key_first_and_bundled_scripts() {
	for (number, name, page) in pages() {
		let keys = page["keys"].as_array().unwrap();
		assert_eq!(
			keys[EDITOR]["action"]["uuid"],
			banana_deck::ids::ACTION_EDITOR,
			"page {number} {name}"
		);
		for key in keys
			.iter()
			.filter(|k| k["action"]["uuid"] == banana_deck::ids::ACTION_SCRIPT)
		{
			let path = key["settings"]["path"].as_str().unwrap();
			let file = path
				.strip_prefix(BUNDLED_PREFIX)
				.unwrap_or_else(|| panic!("page {number} {name}: {path} is a path of one computer"));
			assert!(Path::new(PLUGIN).join("scripts").join(file).is_file(), "{file}");
		}
	}
}

/// The pages that come with the plugin are the empty template: besides the Editor key and
/// the shared keys, every key is a free Slot. Sculpt Mask keeps its Back key, the only way
/// out of that page without leaving Sculpt Mode.
#[test]
fn other_keys_are_free_slots() {
	const SCULPT_MASK: u32 = 40;
	const BACK: usize = 1;
	for (number, name, page) in pages() {
		for (slot, key) in page["keys"].as_array().unwrap().iter().enumerate() {
			if slot == EDITOR || ON_EVERY_PAGE.contains(&slot) {
				continue;
			}
			if number == SCULPT_MASK && slot == BACK {
				assert_eq!(key["settings"]["idname"], "builtin.brush", "Back key");
				continue;
			}
			assert_eq!(
				key["action"]["uuid"],
				banana_deck::ids::ACTION_SLOT,
				"page {number} {name}, key {slot}"
			);
			assert_eq!(
				key["settings"],
				serde_json::json!({}),
				"page {number} {name}, key {slot}"
			);
		}
		assert_eq!(page["sliders"], serde_json::json!([]), "page {number} {name}");
	}
}

#[test]
fn bundled_profiles_match_the_pages() {
	let manifest: Value =
		serde_json::from_str(&std::fs::read_to_string(Path::new(PLUGIN).join("manifest.json")).unwrap()).unwrap();
	let declared: Vec<&str> = manifest["Profiles"]
		.as_array()
		.unwrap()
		.iter()
		.map(|p| p["Name"].as_str().unwrap())
		.collect();
	let pages = pages();
	for layout in Layout::ALL {
		let name = elgato_profile::name("Blender", layout);
		assert!(declared.contains(&name.as_str()), "{name} declared in the manifest");
		let file = std::fs::File::open(Path::new(PLUGIN).join(format!("{name}.streamDeckProfile"))).unwrap();
		let mut zip = zip::ZipArchive::new(file).unwrap();
		for (path, expected) in elgato_profile::build(&manifest, layout, &pages) {
			let mut content = String::new();
			zip.by_name(&path)
				.unwrap_or_else(|_| panic!("{name}: {path} missing, rebuild the profiles"))
				.read_to_string(&mut content)
				.unwrap();
			assert_eq!(content, expected, "{name}: {path} out of date, rebuild the profiles");
		}
	}
}
