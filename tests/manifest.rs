//! The manifest must stay consistent with the code and point to existing files.

use std::path::Path;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/plugin/jaipasdblazz.banana-deck.sdPlugin");

fn manifest() -> serde_json::Value {
	let text = std::fs::read_to_string(Path::new(DIR).join("manifest.json")).expect("manifest.json");
	serde_json::from_str(&text).expect("valid manifest.json")
}

#[test]
fn code_and_manifest_ids() {
	let ids = include_str!("../src/ids.rs");
	let m = manifest();
	let plugin = m["UUID"].as_str().unwrap();
	assert!(
		ids.contains(&format!("\"{plugin}\"")),
		"plugin UUID missing from src/ids.rs"
	);
	for action in m["Actions"].as_array().unwrap() {
		let uuid = action["UUID"].as_str().unwrap();
		assert!(
			uuid.starts_with(&format!("{plugin}.")),
			"{uuid} outside the plugin namespace"
		);
		assert!(ids.contains(&format!("\"{uuid}\"")), "{uuid} missing from src/ids.rs");
	}
}

#[test]
fn icons_present() {
	let m = manifest();
	let mut icons = vec![m["Icon"].as_str().unwrap(), m["CategoryIcon"].as_str().unwrap()];
	for action in m["Actions"].as_array().unwrap() {
		icons.push(action["Icon"].as_str().unwrap());
	}
	for icon in icons {
		for suffix in [".png", "@2x.png"] {
			let path = Path::new(DIR).join(format!("{icon}{suffix}"));
			assert!(path.exists(), "missing image: {}", path.display());
		}
	}
}

#[test]
fn one_binary_per_os() {
	let m = manifest();
	for key in ["CodePathWin", "CodePathMac", "CodePathLin"] {
		assert!(m[key].as_str().is_some_and(|p| p.starts_with("bin/")), "{key} missing");
	}
}

#[test]
fn inspectors_present() {
	let m = manifest();
	for action in m["Actions"].as_array().unwrap() {
		if let Some(pi) = action["PropertyInspectorPath"].as_str() {
			assert!(Path::new(DIR).join(pi).exists(), "missing inspector: {pi}");
		}
	}
}

#[test]
fn inspectors_on_the_shared_base() {
	for action in manifest()["Actions"].as_array().unwrap() {
		let Some(pi) = action["PropertyInspectorPath"].as_str() else {
			continue;
		};
		let html = std::fs::read_to_string(Path::new(DIR).join(pi)).unwrap();
		assert!(
			html.contains(r#"href="lib/pi.css""#) && html.contains(r#"src="lib/pi.js""#),
			"{pi}: shared base missing"
		);
		assert!(html.contains("PI.start("), "{pi}: PI.start missing");
	}
}

#[test]
fn requested_catalogs_known_to_the_plugin() {
	// Every `catalog('…')` / `load(…, '…'` of the inspectors (and of the shared
	// `lib/*-ui.js` inspector parts) must be relayed by the plugin.
	let pi = Path::new(DIR).join("pi");
	let files = std::fs::read_dir(&pi)
		.unwrap()
		.chain(std::fs::read_dir(pi.join("lib")).unwrap());
	for entry in files {
		let path = entry.unwrap().path();
		let name = path.file_name().unwrap().to_string_lossy().into_owned();
		if !(name.ends_with(".html") || name.ends_with("-ui.js")) {
			continue;
		}
		let html = std::fs::read_to_string(&path).unwrap();
		for part in html.split("pi.load(").skip(1).chain(html.split("pi.catalog(").skip(1)) {
			let name = part.split('\'').nth(1).unwrap_or_default();
			assert!(
				banana_deck::catalog::op_for(name).is_some(),
				"{}: unknown catalog “{name}”",
				path.display()
			);
		}
	}
}
