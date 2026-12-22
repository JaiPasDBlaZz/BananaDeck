//! Tries the Brush action against a real bridge: for each paint mode, activates an
//! essential brush, changes its size (unified or not) and checks the value shown.
//!
//!   cargo run --example brush_probe -- ws://127.0.0.1:17190
//!
//! Run against a headless Blender (factory startup): the test adds a
//! Grease Pencil to the scene.

use std::time::Duration;

use banana_deck::actions::brush::{BrushKey, Settings};
use banana_deck::bridge::{Bridge, Event, Options};
use banana_deck::modes;
use banana_deck::store::{KeyLogic, View};
use serde_json::json;

const CASES: &[(&str, &str, &str)] = &[
	(
		"SCULPT",
		"Clay Strips",
		"brushes/essentials_brushes-mesh_sculpt.blend/Brush/Clay Strips",
	),
	(
		"VERTEX_PAINT",
		"Airbrush",
		"brushes/essentials_brushes-mesh_vertex.blend/Brush/Airbrush",
	),
	(
		"WEIGHT_PAINT",
		"Add Weight",
		"brushes/essentials_brushes-mesh_weight.blend/Brush/Add Weight",
	),
	(
		"TEXTURE_PAINT",
		"Airbrush",
		"brushes/essentials_brushes-mesh_texture.blend/Brush/Airbrush",
	),
	(
		"PAINT_GREASE_PENCIL",
		"Airbrush",
		"brushes/essentials_brushes-gp_draw.blend/Brush/Airbrush",
	),
];

async fn settle() {
	tokio::time::sleep(Duration::from_millis(250)).await;
}

#[tokio::main]
async fn main() {
	let url = std::env::args().nth(1).unwrap_or_else(|| "ws://127.0.0.1:17190".into());
	let bridge = Bridge::spawn(Options::new(url));
	let mut events = bridge.subscribe();
	let keys: Vec<BrushKey> = CASES
		.iter()
		.map(|(mode, name, id)| {
			BrushKey::new(Settings {
				name: (*name).into(),
				mode: (*mode).into(),
				asset_library_type: "ESSENTIALS".into(),
				relative_asset_identifier: (*id).into(),
				..Default::default()
			})
		})
		.collect();
	bridge.watch(keys.iter().flat_map(|k| k.paths()));
	while !matches!(events.recv().await, Ok(Event::State(_))) {}

	let mut failures = 0;
	for (key, (mode, name, _)) in keys.iter().zip(CASES) {
		if *mode == "PAINT_GREASE_PENCIL" {
			bridge.command("mode.set", json!({"mode": "OBJECT"})).await;
			let r = bridge
				.command(
					"operator.run",
					json!({"idname": "object.grease_pencil_add", "args": {"type": "STROKE"}}),
				)
				.await;
			println!("add Grease Pencil → ok={} {:?}", r.ok, r.error);
			settle().await;
		}
		let commands = {
			let values = bridge.values();
			key.press_all(&View {
				values: &values,
				online: true,
			})
		};
		for c in commands {
			let reply = bridge.command(&c.op, c.params).await;
			if !reply.ok {
				println!("{mode}: {} refused: {:?}", c.op, reply.error);
			}
		}
		let paint = modes::paint_attr(mode).unwrap();
		for (unified, size) in [(false, 42), (true, 57)] {
			let base = format!("tool_settings.{paint}");
			bridge
				.command(
					"property.set",
					json!({"path": format!("{base}.brush.use_unified_size"), "value": unified}),
				)
				.await;
			let target = if unified {
				format!("{base}.unified_paint_settings.size")
			} else {
				format!("{base}.brush.size")
			};
			bridge
				.command("property.set", json!({"path": target, "value": size}))
				.await;
			settle().await;
			let values = bridge.values();
			let view = View {
				values: &values,
				online: true,
			};
			let image = key.render(&view).image.unwrap();
			use base64::Engine;
			let svg = String::from_utf8(
				base64::engine::general_purpose::STANDARD
					.decode(image.split_once(',').unwrap().1)
					.unwrap(),
			)
			.unwrap();
			let ok = svg.contains(&format!(">{size} · "));
			failures += usize::from(!ok);
			println!(
				"{mode:>20} {name:<12} unified={unified:<5} expected size {size} → {}",
				if ok { "ok" } else { "WRONG" }
			);
		}
	}
	println!("failures: {failures}");
}
