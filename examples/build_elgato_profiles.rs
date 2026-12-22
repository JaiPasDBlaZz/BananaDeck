//! Builds the bundled Elgato profiles from the OpenDeck pages (#27).
//!
//! `cargo run --example build_elgato_profiles` reads
//! `plugin/…sdPlugin/profiles/opendeck/Blender/<N> <name>.json` (XL pages) and writes one
//! `plugin/…sdPlugin/Blender <model>.streamDeckProfile` per Stream Deck model
//! (`layouts::Layout`), declared in the manifest under `Profiles`. Page N of a profile
//! is OpenDeck page N, so `switchToProfile` uses the same page numbers on Windows and
//! macOS.

use std::io::Write;
use std::path::Path;

use banana_deck::layouts::Layout;
use banana_deck::{elgato_profile, imports};
use serde_json::Value;

fn main() {
	let root = Path::new(env!("CARGO_MANIFEST_DIR"));
	let plugin = root.join("plugin/jaipasdblazz.banana-deck.sdPlugin");
	let manifest: Value =
		serde_json::from_str(&std::fs::read_to_string(plugin.join("manifest.json")).unwrap()).unwrap();
	let mut pages: Vec<(u32, String, Value)> = std::fs::read_dir(plugin.join("profiles/opendeck/Blender"))
		.unwrap()
		.filter_map(|e| {
			let path = e.ok()?.path();
			let stem = path.file_stem()?.to_string_lossy().to_string();
			let (number, name) = stem.split_once(' ').unwrap_or((&stem, ""));
			let page: Value = serde_json::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
			Some((number.parse().ok()?, name.to_owned(), page))
		})
		.collect();
	pages.sort_by_key(|(n, _, _)| *n);
	for (expected, (n, name, _)) in pages.iter().enumerate() {
		assert_eq!(*n as usize, expected, "missing page before “{n} {name}”");
	}
	for layout in Layout::ALL {
		let files = elgato_profile::build(&manifest, layout, &pages);
		let name = elgato_profile::name("Blender", layout);
		let out = plugin.join(format!("{name}.streamDeckProfile"));
		let mut zip = zip::ZipWriter::new(std::fs::File::create(&out).unwrap());
		let options = zip::write::SimpleFileOptions::default()
			.compression_method(zip::CompressionMethod::Deflated)
			.last_modified_time(zip::DateTime::default());
		for (path, content) in files {
			zip.start_file(path, options).unwrap();
			zip.write_all(content.as_bytes()).unwrap();
		}
		zip.finish().unwrap();
		println!("{name}: {} pages", pages.len());
		// Places for the profiles installed from Blender.
		for number in 1..=imports::PLACES {
			let name = elgato_profile::name(&imports::place(number), layout);
			let out = plugin.join(format!("{name}.{}", imports::EXTENSION));
			imports::write(&out, &imports::empty(layout, number)).unwrap();
		}
	}
}
