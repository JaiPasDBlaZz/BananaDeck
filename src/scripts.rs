//! Python script files of the Script action: list, read, create and save them from the
//! inspector, which cannot access the disk itself.
//!
//! Scripts can live anywhere. New ones go to the scripts folder, outside the plugin folder
//! (replaced on every update). Only absolute `.py` paths are read or written.

use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

/// Larger files are not shown in the inspector (they still run).
const MAX_SOURCE: u64 = 512 * 1024;

const TEMPLATE: &str = "import bpy

# This script runs in Blender when you press the key.
for obj in bpy.context.selected_objects:
    print(obj.name)
";

/// Start of the path of a script that comes with the plugin (`<plugin>/scripts`), as the
/// bundled pages name it: `bananadeck-bundled:<name>.py`. A full path would only be right on
/// one computer.
pub const BUNDLED_PREFIX: &str = "bananadeck-bundled:";

/// Copies the script that `path` names from `bundled` to `folder`, and returns its path
/// there. `None`: not such a path, or no such script. A file already there is kept: the
/// user may have edited it.
pub fn install_bundled(path: &str, bundled: &Path, folder: &Path) -> Option<PathBuf> {
	let name = path.trim().strip_prefix(BUNDLED_PREFIX)?;
	let plain = !name.starts_with('.') && !name.contains(['/', '\\', ':']) && name.ends_with(".py");
	let source = bundled.join(name);
	if !plain || !source.is_file() {
		return None;
	}
	let installed = folder.join(name);
	if !installed.exists() {
		std::fs::create_dir_all(folder).ok()?;
		std::fs::copy(&source, &installed).ok()?;
	}
	Some(installed)
}

/// Scripts folder: `%APPDATA%`, `~/Library/Application Support`, `$XDG_DATA_HOME` or
/// `~/.local/share`, then `banana-deck/scripts`. Scripts made before the plugin was renamed stay
/// in their folder: keys hold their full path.
pub fn folder() -> Option<PathBuf> {
	Some(folder_in(&data_base()?))
}

/// Where the user's files are kept, outside the plugin folder: `%APPDATA%`,
/// `~/Library/Application Support`, `$XDG_DATA_HOME` or `~/.local/share`.
pub fn data_base() -> Option<PathBuf> {
	let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
	if cfg!(windows) {
		env("APPDATA")
	} else if cfg!(target_os = "macos") {
		env("HOME").map(|h| h.join("Library/Application Support"))
	} else {
		env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))
	}
}

fn folder_in(base: &Path) -> PathBuf {
	let [new, old] = ["banana-deck", "blend-my-deck"].map(|name| base.join(name).join("scripts"));
	if !new.is_dir() && old.is_dir() { old } else { new }
}

/// File name without `.py`, as shown on the key. Splits on both separators: pure, the same
/// on every OS.
pub fn stem(path: &str) -> &str {
	let name = path.trim().rsplit(['/', '\\']).next().unwrap_or_default();
	match name.len().checked_sub(3) {
		Some(end) if end > 0 && name.is_char_boundary(end) && name[end..].eq_ignore_ascii_case(".py") => &name[..end],
		_ => name,
	}
}

fn checked(path: &str) -> Result<&Path> {
	let path = Path::new(path.trim());
	if !path.is_absolute() {
		bail!("enter the full path of the script");
	}
	if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("py")) {
		bail!("only Python files (.py) can be used");
	}
	Ok(path)
}

/// Scripts of the folder, sorted by name.
pub fn list(folder: &Path) -> Vec<PathBuf> {
	let mut scripts: Vec<PathBuf> = std::fs::read_dir(folder)
		.into_iter()
		.flatten()
		.filter_map(|entry| Some(entry.ok()?.path()))
		.filter(|path| path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("py")))
		.collect();
	scripts.sort_by_key(|path| path.to_string_lossy().to_lowercase());
	scripts
}

fn load(path: &Path) -> Result<String> {
	let size = std::fs::metadata(path)
		.map_err(|error| match error.kind() {
			ErrorKind::NotFound => anyhow::anyhow!("script not found: {}", path.display()),
			_ => error.into(),
		})?
		.len();
	if size > MAX_SOURCE {
		bail!("this script is too large to edit here");
	}
	String::from_utf8(std::fs::read(path)?).context("this script is not UTF-8 text")
}

/// Source of a script, with `\n` line endings (those of a text area).
pub fn read(path: &str) -> Result<String> {
	Ok(load(checked(path)?)?.replace("\r\n", "\n"))
}

/// Saves `source`, unless the file no longer holds `base` (the source the edit started
/// from): another editor changed it. Keeps Windows line endings.
pub fn save(path: &str, source: &str, base: &str) -> Result<()> {
	let path = checked(path)?;
	let current = load(path)?;
	if current.replace("\r\n", "\n") != base {
		bail!("the file was changed outside this panel");
	}
	let source = if current.contains("\r\n") {
		source.replace('\n', "\r\n")
	} else {
		source.to_owned()
	};
	std::fs::write(path, source).with_context(|| format!("cannot write {}", path.display()))
}

