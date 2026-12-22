//! System dialogs and folders, opened for the inspectors (they cannot do it themselves).

use std::io::ErrorKind;
use std::path::Path;

use anyhow::{Context, Result, bail};

/// File asked for in a dialog.
pub struct Wanted {
	pub title: &'static str,
	/// Kind of file, then its extension.
	pub label: &'static str,
	pub extension: &'static str,
	/// The same for macOS (uniform type identifier).
	#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
	pub uti: &'static str,
}

/// Opens `folder` in the file manager.
pub fn open_folder(folder: &Path) -> Result<()> {
	let program = if cfg!(windows) {
		"explorer"
	} else if cfg!(target_os = "macos") {
		"open"
	} else {
		"xdg-open"
	};
	let mut child = tokio::process::Command::new(program)
		.arg(folder)
		.spawn()
		.with_context(|| format!("cannot open {}", folder.display()))?;
	tokio::spawn(async move { child.wait().await });
	Ok(())
}

/// File dialog of the system, opened in `folder`; `None`: cancelled. The inspector has no
/// way to get a real path: its own file field hides it in OpenDeck.
pub async fn browse(folder: &Path, wanted: &Wanted) -> Result<Option<String>> {
	for mut command in dialogs(folder, wanted) {
		command.kill_on_drop(true);
		match command.output().await {
			Ok(output) => {
				let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
				return Ok((output.status.success() && !path.is_empty()).then_some(path));
			}
			Err(error) if error.kind() == ErrorKind::NotFound => {}
			Err(error) => return Err(error.into()),
		}
	}
	bail!("no file dialog available on this system")
}

/// Commands that open the dialog, the first one installed is used.
#[cfg(windows)]
fn dialogs(folder: &Path, wanted: &Wanted) -> Vec<tokio::process::Command> {
	const CREATE_NO_WINDOW: u32 = 0x0800_0000;
	// The hidden topmost form keeps the dialog in front of the Stream Deck app.
	const SCRIPT: &str = "[Console]::OutputEncoding = [Text.Encoding]::UTF8; \
		Add-Type -AssemblyName System.Windows.Forms; \
		$d = New-Object System.Windows.Forms.OpenFileDialog; \
		$d.Title = $env:BMD_TITLE; $d.InitialDirectory = $env:BMD_FOLDER; \
		$d.Filter = $env:BMD_FILTER; \
		$f = New-Object System.Windows.Forms.Form; $f.TopMost = $true; \
		if ($d.ShowDialog($f) -eq 'OK') { [Console]::Write($d.FileName) }";
	let mut command = tokio::process::Command::new("powershell");
	command
		.args(["-NoProfile", "-STA", "-Command", SCRIPT])
		.env("BMD_TITLE", wanted.title)
		.env(
			"BMD_FILTER",
			format!("{0} (*.{1})|*.{1}", wanted.label, wanted.extension),
		)
		.env("BMD_FOLDER", folder)
		.creation_flags(CREATE_NO_WINDOW);
	vec![command]
}

#[cfg(target_os = "macos")]
fn dialogs(folder: &Path, wanted: &Wanted) -> Vec<tokio::process::Command> {
	// Values go through `argv`: nothing to escape.
	const SCRIPT: &str = "on run argv
		return POSIX path of (choose file with prompt (item 1 of argv) of type {item 3 of argv, item 4 of argv} default location (POSIX file (item 2 of argv)))
	end run";
	let mut command = tokio::process::Command::new("osascript");
	command
		.args(["-e", SCRIPT, wanted.title])
		.arg(folder)
		.args([wanted.extension, wanted.uti]);
	vec![command]
}

#[cfg(not(any(windows, target_os = "macos")))]
fn dialogs(folder: &Path, wanted: &Wanted) -> Vec<tokio::process::Command> {
	let mut kdialog = tokio::process::Command::new("kdialog");
	kdialog
		.args(["--title", wanted.title, "--getopenfilename"])
		.arg(folder)
		.arg(format!("{} (*.{})", wanted.label, wanted.extension));
	let mut zenity = tokio::process::Command::new("zenity");
	// A trailing slash: open the folder instead of selecting it.
	zenity
		.args(["--file-selection", "--title", wanted.title, "--file-filter"])
		.arg(format!("{} | *.{}", wanted.label, wanted.extension))
		.arg(format!("--filename={}/", folder.display()));
	let kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_uppercase().contains("KDE"));
	if kde {
		vec![kdialog, zenity]
	} else {
		vec![zenity, kdialog]
	}
}
