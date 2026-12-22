//! Tries the Operator action against a real bridge: active tool, operator with enum
//! (`grease_pencil.set_stroke_type`), menu.
//!
//!   cargo run --example operator_probe -- ws://127.0.0.1:17190
//!
//! Run against a headless Blender (factory startup).

use std::time::Duration;

use banana_deck::actions::operator::{Kind, OperatorKey, PATH_TOOL, Settings};
use banana_deck::bridge::{Bridge, Event, Options};
use banana_deck::store::{KeyLogic, View};
use serde_json::{Map, json};

async fn press(bridge: &Bridge, key: &OperatorKey) -> bool {
	let command = {
		let values = bridge.values();
		key.press(&View {
			values: &values,
			online: true,
		})
		.unwrap()
	};
	let reply = bridge.command(&command.op, command.params.clone()).await;
	println!(
		"{} {} → ok={} {:?} {:?}",
		command.op, command.params, reply.ok, reply.result, reply.error
	);
	tokio::time::sleep(Duration::from_millis(250)).await;
	reply.ok
}

#[tokio::main]
async fn main() {
	let url = std::env::args().nth(1).unwrap_or_else(|| "ws://127.0.0.1:17190".into());
	let bridge = Bridge::spawn(Options::new(url));
	let mut events = bridge.subscribe();
	let rotate = OperatorKey::new(Settings {
		kind: Kind::Tool,
		idname: "builtin.rotate".into(),
		..Default::default()
	});
	let move_ = OperatorKey::new(Settings {
		kind: Kind::Tool,
		idname: "builtin.move".into(),
		..Default::default()
	});
	bridge.watch(rotate.paths().into_iter().chain(["active_object.type".to_owned()]));
	while !matches!(events.recv().await, Ok(Event::State(_))) {}

	let active = |key: &OperatorKey| {
		let values = bridge.values();
		let svg = key
			.render(&View {
				values: &values,
				online: true,
			})
			.image
			.unwrap();
		use base64::Engine;
		let svg = String::from_utf8(
			base64::engine::general_purpose::STANDARD
				.decode(svg.split_once(',').unwrap().1)
				.unwrap(),
		)
		.unwrap();
		(values.get(PATH_TOOL).cloned(), svg.contains(">active<"))
	};
	press(&bridge, &rotate).await;
	println!(
		"tool = {:?}; Rotate lit={} Move lit={}",
		active(&rotate).0,
		active(&rotate).1,
		active(&move_).1
	);
	press(&bridge, &move_).await;
	println!(
		"tool = {:?}; Rotate lit={} Move lit={}",
		active(&move_).0,
		active(&rotate).1,
		active(&move_).1
	);

	bridge
		.command(
			"operator.run",
			json!({"idname": "object.grease_pencil_add", "args": {"type": "STROKE"}, "execute": true}),
		)
		.await;
	let mut args = Map::new();
	args.insert("type".into(), json!("FILL"));
	let fill = OperatorKey::new(Settings {
		idname: "grease_pencil.set_stroke_type".into(),
		args,
		execute: true,
		mode: "EDIT".into(),
		..Default::default()
	});
	let ok = press(&bridge, &fill).await;
	let check = bridge.command("property.get", json!({"path": "mode"})).await;
	println!(
		"set_stroke_type FILL ok={ok}, mode={:?}",
		check.result.map(|r| r["value"].clone())
	);

	let menu = OperatorKey::new(Settings {
		kind: Kind::Menu,
		idname: "VIEW3D_MT_object".into(),
		..Default::default()
	});
	press(&bridge, &menu).await;
}
