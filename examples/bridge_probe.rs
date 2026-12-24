//! Tries the bridge client against a real bridge: watches a few paths, switches mode,
//! changes the brush size, and prints what arrives.
//!
//!   cargo run --example bridge_probe -- ws://127.0.0.1:17190
//!
//! Headless bridge: `blender -b --factory-startup --python tools/serve_blender.py`
//! (BlueBerry repository, port 17190).

use std::time::{Duration, Instant};

use banana_deck::bridge::{Bridge, Event, Options};
use serde_json::json;

#[tokio::main]
async fn main() {
	let url = std::env::args().nth(1).unwrap_or_else(|| "ws://127.0.0.1:17190".into());
	let bridge = Bridge::spawn(Options::new(url));
	let mut events = bridge.subscribe();
	bridge.watch([
		"mode",
		"active_object.name",
		"workspace.tools.from_space_view3d_mode(mode).idname",
		"tool_settings.sculpt.brush.name",
		"tool_settings.sculpt.unified_paint_settings.size",
	]);

	let show = |label: &str, event: &Event| println!("{label:>10} {event:?}");
	loop {
		let event = tokio::time::timeout(Duration::from_secs(5), events.recv())
			.await
			.expect("silent bridge")
			.unwrap();
		show("event", &event);
		if matches!(event, Event::State(_)) {
			break;
		}
	}

	for (op, params) in [
		("mode.set", json!({"mode": "SCULPT"})),
		(
			"property.set",
			json!({"path": "tool_settings.sculpt.unified_paint_settings.size", "value": 64}),
		),
		("mode.set", json!({"mode": "OBJECT"})),
	] {
		let started = Instant::now();
		let reply = bridge.command(op, params).await;
		println!(
			"{op:>14} → ok={} code={} in {:?} {:?}",
			reply.ok,
			reply.code,
			started.elapsed(),
			reply.error
		);
		while let Ok(Ok(event)) = tokio::time::timeout(Duration::from_millis(300), events.recv()).await {
			show("event", &event);
		}
	}
}
