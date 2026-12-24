//! Catalog relay (what an inspector receives) against a real bridge.
//!
//!   BANANA_DECK_BRIDGE=ws://127.0.0.1:17190 cargo run --example catalog_probe

use std::time::Duration;

use banana_deck::{catalog, hub};
use serde_json::json;

#[tokio::main]
async fn main() {
	hub::start();
	tokio::time::sleep(Duration::from_millis(800)).await;
	let status = catalog::answer(&json!({"request": "status", "id": 1})).await.unwrap();
	println!("status: {status}");
	for (name, params) in [
		("brushes", json!({})),
		("brush_previews", json!({"mode": "SCULPT"})),
		("ops", json!({})),
		("ops", json!({"category": "mesh"})),
		("menus", json!({})),
		("editors", json!({})),
		("radial_controls", json!({"mode": "SCULPT"})),
		("operator.run", json!({"idname": "wm.quit_blender"})),
	] {
		let reply = catalog::answer(&json!({"request": "catalog", "id": 2, "name": name, "params": params}))
			.await
			.unwrap();
		let size = reply["result"].to_string().len();
		println!(
			"{name:<16} {params:<22} → result {size:>7} bytes, error {}, stale {}",
			reply["error"], reply["stale"]
		);
	}
}
