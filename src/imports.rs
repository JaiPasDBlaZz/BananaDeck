//! A profile installed from Blender, shown by the plugin in the Elgato app.
//!
//! The Elgato app only lets a plugin switch pages in a profile declared in its manifest. The
//! manifest therefore declares a few empty places, “My Blender 1 XL”… (`AutoInstall: false`:
//! the app installs a profile the first time the plugin switches to it). `install` writes the
//! pages received in the next place, with the plugin's own page for every number that was not
//! chosen: page N belongs to the same mode in every profile.
//!
//! A place is used once: the app does not read the file again once the profile is installed.

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::elgato_profile::{self, uuid};
use crate::layouts::Layout;

/// Places per Stream Deck model, declared in the manifest.
pub const PLACES: u32 = 5;
pub const EXTENSION: &str = "streamDeckProfile";

/// One file of an archive, unpacked, at most.
const MAX_FILE: u64 = 32 * 1024 * 1024;
const MAX_PAGES: usize = 500;

/// Profile name of a place, without the model (`elgato_profile::name` adds it).
pub fn place(number: u32) -> String {
	format!("My Blender {number}")
}

/// Place after `last`; the first one again after the last.
pub fn next_place(last: Option<u32>) -> u32 {
	last.map_or(1, |n| n % PLACES + 1)
}

/// Files of an archive: path → content.
pub type Files = Vec<(String, Vec<u8>)>;

#[derive(Debug, PartialEq, Eq)]
pub struct Installed {
	pub layout: Layout,
	pub place: u32,
	/// Pages taken from the file.
	pub pages: usize,
}

/// A page: its `manifest.json` and the files of its `Images/`.
struct Page {
	manifest: Value,
	files: Files,
}

struct Profile {
	model: String,
	pages: Vec<Page>,
}

impl Page {
	fn is_blank(&self) -> bool {
		let actions = |c: &Value| c["Actions"].as_object().is_some_and(|a| !a.is_empty());
		!self.manifest["Controllers"]
			.as_array()
			.is_some_and(|c| c.iter().any(actions))
	}

	fn plugins(&self) -> impl Iterator<Item = &str> {
		self.manifest["Controllers"]
			.as_array()
			.into_iter()
			.flatten()
			.filter_map(|c| c["Actions"].as_object())
			.flat_map(|actions| actions.values())
			.filter_map(|a| a["Plugin"]["UUID"].as_str())
	}
}

fn read(path: &Path) -> Result<Profile> {
	let file = std::fs::File::open(path).with_context(|| format!("cannot open {}", path.display()))?;
	let mut zip = zip::ZipArchive::new(file).context("not a Stream Deck profile")?;
	// Lower case → content: the app writes page ids in one case and folders in the other.
	let mut files = BTreeMap::new();
	for index in 0..zip.len() {
		let mut entry = zip.by_index(index)?;
		if entry.is_dir() {
			continue;
		}
		let name = entry.name()?.replace('\\', "/");
		let mut content = Vec::new();
		entry.by_ref().take(MAX_FILE + 1).read_to_end(&mut content)?;
		if content.len() as u64 > MAX_FILE {
			bail!("file too large in the profile: {name}");
		}
		files.insert(name.to_lowercase(), (name, content));
	}
	let manifest_path = files
		.keys()
		.filter(|n| n.ends_with(".sdprofile/manifest.json"))
		.min_by_key(|n| n.matches('/').count())
		.context("not a Stream Deck profile")?
		.clone();
	let root = manifest_path.trim_end_matches("manifest.json").to_owned();
	let manifest: Value = serde_json::from_slice(&files[&manifest_path].1).context("unreadable profile")?;
	let ids = manifest["Pages"]["Pages"].as_array().context("profile without pages")?;
	let mut pages = Vec::new();
	for id in ids.iter().take(MAX_PAGES) {
		let id = id.as_str().context("unreadable page list")?.to_lowercase();
		let folder = format!("{root}profiles/{id}/");
		let content = files
			.get(&format!("{folder}manifest.json"))
			.with_context(|| format!("page {id} missing: export the profile again with Stream Deck 7"))?;
		let images = format!("{folder}images/");
		pages.push(Page {
			manifest: serde_json::from_slice(&content.1).with_context(|| format!("page {id} unreadable"))?,
			files: files
				.range(images.clone()..)
				.take_while(|(name, _)| name.starts_with(&images))
				.filter(|(name, _)| !name[images.len()..].contains('/'))
				.map(|(_, (name, content))| (name[folder.len()..].to_owned(), content.clone()))
				.collect(),
		});
	}
	Ok(Profile {
		model: manifest["Device"]["Model"].as_str().unwrap_or_default().to_owned(),
		pages,
	})
}

