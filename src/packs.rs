//! Icon packs: images that replace the icons of the keys.
//!
//! A pack is a folder, or a `.zip` of it:
//!
//! ```text
//! my-pack/
//!   pack.json        optional: {"name", "author", "license", "description"}
//!   bevel.svg        replaces the icon named `bevel` (names: `icons::PATHS`)
//!   save.png
//!   keys/undo.png    covers the whole key instead of its icon
//! ```
//!
//! An icon the pack does not have keeps the built-in drawing. An SVG is drawn inside the
//! key's own SVG, so `currentColor` takes the color of the key; only drawing elements are
//! kept (no script, no link to another file). Packs live outside the plugin folder, which is
//! replaced on every update; the ones that come with the plugin are in `<plugin>/icon-packs`.
//! The pack in use is a global setting (`Globals::icon_pack`), the same for every page.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::icons;

mod image;

pub use image::Image;
use image::{CURRENT, MAX_PNG, MAX_SVG, png, svg};

const MAX_FILES: usize = 2000;
/// Problems kept per pack, for the settings.
const MAX_PROBLEMS: usize = 20;
/// Folder of the images that cover the whole key.
const KEYS: &str = "keys";
const INFO: &str = "pack.json";

/// Files of a pack: path relative to its folder (`/` separators) and content.
pub type Files = Vec<(String, Vec<u8>)>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pack {
	/// Folder or file name, without `.zip`: the value of the setting. Empty: built-in icons.
	pub id: String,
	pub name: String,
	pub author: String,
	pub license: String,
	pub description: String,
	/// Comes with the plugin.
	pub bundled: bool,
	icons: BTreeMap<String, Image>,
	keys: BTreeMap<String, Image>,
	/// Files left out and why, for the pack's author.
	pub problems: Vec<String>,
}

impl Pack {
	/// Image that replaces the icon `name`.
	pub fn icon(&self, name: &str) -> Option<&Image> {
		self.icons.get(name)
	}

	/// Image that covers the whole key of the icon `name`.
	pub fn key(&self, name: &str) -> Option<&Image> {
		self.keys.get(name)
	}

	/// Icons changed, one way or the other.
	pub fn count(&self) -> usize {
		let mut names: Vec<&String> = self.icons.keys().chain(self.keys.keys()).collect();
		names.sort();
		names.dedup();
		names.len()
	}

	/// A pack from its files. Never fails: what cannot be used is listed in `problems`.
	pub fn from_files(id: &str, files: Files) -> Self {
		let mut pack = Self {
			id: id.to_owned(),
			name: id.to_owned(),
			..Default::default()
		};
		let mut files = strip_top_folder(files);
		// Sorted: `x.png` before `x.svg`, the SVG wins.
		files.sort_by(|a, b| a.0.cmp(&b.0));
		for (path, content) in files {
			if let Err(error) = pack.add(&path, &content)
				&& pack.problems.len() < MAX_PROBLEMS
			{
				pack.problems.push(format!("{path}: {error:#}"));
			}
		}
		pack
	}

	fn add(&mut self, path: &str, content: &[u8]) -> Result<()> {
		let parts: Vec<&str> = path.split('/').collect();
		let (whole_key, file) = match parts.as_slice() {
			[file] => (false, *file),
			[folder, file] if folder.eq_ignore_ascii_case(KEYS) => (true, *file),
			// Notes, sources of the drawings…: not ours to judge.
			_ => return Ok(()),
		};
		if file.eq_ignore_ascii_case(INFO) && !whole_key {
			return self.read_info(content);
		}
		let Some((stem, extension)) = file.rsplit_once('.') else {
			return Ok(());
		};
		let image = match extension.to_ascii_lowercase().as_str() {
			"svg" => Image::Svg(svg(content)?),
			"png" => Image::Png(png(content)?),
			"jpg" | "jpeg" | "webp" | "gif" | "bmp" => bail!("use an SVG or a PNG image"),
			_ => return Ok(()),
		};
		let name = stem.trim().to_lowercase();
		if icons::by_name(&name).is_none() {
			bail!("no icon is named “{name}”");
		}
		if whole_key {
			self.keys.insert(name, image);
		} else {
			self.icons.insert(name, image);
		}
		Ok(())
	}

