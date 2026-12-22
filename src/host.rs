//! What the plugin asks the host outside of keys: switching pages.
//!
//! - Elgato app (Windows, macOS): `switchToProfile` with the bundled profile and its page.
//! - OpenDeck (Linux): no pages and no `switchToProfile` (OpenDeck rejects it).
//!   Page N is the OpenDeck profile `<profile>/N…`; `switchProfile` is sent through its
//!   `--process-message` command line, forwarded over D-Bus to its single instance.
//!   Never relaunch the `opendeck` binary: that restarts the application.
//!   A missing profile is never requested (OpenDeck would create it empty): a missing
//!   page is first written from the bundled XL page, adapted to the device's model
//!   (`layouts`), never over an existing file.
//! - Elgato: one bundled profile per model, “<profile> <model>” (“Blender Plus”…).

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::elgato_profile;
use crate::layouts::Layout;
use crate::pages::opendeck_profile;

pub const IS_OPENDECK: bool = cfg!(target_os = "linux");

const DBUS_DEST: &str = "me.amankhanna.opendeck.SingleInstance";
const DBUS_PATH: &str = "/me/amankhanna/opendeck/SingleInstance";
const DBUS_IFACE: &str = "org.SingleInstance.DBus";

/// Plugin UUID given by the host at launch (`-pluginUUID`): context of
/// `switchToProfile` on the Elgato side.
pub fn plugin_uuid() -> Option<String> {
	let args: Vec<String> = std::env::args().collect();
	args.iter()
		.position(|a| a.eq_ignore_ascii_case("-pluginUUID"))
		.and_then(|i| args.get(i + 1).cloned())
}

/// Shows page `page` of profile `profile` on device `device`.
/// Returns the requested profile name (OpenDeck) or `None` if the page does not exist.
/// `layout`: model of the device (`None`: unknown, pages used as they are).
pub async fn switch_page(device: &str, layout: Option<Layout>, profile: &str, page: u32) -> Result<Option<String>> {
	if IS_OPENDECK {
		switch_opendeck(device, layout, profile, page).await
	} else {
		let profile = layout.map_or_else(|| profile.to_owned(), |l| elgato_profile::name(profile, l));
		let context = plugin_uuid().context("unknown plugin UUID")?;
		openaction::send_arbitrary_json(json!({
			"event": "switchToProfile",
			"context": context,
			"device": device,
			"payload": { "profile": profile, "page": page },
		}))
		.await?;
		Ok(Some(format!("{profile} page {page}")))
	}
}

/// OpenDeck config folder: `<config>/plugins/<uuid>.sdPlugin/bin/<exe>`.
/// Also works for the Flatpak.
fn opendeck_config() -> Result<PathBuf> {
	let exe = std::env::current_exe()?;
	exe.ancestors()
		.nth(4)
		.map(PathBuf::from)
		.context("OpenDeck folder not found")
}

/// Folder of the plugin: `<uuid>.sdPlugin/bin/<exe>`.
pub fn plugin_folder() -> Result<PathBuf> {
	let exe = std::env::current_exe()?;
	exe.ancestors()
		.nth(2)
		.map(PathBuf::from)
		.context("plugin folder not found")
}

/// Stream Decks left alone as saved by OpenDeck: the add-on's installer may have changed
/// the list since the plugin read its settings. `None`: nothing saved (or Elgato app).
pub fn saved_decks_off() -> Option<Vec<String>> {
	if !IS_OPENDECK {
		return None;
	}
	let file = opendeck_config()
		.ok()?
		.join(format!("settings/{}.sdPlugin.json", crate::ids::PLUGIN));
	let settings: Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
	serde_json::from_value(settings.get("decks_off")?.clone()).ok()
}

/// Pages left out per Stream Deck as saved by OpenDeck, for the same reason. `None`: nothing
/// saved (or Elgato app).
pub fn saved_pages_off() -> Option<std::collections::BTreeMap<String, Vec<u32>>> {
	if !IS_OPENDECK {
		return None;
	}
	let file = opendeck_config()
		.ok()?
		.join(format!("settings/{}.sdPlugin.json", crate::ids::PLUGIN));
	let settings: Value = serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()?;
	settings.get("pages_off")?;
	Some(crate::globals::pages_off(&settings))
}

/// A path segment without parent traversal or separator (names come from the settings).
fn safe(segment: &str) -> bool {
	!segment.is_empty() && segment != "." && segment != ".." && !segment.contains(['/', '\\', '\0'])
}

