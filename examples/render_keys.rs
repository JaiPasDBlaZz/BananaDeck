//! Writes a few keys as SVG to look at them: `cargo run --example render_keys -- <folder>`.

use banana_deck::actions::brush::{self, BrushKey};
use banana_deck::actions::mode::{ModeKey, Settings};
use banana_deck::bridge::Values;
use banana_deck::store::{KeyLogic, View};
use base64::Engine;
use serde_json::Value;

fn main() {
	let dir = std::env::args().nth(1).unwrap_or_else(|| ".".into());
	let mut values = Values::new();
	values.insert("mode".into(), Value::from("SCULPT"));
	values.insert("active_object.type".into(), Value::from("MESH"));
	let cases = [
		("current", "", true),
		("sculpt", "SCULPT", true),
		("edit", "EDIT", true),
		("pose", "POSE", true),
		("offline", "SCULPT", false),
	];
	for (name, mode, online) in cases {
		let key = ModeKey::new(&Settings {
			mode: mode.into(),
			toggle: false,
		});
		let url = key
			.render(&View {
				values: &values,
				online,
			})
			.image
			.unwrap();
		let b64 = url.split_once(',').unwrap().1;
		let svg = base64::engine::general_purpose::STANDARD.decode(b64).unwrap();
		std::fs::write(format!("{dir}/{name}.svg"), svg).unwrap();
	}
	for (key, value) in [
		("tool_settings.sculpt.brush.name", Value::from("Clay Strips")),
		("tool_settings.sculpt.brush.size", Value::from(70)),
		("tool_settings.sculpt.brush.strength", Value::from(0.5)),
		(
			"tool_settings.sculpt.unified_paint_settings.use_unified_size",
			Value::from(false),
		),
		(
			"tool_settings.sculpt.unified_paint_settings.use_unified_strength",
			Value::from(false),
		),
	] {
		values.insert(key.into(), value);
	}
	for (name, brush, mode) in [
		("brush_active", "Clay Strips", "SCULPT"),
		("brush_draw", "Draw", "SCULPT"),
		("brush_gp", "Airbrush", "PAINT_GREASE_PENCIL"),
	] {
		let key = BrushKey::new(brush::Settings {
			name: brush.into(),
			mode: mode.into(),
			..Default::default()
		});
		let url = key
			.render(&View {
				values: &values,
				online: true,
			})
			.image
			.unwrap();
		let svg = base64::engine::general_purpose::STANDARD
			.decode(url.split_once(',').unwrap().1)
			.unwrap();
		std::fs::write(format!("{dir}/{name}.svg"), svg).unwrap();
	}
}