	fn read_info(&mut self, content: &[u8]) -> Result<()> {
		let info: Value = serde_json::from_slice(content).context("not valid JSON")?;
		let text = |key: &str| {
			let value = info[key].as_str().unwrap_or_default().trim();
			value.chars().take(200).collect::<String>()
		};
		if !text("name").is_empty() {
			self.name = text("name");
		}
		self.author = text("author");
		self.license = text("license");
		self.description = text("description");
		Ok(())
	}

	/// For the settings: what the pack is, three of its icons, what is wrong with it.
	pub fn summary(&self) -> Value {
		const SAMPLES: [&str; 3] = ["cube", "save", "undo"];
		let samples: Vec<String> = SAMPLES.iter().map(|name| self.preview(name, icons::KEY)).collect();
		json!({
			"id": self.id,
			"name": if self.id.is_empty() { "Built-in" } else { self.name.as_str() },
			"author": self.author,
			"license": self.license,
			"description": self.description,
			"bundled": self.bundled,
			"count": self.count(),
			"samples": samples,
			"problems": self.problems,
		})
	}

	/// The icon `name` alone as a data URL: from the pack, otherwise the built-in drawing.
	pub fn preview(&self, name: &str, color: &str) -> String {
		match self.icon(name).or_else(|| self.key(name)) {
			Some(image) => image.preview(color),
			None => crate::render::data_url(&builtin_svg(icons::by_name(name).unwrap_or_default(), color)),
		}
	}
}

/// A built-in icon as a file of its own: what “Create my pack” writes.
fn builtin_svg(d: &str, color: &str) -> String {
	format!(
		r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{color}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"/></svg>"#
	)
}

/// An archive often holds the pack's folder instead of its files.
fn strip_top_folder(files: Files) -> Files {
	let visible =
		|path: &str| !path.starts_with("__MACOSX/") && !path.rsplit('/').next().unwrap_or_default().starts_with('.');
	let files: Files = files.into_iter().filter(|(path, _)| visible(path)).collect();
	let top = |path: &str| path.split_once('/').map(|(top, _)| top.to_owned());
	let Some(folder) = files.first().and_then(|(path, _)| top(path)) else {
		return files;
	};
	let shared = files.iter().all(|(path, _)| top(path).as_deref() == Some(&folder));
	if !shared || folder.eq_ignore_ascii_case(KEYS) {
		return files;
	}
	files
		.into_iter()
		.map(|(path, content)| (path[folder.len() + 1..].to_owned(), content))
		.collect()
}

// --- Files -----------------------------------------------------------------------------

/// A name usable as a folder and as the value of the setting.
pub fn valid_id(id: &str) -> bool {
	!id.is_empty()
		&& id.len() <= 64
		&& !id.starts_with('.')
		&& !id.contains(['/', '\\', '\0', ':', '*', '?', '"', '<', '>', '|'])
		&& id.trim() == id
}

/// Folder name from a pack or file name: lower case, `-` between words.
fn id_from(name: &str) -> String {
	let mut id = String::new();
	for c in name.trim().chars() {
		if c.is_alphanumeric() {
			id.extend(c.to_lowercase());
		} else if !id.ends_with('-') && !id.is_empty() {
			id.push('-');
		}
	}
	let id: String = id.trim_end_matches('-').chars().take(48).collect();
	if id.is_empty() { "pack".into() } else { id }
}

fn read_folder(folder: &Path) -> Files {
	let mut files = Files::new();
	let mut read = |dir: &Path, prefix: &str| {
		for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
			let path = entry.path();
			let name = entry.file_name().to_string_lossy().into_owned();
			if files.len() >= MAX_FILES || !path.is_file() {
				continue;
			}
			// Larger than any image we take: only its size matters.
			let too_large = path.metadata().is_ok_and(|m| m.len() > MAX_PNG as u64);
			let content = if too_large {
				vec![0; MAX_PNG + 1]
			} else {
				std::fs::read(&path).unwrap_or_default()
			};
			files.push((format!("{prefix}{name}"), content));
		}
	};
	read(folder, "");
	let keys = std::fs::read_dir(folder)
		.into_iter()
		.flatten()
		.flatten()
		.find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(KEYS) && e.path().is_dir());
	if let Some(keys) = keys {
		read(&keys.path(), &format!("{KEYS}/"));
	}
	files
}

