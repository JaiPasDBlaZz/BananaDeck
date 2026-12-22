//! Writes the banana icon pack that comes with the plugin, from the built-in icons:
//! `cargo run --example build_banana_pack`. Run it again after changing an icon.

fn main() {
	let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("plugin")
		.join(format!("{}.sdPlugin", banana_deck::ids::PLUGIN))
		.join("icon-packs/banana");
	let _ = std::fs::remove_dir_all(&folder);
	std::fs::create_dir_all(&folder).unwrap();
	let files = banana_deck::packs::banana_files();
	for (name, content) in &files {
		std::fs::write(folder.join(name), content).unwrap();
	}
	println!("{}: {} files", folder.display(), files.len());
}
