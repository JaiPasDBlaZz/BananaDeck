//! Logs to stderr (OpenDeck keeps them in its logs) and to `logs/banana-deck.log` in the
//! plugin folder (the Elgato app does not keep the output of native plugins).

use std::fs::File;
use std::path::PathBuf;

use simplelog::{CombinedLogger, ConfigBuilder, LevelFilter, SharedLogger, TermLogger, WriteLogger};

/// `.sdPlugin` folder of the binary, which lives in `<plugin>/bin/`.
fn plugin_dir() -> Option<PathBuf> {
	let exe = std::env::current_exe().ok()?;
	let bin = exe.parent()?;
	if bin.file_name()? != "bin" {
		return None;
	}
	bin.parent().map(PathBuf::from)
}

/// Plugin log file, if it exists.
pub fn path() -> Option<PathBuf> {
	plugin_dir()
		.map(|d| d.join("logs").join("banana-deck.log"))
		.filter(|p| p.exists())
}

pub fn init() {
	let config = ConfigBuilder::new().add_filter_ignore_str("tungstenite").build();
	let mut loggers: Vec<Box<dyn SharedLogger>> = vec![TermLogger::new(
		LevelFilter::Info,
		config.clone(),
		simplelog::TerminalMode::Stderr,
		simplelog::ColorChoice::Never,
	)];
	if let Some(dir) = plugin_dir().map(|d| d.join("logs"))
		&& std::fs::create_dir_all(&dir).is_ok()
		&& let Ok(file) = File::create(dir.join("banana-deck.log"))
	{
		loggers.push(WriteLogger::new(LevelFilter::Info, config, file));
	}
	let _ = CombinedLogger::init(loggers);
}