fn read_zip(file: &Path) -> Result<Files> {
	let archive = std::fs::File::open(file).with_context(|| format!("cannot open {}", file.display()))?;
	let mut zip = zip::ZipArchive::new(archive).context("not a .zip file")?;
	let mut files = Files::new();
	for index in 0..zip.len().min(MAX_FILES) {
		let mut entry = zip.by_index(index)?;
		if entry.is_dir() {
			continue;
		}
		let name = entry.name()?.replace('\\', "/");
		let mut content = Vec::new();
		entry.by_ref().take(MAX_PNG as u64 + 1).read_to_end(&mut content)?;
		files.push((name, content));
	}
	Ok(files)
}

/// The pack in `path`: a folder, or a `.zip` file.
pub fn load(path: &Path) -> Result<Pack> {
	let name = path.file_name().unwrap_or_default().to_string_lossy();
	if path.is_dir() {
		return Ok(Pack::from_files(&name, read_folder(path)));
	}
	let id = name.strip_suffix(".zip").or_else(|| name.strip_suffix(".ZIP"));
	let id = id.context("a pack is a folder or a .zip file")?;
	Ok(Pack::from_files(id, read_zip(path)?))
}

/// Packs of a folder, by name. A folder wins over the archive of the same name.
fn packs_in(folder: &Path, bundled: bool) -> Vec<Pack> {
	let mut paths: Vec<PathBuf> = std::fs::read_dir(folder)
		.into_iter()
		.flatten()
		.flatten()
		.map(|e| e.path())
		.collect();
	paths.sort_by_key(|p| (p.is_file(), p.to_string_lossy().to_lowercase()));
	let mut packs: Vec<Pack> = Vec::new();
	for path in paths {
		let hidden = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
		let Some(mut pack) = load(&path).ok().filter(|_| !hidden) else {
			continue;
		};
		if !valid_id(&pack.id) || packs.iter().any(|p| p.id == pack.id) {
			continue;
		}
		pack.bundled = bundled;
		packs.push(pack);
	}
	packs.sort_by_key(|p| p.name.to_lowercase());
	packs
}

/// Where the user's packs are: `BANANA_DECK_PACKS` (development), otherwise
/// `banana-deck/icon-packs` in the folder of the user's data (see `scripts::data_base`).
pub fn user_folder() -> Option<PathBuf> {
	let forced = std::env::var_os("BANANA_DECK_PACKS").filter(|v| !v.is_empty());
	forced
		.map(PathBuf::from)
		.or_else(|| Some(crate::scripts::data_base()?.join("banana-deck").join("icon-packs")))
}

fn bundled_folder() -> Option<PathBuf> {
	Some(crate::host::plugin_folder().ok()?.join("icon-packs"))
}

/// Every pack that can be chosen: the user's, then the ones that come with the plugin. A
/// pack of the user hides a bundled one of the same name.
pub fn list() -> Vec<Pack> {
	let mut packs = user_folder().map(|f| packs_in(&f, false)).unwrap_or_default();
	for pack in bundled_folder().map(|f| packs_in(&f, true)).unwrap_or_default() {
		if !packs.iter().any(|p| p.id == pack.id) {
			packs.push(pack);
		}
	}
	packs.sort_by_key(|p| (!p.bundled, p.name.to_lowercase()));
	packs
}

// --- Pack in use -----------------------------------------------------------------------

static ACTIVE: RwLock<Option<Arc<Pack>>> = RwLock::new(None);

/// The pack in use; an empty one for the built-in icons.
pub fn active() -> Arc<Pack> {
	ACTIVE.read().unwrap().clone().unwrap_or_default()
}

/// Reads the pack `id` again and uses it. Returns whether the keys must be drawn again.
pub fn activate(id: &str) -> bool {
	let pack = if id.is_empty() {
		Pack::default()
	} else {
		list().into_iter().find(|p| p.id == id).unwrap_or_else(|| {
			log::warn!("icon pack “{id}” not found: built-in icons");
			Pack::default()
		})
	};
	let mut active = ACTIVE.write().unwrap();
	if active.as_deref().unwrap_or(&Pack::default()) == &pack {
		return false;
	}
	log::info!(
		"icon pack: {} ({} icons)",
		if pack.id.is_empty() { "built-in" } else { &pack.id },
		pack.count()
	);
	*active = Some(Arc::new(pack));
	true
}

/// Uses `pack` as it is (examples and tools).
pub fn set_active(pack: Pack) {
	*ACTIVE.write().unwrap() = Some(Arc::new(pack));
}

// --- Adding and creating ---------------------------------------------------------------

/// First free folder for `id` in `folder`: `id`, `id-2`…
fn free_folder(folder: &Path, id: &str) -> PathBuf {
	(1..)
		.map(|n| if n == 1 { id.to_owned() } else { format!("{id}-{n}") })
		.map(|name| folder.join(name))
		.find(|path| !path.exists() && !path.with_extension("zip").exists())
		.expect("a free name")
}