/// Writes the archive next to `path` first: the app never reads half a file.
pub fn write(path: &Path, files: &Files) -> Result<()> {
	let staging = path.with_extension("new");
	let result = (|| {
		let mut zip = zip::ZipWriter::new(std::fs::File::create(&staging)?);
		let options = zip::write::SimpleFileOptions::default()
			.compression_method(zip::CompressionMethod::Deflated)
			.last_modified_time(zip::DateTime::default());
		for (name, content) in files {
			zip.start_file(name.as_str(), options)?;
			zip.write_all(content)?;
		}
		zip.finish()?;
		std::fs::rename(&staging, path)?;
		anyhow::Ok(())
	})();
	if result.is_err() {
		let _ = std::fs::remove_file(&staging);
	}
	result.with_context(|| format!("cannot write {}", path.display()))
}

/// Files of the profile of a place. Without pages: the empty one shipped with the plugin.
fn build(layout: Layout, number: u32, pages: &[&Page]) -> Files {
	// Ids of their own: the app may hold several places at once.
	let kind = 0x100 * number as u16 + u16::from(layout.device_type());
	let (profile, default) = (uuid(kind, u32::MAX), uuid(kind, u32::MAX - 1));
	let root = format!("Profiles/{profile}.sdProfile");
	let blank = json!({"Controllers": [{"Actions": null, "Type": "Keypad"}], "Icon": "", "Name": ""});
	let blank = Page {
		manifest: blank,
		files: Vec::new(),
	};
	let pages = if pages.is_empty() { vec![&blank] } else { pages.to_vec() };
	let ids: Vec<String> = (0..pages.len()).map(|n| uuid(kind, n as u32)).collect();
	let mut plugins: BTreeSet<&str> = pages.iter().flat_map(|p| p.plugins()).collect();
	plugins.insert(crate::ids::PLUGIN);
	let text = |value: Value| value.to_string().into_bytes();
	let mut files = vec![
		(
			"package.json".to_owned(),
			text(json!({
				"AppVersion": "6.6.0", "DeviceModel": layout.model(), "DeviceSettings": null,
				"FormatVersion": 1, "OSType": "Windows", "OSVersion": "10.0",
				"RequiredPlugins": plugins,
			})),
		),
		(
			format!("{root}/manifest.json"),
			text(json!({
				"Device": {"Model": layout.model()},
				"Name": elgato_profile::name(&place(number), layout),
				"Pages": {
					"Current": "00000000-0000-0000-0000-000000000000",
					"Default": default.to_lowercase(),
					"Pages": ids.iter().map(|i| i.to_lowercase()).collect::<Vec<_>>(),
				},
				"Version": "3.0",
			})),
		),
		(
			format!("{root}/Profiles/{default}/manifest.json"),
			text(blank.manifest.clone()),
		),
	];
	for (id, page) in ids.iter().zip(pages) {
		let folder = format!("{root}/Profiles/{id}");
		files.push((format!("{folder}/manifest.json"), text(page.manifest.clone())));
		files.extend(page.files.iter().map(|(n, c)| (format!("{folder}/{n}"), c.clone())));
	}
	files
}

/// Empty profile of a place, shipped with the plugin: the app expects the declared files.
pub fn empty(layout: Layout, number: u32) -> Files {
	build(layout, number, &[])
}