/// Bundled XL page `page` (file name without extension, page), from
/// `<plugin>/profiles/opendeck/Blender/`.
fn bundled_page(page: u32) -> Option<(String, Value)> {
	let dir = std::env::current_exe()
		.ok()?
		.parent()?
		.parent()?
		.join("profiles/opendeck/Blender");
	let names: Vec<String> = std::fs::read_dir(&dir)
		.ok()?
		.filter_map(|e| {
			e.ok()?
				.file_name()
				.into_string()
				.ok()?
				.strip_suffix(".json")
				.map(String::from)
		})
		.collect();
	let found = opendeck_profile("Blender", page, &names)?;
	let name = found.strip_prefix("Blender/")?.to_owned();
	let text = std::fs::read_to_string(dir.join(format!("{name}.json"))).ok()?;
	Some((name, serde_json::from_str(&text).ok()?))
}

/// Writes the missing page `page` into `dir` from the bundled one. Never overwrites.
fn create_page(dir: &std::path::Path, layout: Layout, page: u32) -> Option<String> {
	let (name, xl) = bundled_page(page)?;
	let path = dir.join(format!("{name}.json"));
	if path.exists() {
		return None;
	}
	std::fs::create_dir_all(dir).ok()?;
	let text = serde_json::to_string_pretty(&layout.adapt_opendeck_page(&xl)).ok()?;
	let mut file = std::fs::OpenOptions::new()
		.write(true)
		.create_new(true)
		.open(&path)
		.ok()?;
	std::io::Write::write_all(&mut file, text.as_bytes()).ok()?;
	log::info!("page: created {} ({} layout)", path.display(), layout.suffix());
	Some(name)
}

async fn switch_opendeck(device: &str, layout: Option<Layout>, profile: &str, page: u32) -> Result<Option<String>> {
	if !safe(device) || !profile.split('/').all(safe) {
		bail!("invalid device or profile name");
	}
	let dir = opendeck_config()?.join("profiles").join(device).join(profile);
	let mut names: Vec<String> = match std::fs::read_dir(&dir) {
		Ok(entries) => entries
			.filter_map(|e| {
				e.ok()?
					.file_name()
					.into_string()
					.ok()?
					.strip_suffix(".json")
					.map(String::from)
			})
			.collect(),
		Err(_) => Vec::new(),
	};
	if opendeck_profile(profile, page, &names).is_none()
		&& let Some(created) = layout.and_then(|l| create_page(&dir, l, page))
	{
		names.push(created);
	}
	let Some(name) = opendeck_profile(profile, page, &names) else {
		return Ok(None);
	};
	let message = json!({ "event": "switchProfile", "device": device, "profile": name }).to_string();
	let argv = ["opendeck", "--process-message", &message];
	let mut busctl = tokio::process::Command::new("busctl");
	busctl.args([
		"--user",
		"--",
		"call",
		DBUS_DEST,
		DBUS_PATH,
		DBUS_IFACE,
		"ExecuteCallback",
		"ass",
		"3",
	]);
	busctl.args(argv).arg("/");
	if run(busctl).await.is_ok() {
		return Ok(Some(name));
	}
	let quoted: Vec<String> = argv.iter().map(|a| gvariant_string(a)).collect();
	let mut gdbus = tokio::process::Command::new("gdbus");
	gdbus.args([
		"call",
		"--session",
		"--dest",
		DBUS_DEST,
		"--object-path",
		DBUS_PATH,
		"--method",
	]);
	gdbus
		.arg(format!("{DBUS_IFACE}.ExecuteCallback"))
		.arg(format!("[{}]", quoted.join(", ")))
		.arg("'/'");
	run(gdbus).await.context("OpenDeck switch failed (busctl and gdbus)")?;
	Ok(Some(name))
}

async fn run(mut command: tokio::process::Command) -> Result<()> {
	command.kill_on_drop(true).stdout(std::process::Stdio::null());
	let output = tokio::time::timeout(Duration::from_secs(3), command.output()).await??;
	if !output.status.success() {
		bail!("{}", String::from_utf8_lossy(&output.stderr).trim());
	}
	Ok(())
}

/// GVariant string between single quotes (`gdbus call` syntax).
fn gvariant_string(value: &str) -> String {
	format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn safe_segments() {
		assert!(safe("sd-XXXXXXXXXXXX"));
		assert!(safe("2 Sculpt"));
		assert!(!safe(".."));
		assert!(!safe("a/b"));
	}

	#[test]
	fn gvariant() {
		assert_eq!(gvariant_string(r#"{"a":"it's"}"#), r#"'{"a":"it\'s"}'"#);
	}
}