/// Unpacks the archive `file` into the user's packs. Only the files of a pack are written,
/// under their own names: nothing leaves the new folder. Returns the id of the pack.
pub fn add(file: &Path, folder: &Path) -> Result<String> {
	let files = strip_top_folder(read_zip(file)?);
	let stem = file.file_stem().unwrap_or_default().to_string_lossy();
	let pack = Pack::from_files(&stem, files.clone());
	if pack.count() == 0 {
		match pack.problems.first() {
			Some(problem) => bail!("no usable image in this pack ({problem})"),
			None => bail!("no image in this file: a pack holds SVG or PNG images named like the icons"),
		}
	}
	let target = free_folder(folder, &id_from(&stem));
	std::fs::create_dir_all(target.join(KEYS)).with_context(|| format!("cannot create {}", target.display()))?;
	let mut whole_keys = false;
	for (path, content) in &files {
		let parts: Vec<&str> = path.split('/').collect();
		let (sub, name) = match parts.as_slice() {
			[name] => ("", *name),
			[sub, name] if sub.eq_ignore_ascii_case(KEYS) => (KEYS, *name),
			_ => continue,
		};
		let lower = name.to_ascii_lowercase();
		let ours = [".svg", ".png", ".json", ".txt", ".md"]
			.iter()
			.any(|e| lower.ends_with(e));
		if !ours || !valid_id(name) || content.len() > MAX_PNG {
			continue;
		}
		whole_keys |= !sub.is_empty();
		std::fs::write(target.join(sub).join(name), content)?;
	}
	if !whole_keys {
		let _ = std::fs::remove_dir(target.join(KEYS));
	}
	Ok(target.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

const README: &str = "This folder is a BananaDeck icon pack.

- Each image has the name of the icon it replaces: bevel.svg, save.png...
- Change the images you want and delete the others: a missing icon keeps the built-in one.
- SVG or PNG. In an SVG, the color \"currentColor\" takes the color of the key.
- An image placed in a \"keys\" folder covers the whole key instead of its icon.
- pack.json holds the name, the author and the license of the pack.

To see your changes: Plugin settings > Icon pack > Refresh.
To share the pack: make a .zip of this folder.
Full guide: https://github.com/JaiPasDBlaZz/BananaDeck/blob/main/ICON_PACKS.md
";

/// Creates a pack with every built-in icon as an SVG file, ready to change. Returns its
/// folder.
pub fn create(folder: &Path, name: &str) -> Result<PathBuf> {
	let name = if name.trim().is_empty() { "My pack" } else { name.trim() };
	let target = free_folder(folder, &id_from(name));
	std::fs::create_dir_all(&target).with_context(|| format!("cannot create {}", target.display()))?;
	let info = json!({"name": name, "author": "", "license": "CC BY 4.0", "description": ""});
	std::fs::write(target.join(INFO), serde_json::to_string_pretty(&info)? + "\n")?;
	std::fs::write(target.join("README.txt"), README)?;
	for (icon, d) in icons::PATHS {
		std::fs::write(target.join(format!("{icon}.svg")), builtin_svg(d, CURRENT) + "\n")?;
	}
	Ok(target)
}

// --- Sharing ---------------------------------------------------------------------------

/// A pack ready to send.
#[derive(Debug)]
pub struct Shared {
	pub file: PathBuf,
	/// Icons in the archive.
	pub count: usize,
	/// What the author should know before sending it.
	pub notes: Vec<String>,
}

/// Path of the user's pack `id`: its folder, otherwise its archive.
pub fn find(folder: &Path, id: &str) -> Option<PathBuf> {
	if !valid_id(id) {
		return None;
	}
	[folder.join(id), folder.join(format!("{id}.zip"))]
		.into_iter()
		.find(|path| path.exists())
}

/// Writes `<out>/<id>.zip` from the pack in `source`: its images that can be used, its
/// `pack.json` and its notes. An icon left as “Create my pack” wrote it is not a change: it
/// stays out, so the built-in drawing can still improve for those who use the pack.
pub fn share(source: &Path, out: &Path) -> Result<Shared> {
	let pack = load(source)?;
	let files = if source.is_dir() {
		read_folder(source)
	} else {
		read_zip(source)?
	};
	let mut kept: Vec<(String, Vec<u8>)> = Vec::new();
	let mut unchanged = 0;
	for (path, content) in strip_top_folder(files) {
		let parts: Vec<&str> = path.split('/').collect();
		let (whole_key, file) = match parts.as_slice() {
			[file] => (false, *file),
			[folder, file] if folder.eq_ignore_ascii_case(KEYS) => (true, *file),
			_ => continue,
		};
		let lower = file.to_ascii_lowercase();
		let (stem, extension) = lower.rsplit_once('.').unwrap_or((&lower, ""));
		let image = match extension {
			"svg" => svg(&content).is_ok(),
			"png" => png(&content).is_ok(),
			"json" if lower == INFO && !whole_key => {
				kept.push((INFO.to_owned(), content));
				continue;
			}
			"txt" | "md" if !whole_key && content.len() <= MAX_SVG => {
				kept.push((file.to_owned(), content));
				continue;
			}
			_ => continue,
		};
		let Some(d) = icons::by_name(stem).filter(|_| image) else {
			continue;
		};
		let as_created = builtin_svg(d, CURRENT);
		if !whole_key && std::str::from_utf8(&content).is_ok_and(|text| text.trim() == as_created) {
			unchanged += 1;
			continue;
		}
		let folder = if whole_key { format!("{KEYS}/") } else { String::new() };
		kept.push((format!("{folder}{stem}.{extension}"), content));
	}
	let count = kept
		.iter()
		.filter(|(name, _)| name.ends_with(".svg") || name.ends_with(".png"))
		.count();
	if count == 0 {
		bail!("this pack has no image of its own yet: change an icon first");
	}
	let mut notes = Vec::new();
	if pack.author.is_empty() {
		notes.push("No author: add your name in pack.json.".to_owned());
	}
	if pack.license.is_empty() {
		notes.push("No license: add one in pack.json, such as CC BY 4.0.".to_owned());
	}
	if unchanged > 0 {
		notes.push(format!(
			"{unchanged} icons you did not change were left out: they keep the built-in drawing."
		));
	}
	if !pack.problems.is_empty() {
		notes.push(format!(
			"{} files that cannot be used were left out.",
			pack.problems.len()
		));
	}
	kept.sort_by(|a, b| a.0.cmp(&b.0));
	let id = id_from(&pack.id);
	let named: Vec<(String, Vec<u8>)> = kept
		.into_iter()
		.map(|(name, content)| (format!("{id}/{name}"), content))
		.collect();
	std::fs::create_dir_all(out).with_context(|| format!("cannot create {}", out.display()))?;
	let file = out.join(format!("{id}.zip"));
	crate::imports::write(&file, &named)?;
	Ok(Shared { file, count, notes })
}

// --- The pack that comes with the plugin -----------------------------------------------

/// Yellows of the logo.
pub(crate) const BANANA: &str = "#FFC145";
pub(crate) const BANANA_SHADE: &str = "#E59A1C";

/// Files of the banana pack (`examples/build_banana_pack.rs` writes them in the plugin):
/// the built-in drawings in the two yellows of the logo, closed shapes filled. The Mode
/// icons keep the color of their key for the line.
pub fn banana_files() -> Vec<(String, String)> {
	let info = json!({
		"name": "Banana",
		"author": "JaiPasDBlaZz",
		"license": "CC BY 4.0",
		"description": "The built-in icons in the two yellows of the logo.",
	});
	let mut files = vec![(INFO.to_owned(), serde_json::to_string_pretty(&info).unwrap() + "\n")];
	for (name, d) in icons::PATHS {
		let closed: String = d
			.split('M')
			.filter(|part| part.trim_end().ends_with(['z', 'Z']))
			.map(|part| format!("M{part}"))
			.collect();
		let (line, fill) = if name.starts_with("mode-") {
			(CURRENT, BANANA)
		} else {
			(BANANA, BANANA_SHADE)
		};
		let filled = if closed.is_empty() {
			String::new()
		} else {
			format!(r#"<path d="{closed}" fill="{fill}" stroke="none"/>"#)
		};
		let svg = format!(
			r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{line}" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round">{filled}<path d="{d}"/></svg>"#
		);
		files.push((format!("{name}.svg"), svg + "\n"));
	}
	files
}

#[cfg(test)]
mod tests {
	use std::io::Write;

	use super::*;

	/// Empty folder of its own, removed at the end.
	struct Temp(PathBuf);

	impl Temp {
		fn new(name: &str) -> Self {
			let dir = std::env::temp_dir().join(format!("banana-deck-packs-{}-{name}", std::process::id()));
			let _ = std::fs::remove_dir_all(&dir);
			std::fs::create_dir_all(&dir).unwrap();
			Self(dir)
		}
	}

	impl Drop for Temp {
		fn drop(&mut self) {
			let _ = std::fs::remove_dir_all(&self.0);
		}
	}

	const PNG: &[u8] = b"\x89PNG\r\n\x1a\n....";
	const LINE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" fill="none" stroke="currentcolor" stroke-width="4"><path d="M4 4h40"/></svg>"#;

	fn files(list: &[(&str, &[u8])]) -> Files {
		list.iter()
			.map(|(path, content)| (path.to_string(), content.to_vec()))
			.collect()
	}

	fn zip_of(path: &Path, list: &[(&str, &[u8])]) {
		let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
		for (name, content) in list {
			zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
			zip.write_all(content).unwrap();
		}
		zip.finish().unwrap();
	}

	#[test]
	fn icons_whole_keys_and_what_is_left_out() {
		let pack = Pack::from_files(
			"mine",
			files(&[
				("bevel.svg", LINE),
				("Save.PNG", PNG),
				("keys/undo.png", PNG),
				("zorglub.svg", LINE),
				("knife.jpg", b"x"),
				("cube.png", b"not a png"),
				("notes/idea.svg", LINE),
				("README.txt", b"hello"),
				(
					"pack.json",
					br#"{"name": " Neon ", "author": "Ada", "license": "CC BY 4.0"}"#,
				),
			]),
		);
		assert!(matches!(pack.icon("bevel"), Some(Image::Svg(_))));
		assert!(matches!(pack.icon("save"), Some(Image::Png(_))), "names in any case");
		assert!(pack.icon("undo").is_none() && pack.key("undo").is_some());
		assert!(pack.icon("knife").is_none() && pack.icon("cube").is_none());
		assert_eq!(pack.count(), 3);
		assert_eq!((pack.name.as_str(), pack.author.as_str()), ("Neon", "Ada"));
		let problems = pack.problems.join("\n");
		assert_eq!(pack.problems.len(), 3, "{problems}");
		assert!(problems.contains("no icon is named “zorglub”"));
		assert!(problems.contains("knife.jpg: use an SVG or a PNG image"));
		assert!(problems.contains("cube.png: not a PNG image"));
	}

	#[test]
	fn every_built_in_name_can_be_replaced() {
		let list: Vec<(String, Vec<u8>)> = icons::PATHS
			.iter()
			.map(|(name, _)| (format!("{name}.svg"), LINE.to_vec()))
			.collect();
		let pack = Pack::from_files("all", list);
		assert_eq!(pack.count(), icons::PATHS.len());
		assert!(pack.problems.is_empty());
	}

	#[test]
	fn folder_and_archive_give_the_same_pack() {
		let dir = Temp::new("same");
		let folder = dir.0.join("Neon");
		std::fs::create_dir_all(folder.join("keys")).unwrap();
		let list: [(&str, &[u8]); 4] = [
			("bevel.svg", LINE),
			("save.png", PNG),
			("keys/undo.png", PNG),
			("pack.json", br#"{"name": "Neon lights"}"#),
		];
		for (name, content) in list {
			std::fs::write(folder.join(name), content).unwrap();
		}
		// Zipped with its folder, as a file manager does, and with the files alone.
		let nested = list.map(|(name, content)| (format!("Neon/{name}"), content));
		let nested: Vec<(&str, &[u8])> = nested.iter().map(|(n, c)| (n.as_str(), *c)).collect();
		std::fs::create_dir_all(dir.0.join("a")).unwrap();
		std::fs::create_dir_all(dir.0.join("b")).unwrap();
		zip_of(&dir.0.join("a/Neon.zip"), &nested);
		zip_of(&dir.0.join("b/Neon.zip"), &list);
		let from_folder = load(&folder).unwrap();
		assert_eq!(from_folder.count(), 3);
		assert_eq!(from_folder.name, "Neon lights");
		assert_eq!(load(&dir.0.join("a/Neon.zip")).unwrap(), from_folder);
		assert_eq!(load(&dir.0.join("b/Neon.zip")).unwrap(), from_folder);
		assert!(load(&folder.join("bevel.svg")).is_err());
	}

	#[test]
	fn packs_of_a_folder() {
		let dir = Temp::new("list");
		std::fs::create_dir_all(dir.0.join("b-pack")).unwrap();
		std::fs::write(dir.0.join("b-pack/bevel.svg"), LINE).unwrap();
		zip_of(&dir.0.join("a-pack.zip"), &[("save.png", PNG)]);
		zip_of(&dir.0.join("b-pack.zip"), &[("save.png", PNG)]);
		std::fs::write(dir.0.join("notes.txt"), "x").unwrap();
		std::fs::create_dir_all(dir.0.join(".hidden")).unwrap();
		let packs = packs_in(&dir.0, true);
		let ids: Vec<&str> = packs.iter().map(|p| p.id.as_str()).collect();
		assert_eq!(ids, ["a-pack", "b-pack"]);
		assert!(packs[1].icon("bevel").is_some(), "the folder wins over its archive");
		assert!(packs.iter().all(|p| p.bundled));
		assert!(packs_in(&dir.0.join("missing"), false).is_empty());
	}

	#[test]
	fn adding_an_archive_never_writes_outside_its_folder() {
		let dir = Temp::new("add");
		let (packs, archive) = (dir.0.join("packs"), dir.0.join("Neon Lights.zip"));
		zip_of(
			&archive,
			&[
				("Neon/bevel.svg", LINE),
				("Neon/keys/undo.png", PNG),
				("Neon/pack.json", b"{}"),
				("Neon/../../escaped.svg", LINE),
				("Neon/run.sh", b"#!/bin/sh"),
				("Neon/deep/er/save.svg", LINE),
			],
		);
		let id = add(&archive, &packs).unwrap();
		assert_eq!(id, "neon-lights");
		let mut written: Vec<String> = Vec::new();
		for entry in std::fs::read_dir(packs.join(&id)).unwrap().flatten() {
			written.push(entry.file_name().to_string_lossy().into_owned());
		}
		written.sort();
		assert_eq!(written, ["bevel.svg", "keys", "pack.json"]);
		assert!(packs.join(&id).join("keys/undo.png").exists());
		assert!(!dir.0.join("escaped.svg").exists() && !packs.join("escaped.svg").exists());
		assert_eq!(add(&archive, &packs).unwrap(), "neon-lights-2", "never over a pack");
		assert_eq!(load(&packs.join(&id)).unwrap().count(), 2);

		let empty = dir.0.join("empty.zip");
		zip_of(&empty, &[("readme.txt", b"x")]);
		assert!(add(&empty, &packs).is_err());
		std::fs::write(dir.0.join("fake.zip"), "x").unwrap();
		assert!(add(&dir.0.join("fake.zip"), &packs).is_err());
	}

	#[test]
	fn a_created_pack_holds_every_icon() {
		let dir = Temp::new("create");
		let folder = create(&dir.0, "").unwrap();
		assert_eq!(folder, dir.0.join("my-pack"));
		let pack = load(&folder).unwrap();
		assert_eq!(pack.count(), icons::PATHS.len());
		assert_eq!((pack.name.as_str(), pack.problems.len()), ("My pack", 0));
		// Same drawing as the built-in icon, in the color of the key.
		let Some(Image::Svg(bevel)) = pack.icon("bevel") else {
			panic!("bevel")
		};
		assert!(bevel.attrs.contains(r#"stroke="currentColor""#) && bevel.attrs.contains(r#"stroke-width="1.9""#));
		assert!(bevel.body.contains(icons::by_name("bevel").unwrap()));
		assert_eq!(create(&dir.0, "My pack").unwrap(), dir.0.join("my-pack-2"));
		assert_eq!(id_from(" Néon & Co! "), "néon-co");
		assert_eq!(id_from("../.."), "pack");
	}

	#[test]
	fn a_shared_pack_holds_only_what_changed() {
		let dir = Temp::new("share");
		let folder = create(&dir.0.join("packs"), "Neon Lights").unwrap();
		assert!(share(&folder, &dir.0.join("out")).is_err(), "nothing changed yet");
		std::fs::write(folder.join("save.svg"), LINE).unwrap();
		std::fs::create_dir_all(folder.join("keys")).unwrap();
		std::fs::write(folder.join("keys/Undo.PNG"), PNG).unwrap();
		std::fs::write(folder.join("broken.svg"), "<svg").unwrap();
		std::fs::write(folder.join("draft.psd"), "x").unwrap();
		let shared = share(&folder, &dir.0.join("out")).unwrap();
		assert_eq!(shared.file, dir.0.join("out/neon-lights.zip"));
		assert_eq!(shared.count, 2);
		let notes = shared.notes.join("\n");
		assert!(notes.contains("No author") && !notes.contains("No license"), "{notes}");
		assert!(notes.contains(&format!("{} icons you did not change", icons::PATHS.len() - 1)));
		assert!(notes.contains("1 files that cannot be used"));
		let mut names: Vec<String> = read_zip(&shared.file).unwrap().into_iter().map(|(n, _)| n).collect();
		names.sort();
		assert_eq!(
			names,
			[
				"neon-lights/README.txt",
				"neon-lights/keys/undo.png",
				"neon-lights/pack.json",
				"neon-lights/save.svg"
			]
		);
		// What was sent installs as the same pack.
		let again = load(&shared.file).unwrap();
		assert_eq!((again.count(), again.name.as_str()), (2, "Neon Lights"));
		assert!(again.problems.is_empty());
		assert_eq!(find(&dir.0.join("packs"), "neon-lights"), Some(folder));
		assert_eq!(find(&dir.0.join("packs"), "../x"), None);
	}

	#[test]
	fn bundled_banana_pack_is_up_to_date() {
		let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("plugin")
			.join(format!("{}.sdPlugin", crate::ids::PLUGIN))
			.join("icon-packs/banana");
		let files = banana_files();
		for (name, content) in &files {
			let written = std::fs::read_to_string(folder.join(name)).unwrap_or_default();
			assert_eq!(&written, content, "{name}: run `cargo run --example build_banana_pack`");
		}
		assert_eq!(
			std::fs::read_dir(&folder).unwrap().count(),
			files.len(),
			"a file too many"
		);
		let pack = load(&folder).unwrap();
		assert_eq!((pack.name.as_str(), pack.count()), ("Banana", icons::PATHS.len()));
		assert!(pack.problems.is_empty(), "{:?}", pack.problems);
		// Closed shapes are filled; a Mode icon keeps the color of its key for the line.
		let cube = pack
			.icon("cube")
			.unwrap()
			.fragment(0.0, 0.0, 24.0, 24.0, "#123456", false);
		assert!(cube.contains(r##"fill="#E59A1C""##) && cube.contains(r##"stroke="#FFC145""##));
		assert!(!cube.contains("#123456"));
		let mode = pack
			.icon("mode-object")
			.unwrap()
			.fragment(0.0, 0.0, 24.0, 24.0, "#123456", false);
		assert!(mode.contains(r##"stroke="#123456""##) && mode.contains(r##"fill="#FFC145""##));
		let line = pack.icon("esc").unwrap().fragment(0.0, 0.0, 24.0, 24.0, "", false);
		assert!(!line.contains("#E59A1C"), "nothing closed, nothing filled");
	}

	#[test]
	fn the_guide_lists_every_icon_name() {
		let guide = include_str!("../ICON_PACKS.md");
		for (name, _) in icons::PATHS {
			assert!(
				guide.contains(&format!("| `{name}` {} |", icons::label(name))),
				"{name} missing from ICON_PACKS.md"
			);
		}
		let listed = guide
			.lines()
			.filter(|l| l.starts_with("| `"))
			.flat_map(|l| l.split(" | "))
			.filter(|c| c.contains('`'))
			.count();
		assert_eq!(listed, icons::PATHS.len(), "a name too many in ICON_PACKS.md");
	}

	#[test]
	fn ids_usable_as_folders() {
		for id in ["banana", "My pack", "néon-2"] {
			assert!(valid_id(id), "{id}");
		}
		for id in ["", "..", ".hidden", "a/b", r"a\b", " a", "a:b"] {
			assert!(!valid_id(id), "{id:?}");
		}
	}

	#[test]
	fn summary_for_the_settings() {
		let pack = Pack::from_files("mine", files(&[("save.png", PNG), ("zorglub.svg", LINE)]));
		let summary = pack.summary();
		assert_eq!(summary["count"], 1);
		assert_eq!(summary["samples"].as_array().unwrap().len(), 3);
		assert!(
			summary["samples"][0]
				.as_str()
				.unwrap()
				.starts_with("data:image/svg+xml;base64,")
		);
		assert!(
			summary["samples"][1]
				.as_str()
				.unwrap()
				.starts_with("data:image/png;base64,")
		);
		assert_eq!(summary["problems"].as_array().unwrap().len(), 1);
		assert_eq!(Pack::default().summary()["name"], "Built-in");
	}
}