/// Writes the pages `chosen` of `file` in the next place of its Stream Deck model. `last`:
/// place used last for a model. `plugin`: folder of the plugin.
pub fn install(plugin: &Path, file: &Path, chosen: &[u32], last: impl Fn(Layout) -> Option<u32>) -> Result<Installed> {
	let profile = read(file)?;
	let layout = Layout::of_model(&profile.model)
		.with_context(|| format!("no Blender pages for this Stream Deck model ({})", profile.model))?;
	let own_name = format!("{}.{EXTENSION}", elgato_profile::name("Blender", layout));
	let own = read(&plugin.join(own_name)).context("pages of the plugin")?;
	let taken = |n: usize| {
		profile
			.pages
			.get(n)
			.filter(|page| chosen.contains(&(n as u32)) && !page.is_blank())
	};
	let count = (0..profile.pages.len()).filter(|n| taken(*n).is_some()).count();
	if count == 0 {
		bail!("no page to install");
	}
	let end = (0..profile.pages.len())
		.rfind(|n| taken(*n).is_some())
		.map_or(0, |n| n + 1);
	let blank = Page {
		manifest: json!({"Controllers": [{"Actions": null, "Type": "Keypad"}], "Icon": "", "Name": ""}),
		files: Vec::new(),
	};
	let pages: Vec<&Page> = (0..own.pages.len().max(end))
		.map(|n| taken(n).or(own.pages.get(n)).unwrap_or(&blank))
		.collect();
	let place_number = next_place(last(layout));
	let name = elgato_profile::name(&place(place_number), layout);
	write(
		&plugin.join(format!("{name}.{EXTENSION}")),
		&build(layout, place_number, &pages),
	)?;
	Ok(Installed {
		layout,
		place: place_number,
		pages: count,
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	const PLUGIN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/plugin/jaipasdblazz.banana-deck.sdPlugin");

	fn temporary(name: &str) -> std::path::PathBuf {
		let folder = std::env::temp_dir().join(format!("bmd-imports-{name}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&folder);
		std::fs::create_dir_all(&folder).unwrap();
		folder
	}

	fn page(label: &str) -> Page {
		let key = json!({"UUID": "com.other.key", "Plugin": {"UUID": "com.other"}, "Settings": {"label": label},
			"States": [{"Image": "Images/A.png"}]});
		Page {
			manifest: json!({"Controllers": [{"Type": "Keypad", "Actions": {"0,0": key}}], "Name": label}),
			files: vec![("Images/A.png".into(), label.as_bytes().to_vec())],
		}
	}

	#[test]
	fn places_follow_each_other() {
		assert_eq!(next_place(None), 1);
		assert_eq!(next_place(Some(1)), 2);
		assert_eq!(next_place(Some(PLACES)), 1);
	}

	#[test]
	fn chosen_pages_replace_the_plugin_s_own() {
		let folder = temporary("chosen");
		let own_file = format!("Blender Plus.{EXTENSION}");
		std::fs::copy(Path::new(PLUGIN).join(&own_file), folder.join(&own_file)).unwrap();
		let own = read(&folder.join(&own_file)).unwrap();

		let mut pages: Vec<Page> = (0..43).map(|n| page(&format!("mine {n}"))).collect();
		pages[3].manifest = json!({"Controllers": [{"Type": "Keypad", "Actions": null}]});
		let file = folder.join("mine.zip");
		write(&file, &build(Layout::Plus, 9, &pages.iter().collect::<Vec<_>>())).unwrap();

		let done = install(&folder, &file, &[2, 3, 42], |_| Some(1)).unwrap();
		assert_eq!(
			done,
			Installed {
				layout: Layout::Plus,
				place: 2,
				pages: 2
			},
			"page 3 is empty"
		);
		let written = read(&folder.join(format!("My Blender 2 Plus.{EXTENSION}"))).unwrap();
		assert_eq!(written.pages.len(), 43);
		let name = |n: usize| written.pages[n].manifest["Name"].as_str().unwrap().to_owned();
		assert_eq!((name(2), name(42)), ("mine 2".into(), "mine 42".into()));
		assert_eq!(
			written.pages[2].files,
			[("Images/A.png".to_owned(), b"mine 2".to_vec())]
		);
		for n in [0, 1, 3, 40] {
			assert_eq!(
				written.pages[n].manifest, own.pages[n].manifest,
				"page {n} of the plugin"
			);
		}
		assert!(written.pages[41].is_blank());
		assert!(install(&folder, &file, &[3], |_| None).is_err(), "nothing to install");
		assert!(install(&folder, &folder.join("absent"), &[0], |_| None).is_err());
		std::fs::remove_dir_all(&folder).unwrap();
	}

	#[test]
	fn places_are_declared_and_shipped_empty() {
		let manifest = std::fs::read_to_string(Path::new(PLUGIN).join("manifest.json")).unwrap();
		let manifest: Value = serde_json::from_str(&manifest).unwrap();
		let declared = manifest["Profiles"].as_array().unwrap();
		for layout in Layout::ALL {
			for number in 1..=PLACES {
				let name = elgato_profile::name(&place(number), layout);
				let entry = declared.iter().find(|p| p["Name"] == name.as_str()).expect(&name);
				assert_eq!(entry["DeviceType"], layout.device_type());
				assert_eq!(entry["AutoInstall"], false, "{name}: only once it has pages");
				let shipped = read(&Path::new(PLUGIN).join(format!("{name}.{EXTENSION}"))).unwrap();
				assert!(shipped.pages.iter().all(Page::is_blank));
				assert_eq!(shipped.model, layout.model());
			}
		}
		assert_eq!(declared.len(), Layout::ALL.len() * (1 + PLACES as usize));
	}
}