/// Creates `<folder>/<name>.py` from the template. Never overwrites.
pub fn create(folder: &Path, name: &str) -> Result<PathBuf> {
	let name = stem(name).trim();
	if name.is_empty() || name.starts_with('.') || name.contains(['<', '>', ':', '"', '|', '?', '*', '\0']) {
		bail!("choose another name");
	}
	std::fs::create_dir_all(folder).with_context(|| format!("cannot create {}", folder.display()))?;
	let path = folder.join(format!("{name}.py"));
	let mut file = std::fs::OpenOptions::new()
		.write(true)
		.create_new(true)
		.open(&path)
		.map_err(|error| match error.kind() {
			ErrorKind::AlreadyExists => anyhow::anyhow!("“{name}” already exists"),
			_ => error.into(),
		})?;
	file.write_all(TEMPLATE.as_bytes())?;
	Ok(path)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Empty folder of its own, removed at the end.
	struct Temp(PathBuf);

	impl Temp {
		fn new(name: &str) -> Self {
			let dir = std::env::temp_dir().join(format!("banana-deck-{}-{name}", std::process::id()));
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

	#[test]
	fn names() {
		assert_eq!(stem("/home/me/clean up.py"), "clean up");
		assert_eq!(stem(r"C:\scripts\Export.PY"), "Export");
		assert_eq!(stem("é"), "é");
		assert_eq!(stem(".py"), ".py");
		assert_eq!(stem(""), "");
	}

	#[test]
	fn folder_from_before_the_rename() {
		let dir = Temp::new("folder");
		let [new, old] = ["banana-deck/scripts", "blend-my-deck/scripts"].map(|p| dir.0.join(p));
		assert_eq!(folder_in(&dir.0), new);
		std::fs::create_dir_all(&old).unwrap();
		assert_eq!(folder_in(&dir.0), old);
		std::fs::create_dir_all(&new).unwrap();
		assert_eq!(folder_in(&dir.0), new);
	}

	#[test]
	fn create_list_read_save() {
		let dir = Temp::new("files");
		let path = create(&dir.0, "b").unwrap();
		create(&dir.0, "A.py").unwrap();
		std::fs::write(dir.0.join("notes.txt"), "").unwrap();
		assert_eq!(list(&dir.0), [dir.0.join("A.py"), path.clone()]);
		assert!(create(&dir.0, "b").is_err(), "never overwrites");

		let path = path.to_str().unwrap();
		save(path, "print(1)\n", TEMPLATE).unwrap();
		assert_eq!(read(path).unwrap(), "print(1)\n");
		assert!(
			save(path, "print(2)\n", TEMPLATE).is_err(),
			"changed since it was read: not overwritten"
		);
		assert_eq!(read(path).unwrap(), "print(1)\n");
	}

	#[test]
	fn bundled_script_is_installed_once() {
		let dir = Temp::new("bundled");
		let [bundled, folder] = ["plugin", "user"].map(|p| dir.0.join(p));
		std::fs::create_dir_all(&bundled).unwrap();
		std::fs::write(bundled.join("menu.py"), "print(1)\n").unwrap();
		let installed = install_bundled("bananadeck-bundled:menu.py", &bundled, &folder).unwrap();
		assert_eq!(installed, folder.join("menu.py"));
		std::fs::write(&installed, "print(2)\n").unwrap();
		assert_eq!(
			install_bundled("bananadeck-bundled:menu.py", &bundled, &folder),
			Some(installed.clone())
		);
		assert_eq!(std::fs::read_to_string(&installed).unwrap(), "print(2)\n", "edits kept");
		for path in [
			"/s/menu.py",
			"bananadeck-bundled:other.py",
			"bananadeck-bundled:../plugin/menu.py",
			"bananadeck-bundled:.py",
		] {
			assert_eq!(install_bundled(path, &bundled, &folder), None, "{path}");
		}
	}

	#[test]
	fn windows_line_endings_are_kept() {
		let dir = Temp::new("crlf");
		let path = dir.0.join("x.py");
		std::fs::write(&path, "a\r\nb\r\n").unwrap();
		let text = path.to_str().unwrap();
		assert_eq!(read(text).unwrap(), "a\nb\n");
		save(text, "a\nc\n", "a\nb\n").unwrap();
		assert_eq!(std::fs::read_to_string(&path).unwrap(), "a\r\nc\r\n");
	}

	#[test]
	fn only_absolute_python_files() {
		let dir = Temp::new("paths");
		let other = dir.0.join("notes.txt");
		std::fs::write(&other, "x").unwrap();
		assert!(read(other.to_str().unwrap()).is_err());
		assert!(read("x.py").is_err());
		for name in ["", " ", "..", ".hidden", "a:b"] {
			assert!(create(&dir.0, name).is_err(), "{name:?}");
		}
		// A path given as a name stays in the folder.
		assert_eq!(create(&dir.0, "../../up").unwrap(), dir.0.join("up.py"));
	}
}
