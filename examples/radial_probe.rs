//! Tries the Radial action against a real bridge: bridge blocks, value shown and
//! command sent, in Sculpt and in GP Draw.
//!
//!   cargo run --example radial_probe -- ws://127.0.0.1:17190
//!
//! Headless, wm.radial_control (modal, mouse-driven) cannot open: we check that the
//! bridge accepts the command and that the key shows the right value.

use std::sync::Arc;
use std::time::Duration;

use banana_deck::actions::radial::{RadialKey, Settings};
use banana_deck::bridge::{Bridge, Event, Options};
use banana_deck::store::{KeyLogic, View};
use serde_json::json;

#[tokio::main]
async fn main() {
	let url = std::env::args().nth(1).unwrap_or_else(|| "ws://127.0.0.1:17190".into());
	let bridge = Bridge::spawn(Options::new(url));
	let mut events = bridge.subscribe();
	bridge.watch(["mode"]);
	while !matches!(events.recv().await, Ok(Event::State(_))) {}

	for (mode, control) in [
		("SCULPT", "size"),
		("SCULPT", "strength"),
		("PAINT_GREASE_PENCIL", "size"),
	] {
		if mode == "PAINT_GREASE_PENCIL" {
			bridge.command("mode.set", json!({"mode": "OBJECT"})).await;
			bridge
				.command(
					"operator.run",
					json!({"idname": "object.grease_pencil_add", "args": {"type": "STROKE"}, "execute": true}),
				)
				.await;
		}
		bridge.command("mode.set", json!({"mode": mode})).await;
		let reply = bridge.command("query.radial_controls", json!({"mode": mode})).await;
		let block = reply
			.result
			.and_then(|r| r[mode][control].as_object().cloned())
			.map(|b| Arc::new(serde_json::Value::Object(b)));
		let key = RadialKey::new(
			Settings {
				mode: mode.into(),
				control: control.into(),
			},
			block,
		);
		bridge.watch(key.paths());
		tokio::time::sleep(Duration::from_millis(300)).await;
		let values = bridge.values();
		let view = View {
			values: &values,
			online: true,
		};
		let value = key.value(&view);
		let primary = key.paths().get(1).and_then(|p| values.get(p)).cloned();
		let command = key.press(&view).unwrap();
		let reply = bridge.command(&command.op, command.params).await;
		println!(
			"{mode:>20} {control:<9} key value={value:?} (brush {primary:?}) → operator.run ok={} {:?} {:?}",
			reply.ok,
			reply.result.map(|r| r["result"].clone()),
			reply.error
		);
	}
}
