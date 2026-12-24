//! Slot action (“Add to deck”, #29): an empty key that Blender fills.
//!
//! The Elgato app does not let a plugin create a key: Slots are placed once, then
//! “Add to deck” in Blender sends content to them (`deck_add` message). The
//! content is stored in the key settings (`setSettings`), so it persists across
//! launches. Depending on `kind`, the key behaves like an Operator key (operator, tool,
//! menu), a Brush key, toggles a property, or uses a data-block: applies a material, adds
//! an object or a node group.
//!
//! Filled with an operator, tool, menu or brush, the slot keeps the settings of the
//! matching Operator or Brush key next to `content` (same fields, flattened), and its
//! inspector is that key's full inspector: the slot can be fine-tuned like a key of
//! that action. Slots filled before this get those settings on their next appearance.
//!
//! The plugin announces its visible slots to the bridge (`deck_slots`) on every
//! change and on connection: Blender offers “Next free / slot X”. With several Stream
//! Decks, each slot also carries the name of its deck.

use std::collections::BTreeMap;
use std::sync::Mutex;

use openaction::{Action, Instance, OpenActionResult, async_trait, get_instance};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{brush, operator};
use crate::render::{BG, BORDER, Key, MUTED, OPERATOR, TEXT};
use crate::store::{Command, KeyLogic, View, Visual};
use crate::{hub, icons, ids};

/// Content sent by Blender (`deck_add`): real bpy paths and ops.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Content {
	/// `operator`, `tool`, `brush_asset`, `property`, `menu`, `material`, `object` or
	/// `node_group`.
	pub kind: String,
	pub label: String,
	/// Icon suggested by Blender (catalog name, otherwise the derived icon).
	pub icon: Option<String>,
	pub payload: Value,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
	/// `None`: free slot.
	pub content: Option<Content>,
	/// Settings of the matching Operator or Brush key (see the module doc), edited in
	/// the slot inspector. Ignored while the slot is free.
	#[serde(flatten)]
	pub key: Map<String, Value>,
}

impl Settings {
	/// Filled slot: the content with the settings of its matching key.
	pub fn filled(content: Content) -> Self {
		let key = match content.key_settings() {
			Some(Value::Object(map)) => map,
			_ => Map::new(),
		};
		Self {
			content: Some(content),
			key,
		}
	}

	/// Name of the slot in Blender's menu: the one edited in the inspector if there is one.
	fn name(&self) -> String {
		let Some(content) = &self.content else {
			return String::new();
		};
		let text = |key: &str| self.key.get(key).and_then(Value::as_str).filter(|v| !v.is_empty());
		// Empty label, other action picked in the inspector: the label of Blender is out of date.
		let replaced = || {
			let now = text(content.marker()?)?;
			(now != content.text(content.marker()?)).then(|| text("name").unwrap_or(now))
		};
		text("label")
			.or_else(replaced)
			.map_or_else(|| content.label.clone(), String::from)
	}

	/// Slot filled before the full inspector: settings to store, with the matching key's
	/// settings added. `None`: nothing to add.
	pub fn upgraded(&self) -> Option<Self> {
		let content = self.content.as_ref()?;
		let marker = content.marker()?;
		let has = self
			.key
			.get(marker)
			.and_then(Value::as_str)
			.is_some_and(|v| !v.is_empty());
		(!has).then(|| Self::filled(content.clone()))
	}
}

impl Content {
	/// Validates a `deck_add`: `Err` if `kind` or the `payload` are not suitable.
	pub fn parse(item: &Value) -> Result<Self, String> {
		let content: Self = serde_json::from_value(item.clone()).map_err(|e| format!("unreadable content: {e}"))?;
		let text = |key: &str| {
			content
				.payload
				.get(key)
				.and_then(Value::as_str)
				.is_some_and(|v| !v.is_empty())
		};
		let required: &[&str] = match content.kind.as_str() {
			"operator" | "tool" | "menu" => &["idname"],
			"property" => &["path"],
			"brush_asset" | "material" | "object" | "node_group" => {
				&["asset_library_type", "relative_asset_identifier"]
			}
			other => return Err(format!("unknown kind: {other}")),
		};
		if let Some(missing) = required.iter().find(|k| !text(k)) {
			return Err(format!("payload ({}): {missing} required", content.kind));
		}
		Ok(content)
	}

	/// Field that tells the matching key's settings are present.
	fn marker(&self) -> Option<&'static str> {
		match self.kind.as_str() {
			"operator" | "tool" | "menu" => Some("idname"),
			"brush_asset" => Some("relative_asset_identifier"),
			_ => None,
		}
	}

	fn text(&self, key: &str) -> String {
		self.payload
			.get(key)
			.and_then(Value::as_str)
			.unwrap_or_default()
			.to_owned()
	}

	fn look(&self) -> icons::Look {
		icons::Look {
			icon: self.icon.clone().unwrap_or_default(),
			hide_detail: false,
		}
	}

	/// Operator key settings for an operator, tool or menu.
	fn operator_settings(&self) -> Option<operator::Settings> {
		let kind = match self.kind.as_str() {
			"operator" => operator::Kind::Operator,
			"tool" => operator::Kind::Tool,
			"menu" => operator::Kind::Menu,
			_ => return None,
		};
		let args: Map<String, Value> = self
			.payload
			.get("args")
			.and_then(Value::as_object)
			.cloned()
			.unwrap_or_default();
		Some(operator::Settings {
			kind,
			idname: self.text("idname"),
			// Args chosen in Blender: applied as is.
			execute: !args.is_empty(),
			args,
			label: self.label.clone(),
			look: self.look(),
			..Default::default()
		})
	}

	/// Brush key settings for a brush asset.
	fn brush_settings(&self) -> Option<brush::Settings> {
		(self.kind == "brush_asset").then(|| brush::Settings {
			name: self
				.payload
				.get("name")
				.and_then(Value::as_str)
				.map_or_else(|| self.label.clone(), String::from),
			mode: self.text("mode"),
			asset_library_type: self.text("asset_library_type"),
			asset_library_identifier: self.text("asset_library_identifier"),
			relative_asset_identifier: self.text("relative_asset_identifier"),
			// Blender preview sent with the addition (PNG data URL), if there is one.
			preview: self.text("preview"),
			label: self.label.clone(),
			custom: self.look(),
			..Default::default()
		})
	}

	/// Settings of the matching key, as stored next to `content`.
	fn key_settings(&self) -> Option<Value> {
		match (self.operator_settings(), self.brush_settings()) {
			(Some(op), _) => serde_json::to_value(op).ok(),
			(_, Some(brush)) => serde_json::to_value(brush).ok(),
			_ => None,
		}
	}

	/// Key logic matching the content; `key`: the stored settings of the matching key,
	/// used when present (edited in the inspector).
	fn logic(&self, key: &Map<String, Value>) -> Option<Box<dyn KeyLogic>> {
		let stored = || {
			let marker = self.marker()?;
			key.get(marker).and_then(Value::as_str).filter(|v| !v.is_empty())?;
			Some(Value::Object(key.clone()))
		};
		if let Some(derived) = self.operator_settings() {
			let settings = stored().and_then(|v| serde_json::from_value(v).ok()).unwrap_or(derived);
			return Some(Box::new(operator::OperatorKey::new(settings)));
		}
		if let Some(derived) = self.brush_settings() {
			let settings = stored().and_then(|v| serde_json::from_value(v).ok()).unwrap_or(derived);
			return Some(Box::new(brush::BrushKey::new(settings)));
		}
		if let Some((op, icon, detail)) = data_block(&self.kind) {
			return Some(Box::new(DataBlockKey {
				op,
				icon,
				detail,
				params: json!({
					"asset_library_type": self.text("asset_library_type"),
					"asset_library_identifier": self.text("asset_library_identifier"),
					"relative_asset_identifier": self.text("relative_asset_identifier"),
				}),
				label: self.label.clone(),
				look: self.look(),
			}));
		}
		(self.kind == "property").then(|| {
			Box::new(PropertyKey {
				path: self.text("path"),
				value: self.payload.get("value").cloned().filter(|v| !v.is_null()),
				label: self.label.clone(),
				look: self.look(),
			}) as Box<dyn KeyLogic>
		})
	}
}

/// Command, icon and small text of a key that uses a data-block; `None` for another kind.
fn data_block(kind: &str) -> Option<(&'static str, &'static str, &'static str)> {
	match kind {
		"material" => Some(("material.apply", "solid", "Material")),
		"object" => Some(("object.add", "cube", "Object")),
		"node_group" => Some(("node_group.add", "ngroup", "Node group")),
		_ => None,
	}
}

/// Uses a material, an object or a node group, from a library or from the open file.
struct DataBlockKey {
	op: &'static str,
	icon: &'static str,
	detail: &'static str,
	params: Value,
	label: String,
	look: icons::Look,
}

impl KeyLogic for DataBlockKey {
	fn paths(&self) -> Vec<String> {
		Vec::new()
	}

	fn render(&self, view: &View) -> Visual {
		if !view.online {
			return Visual {
				title: None,
				image: Some(crate::render::offline("offline")),
			};
		}
		let art = self.look.art(icons::Icon::path_named(self.icon, OPERATOR), OPERATOR);
		let image = Key {
			bg: BG,
			border: BORDER,
			fg: TEXT,
			art: art.as_ref(),
			big: Some(&self.label),
			label: self.look.detail(Some(self.detail)),
			label_color: Some(MUTED),
			opacity: 1.0,
			..Default::default()
		};
		Visual {
			title: None,
			image: Some(image.data_url()),
		}
	}

	fn press(&self, view: &View) -> Option<Command> {
		view.online.then(|| Command {
			op: self.op.into(),
			params: self.params.clone(),
		})
	}

	fn auto_icon(&self) -> Option<&'static str> {
		Some(self.icon)
	}
}

/// Toggle (without `value`) or assignment of a bpy property.
struct PropertyKey {
	path: String,
	value: Option<Value>,
	label: String,
	look: icons::Look,
}

impl KeyLogic for PropertyKey {
	fn paths(&self) -> Vec<String> {
		vec![self.path.clone()]
	}

	fn render(&self, view: &View) -> Visual {
		if !view.online {
			return Visual {
				title: None,
				image: Some(crate::render::offline("offline")),
			};
		}
		let current = view.get(&self.path);
		let on = match &self.value {
			Some(value) => current == value,
			None => current.as_bool().unwrap_or(false),
		};
		let detail = match (&self.value, current) {
			(None, Value::Bool(b)) => (if *b { "on" } else { "off" }).to_owned(),
			(_, Value::Null) => "unavailable".to_owned(),
			(_, Value::String(s)) => s.clone(),
			(_, other) => other.to_string(),
		};
		let art = self.look.art(icons::Icon::path_named("prop", OPERATOR), OPERATOR);
		let image = Key {
			bg: if on { "#26252A" } else { BG },
			border: if on { OPERATOR } else { BORDER },
			fg: TEXT,
			art: art.as_ref(),
			big: Some(&self.label),
			label: self.look.detail(Some(&detail)),
			label_color: Some(if on { OPERATOR } else { MUTED }),
			dot: on.then_some(OPERATOR),
			opacity: 1.0,
			..Default::default()
		};
		Visual {
			title: None,
			image: Some(image.data_url()),
		}
	}

	fn press(&self, view: &View) -> Option<Command> {
		if !view.online {
			return None;
		}
		let value = match &self.value {
			Some(value) => value.clone(),
			None => Value::Bool(!view.get(&self.path).as_bool()?),
		};
		Some(Command {
			op: "property.set".into(),
			params: json!({"path": self.path, "value": value}),
		})
	}

	fn auto_icon(&self) -> Option<&'static str> {
		Some("prop")
	}
}

pub struct SlotKey {
	inner: Option<Box<dyn KeyLogic>>,
}

impl SlotKey {
	pub fn new(settings: &Settings) -> Self {
		Self {
			inner: settings.content.as_ref().and_then(|c| c.logic(&settings.key)),
		}
	}
}

/// Banana of the logo (64×64): the fruit, then its shaded side.
const BANANA: [(&str, &str); 2] = [
	(
		crate::packs::BANANA,
		"M20.5 10.8c1.7-1 4.3-.6 5 1.3l1.5 4.4C28.8 27 36 34.5 48.5 37c3.6.7 6.5 2.2 6.5 4.7 0 1.9-1.5 3.2-3.6 3.9C33.5 51.7 15.5 41.5 16.5 21.5c.1-2.2 1.2-3.8 2.2-5.3.9-1.4.2-4 1.8-5.4z",
	),
	(
		crate::packs::BANANA_SHADE,
		"M16.5 21.5C15.5 41.5 33.5 51.7 51.4 45.6c2.1-.7 3.6-2 3.6-3.9 0-.5-.1-1-.4-1.4-1 1-2.5 1.5-4.3 1.8C35 44.3 21.5 36 19.3 19.5c-.2-1.3-.3-2.4-.2-3.9-1.2 1.7-2.5 3.5-2.6 5.9z",
	),
];

/// Image of a free slot: the banana of the logo.
pub fn free_image() -> String {
	let banana: String = BANANA
		.iter()
		.map(|(color, path)| format!(r#"<path d="{path}" fill="{color}"/>"#))
		.collect();
	crate::render::data_url(&format!(
		r##"<svg xmlns="http://www.w3.org/2000/svg" width="144" height="144" viewBox="0 0 144 144"><rect x="3" y="3" width="138" height="138" rx="26" fill="#17181C" stroke="#3A3C44" stroke-width="5"/><g transform="translate(10 2) scale(1.75)">{banana}</g><text x="72" y="122" text-anchor="middle" font-family="Inter, 'Noto Sans', sans-serif" font-weight="600" font-size="16" fill="{MUTED}">Add to deck</text></svg>"##
	))
}

impl KeyLogic for SlotKey {
	fn paths(&self) -> Vec<String> {
		self.inner.as_ref().map(|i| i.paths()).unwrap_or_default()
	}

	fn render(&self, view: &View) -> Visual {
		match &self.inner {
			Some(inner) => inner.render(view),
			None => Visual {
				title: None,
				image: Some(free_image()),
			},
		}
	}

	fn press(&self, view: &View) -> Option<Command> {
		self.inner.as_ref()?.press(view)
	}

	fn press_all(&self, view: &View) -> Vec<Command> {
		self.inner.as_ref().map(|i| i.press_all(view)).unwrap_or_default()
	}

	fn auto_icon(&self) -> Option<&'static str> {
		self.inner.as_ref()?.auto_icon()
	}
}

// --- Visible slots and “Add to deck” ------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Place {
	device: String,
	row: u8,
	column: u8,
}

#[derive(Clone, Debug)]
struct Slot {
	place: Place,
	free: bool,
	label: String,
}

/// Visible slots, by instance.
static SLOTS: Mutex<BTreeMap<String, Slot>> = Mutex::new(BTreeMap::new());

fn ordered() -> Vec<(String, Slot)> {
	let mut slots: Vec<_> = SLOTS
		.lock()
		.unwrap()
		.iter()
		.map(|(id, s)| (id.clone(), s.clone()))
		.collect();
	slots.sort_by(|a, b| a.1.place.cmp(&b.1.place));
	slots
}

/// Connected decks: name by device id (see `decks_changed`).
static DECKS: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// Name of each deck for Blender's menu. Two decks of the same name are numbered, in the
/// order of their ids: the order of their slots. Empty with a single deck: nothing to tell apart.
fn deck_names(decks: &BTreeMap<String, String>) -> BTreeMap<&str, String> {
	if decks.len() < 2 {
		return BTreeMap::new();
	}
	let named = |name: &str| match name.trim() {
		"" => "Stream Deck".to_owned(),
		name => name.to_owned(),
	};
	let mut seen: BTreeMap<String, usize> = BTreeMap::new();
	decks
		.iter()
		.map(|(id, name)| {
			let name = named(name);
			let twins = decks.values().filter(|other| named(other) == name).count();
			let number = seen.entry(name.clone()).or_default();
			*number += 1;
			let shown = if twins > 1 { format!("{name} ({number})") } else { name };
			(id.as_str(), shown)
		})
		.collect()
}

/// A deck was plugged in or unplugged: the slots are announced again if their deck names
/// may have changed.
pub async fn decks_changed() {
	let decks: BTreeMap<String, String> = openaction::get_connected_devices()
		.await
		.into_iter()
		.map(|(id, info)| (id, info.name))
		.collect();
	let changed = {
		let mut known = DECKS.lock().unwrap();
		let changed = *known != decks;
		*known = decks;
		changed
	};
	if changed {
		announce();
	}
}

/// `deck_slots` message of the visible slots, in deck order.
pub fn slots_message() -> Value {
	message_of(ordered(), &DECKS.lock().unwrap())
}

fn message_of(slots: Vec<(String, Slot)>, decks: &BTreeMap<String, String>) -> Value {
	let names = deck_names(decks);
	let slots: Vec<Value> = slots
		.into_iter()
		.map(|(id, s)| {
			let mut slot = json!({"id": id, "free": s.free});
			if !s.label.is_empty() {
				slot["label"] = json!(s.label);
			}
			if let Some(name) = names.get(s.place.device.as_str()) {
				slot["deck"] = json!(name);
			}
			slot
		})
		.collect();
	json!({"type": "deck_slots", "id": "slots", "slots": slots})
}

/// Announces the slots to the bridge (on every change and on connection).
pub fn announce() {
	hub::send(slots_message());
}

fn remember(instance: &Instance, settings: &Settings) {
	let place = Place {
		device: instance.device_id.clone(),
		row: instance.coordinates.as_ref().map_or(0, |c| c.row),
		column: instance.coordinates.as_ref().map_or(0, |c| c.column),
	};
	let slot = Slot {
		place,
		free: settings.content.is_none(),
		label: settings.name(),
	};
	SLOTS.lock().unwrap().insert(instance.instance_id.clone(), slot);
	announce();
}

/// Target slot: the one named, otherwise the first free one in deck order.
fn target(slot: Option<&str>) -> Result<String, (u16, String)> {
	let slots = ordered();
	match slot {
		Some(id) => slots
			.iter()
			.find(|(i, _)| i == id)
			.map(|(i, _)| i.clone())
			.ok_or((404, format!("unknown slot: {id}"))),
		None => slots
			.iter()
			.find(|(_, s)| s.free)
			.map(|(i, _)| i.clone())
			.ok_or((409, "no free slot on the deck".into())),
	}
}

/// `deck_add` received: fills the slot, saves it, acknowledges.
pub async fn fill(id: Value, slot: Option<String>, item: Value) {
	let result = async {
		let content = Content::parse(&item).map_err(|e| (400, e))?;
		let target = target(slot.as_deref())?;
		let instance = get_instance(target.clone())
			.await
			.ok_or((404, format!("slot no longer visible: {target}")))?;
		let settings = Settings::filled(content);
		instance
			.set_settings(&settings)
			.await
			.map_err(|e| (500, format!("settings not saved: {e}")))?;
		hub::show(&target, Box::new(SlotKey::new(&settings))).await;
		remember(&instance, &settings);
		log::info!("added to deck: {target}");
		Ok(json!({"slot": target}))
	}
	.await;
	if let Err((code, error)) = &result {
		log::warn!("add to deck refused ({code}): {error}");
	}
	hub::reply(id, result);
}

pub struct SlotAction;

#[async_trait]
impl Action for SlotAction {
	const UUID: &'static str = ids::ACTION_SLOT;
	type Settings = Settings;

	async fn will_appear(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		// Filled before the full inspector: store the matching key's settings now.
		let upgraded = settings.upgraded();
		if let Some(upgraded) = &upgraded
			&& let Err(error) = instance.set_settings(upgraded).await
		{
			log::warn!("slot settings not upgraded: {error}");
		}
		let settings = upgraded.as_ref().unwrap_or(settings);
		hub::show(&instance.instance_id, Box::new(SlotKey::new(settings))).await;
		remember(instance, settings);
		Ok(())
	}

	async fn did_receive_settings(&self, instance: &Instance, settings: &Settings) -> OpenActionResult<()> {
		hub::show(&instance.instance_id, Box::new(SlotKey::new(settings))).await;
		remember(instance, settings);
		Ok(())
	}

	async fn will_disappear(&self, instance: &Instance, _: &Settings) -> OpenActionResult<()> {
		hub::hide(&instance.instance_id);
		SLOTS.lock().unwrap().remove(&instance.instance_id);
		announce();
		Ok(())
	}

	async fn key_up(&self, instance: &Instance, _: &Settings) -> OpenActionResult<()> {
		hub::press_later(&instance.instance_id);
		Ok(())
	}

	async fn send_to_plugin(&self, instance: &Instance, _: &Settings, payload: &Value) -> OpenActionResult<()> {
		crate::catalog::relay(instance, payload).await
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::bridge::Values;

	fn view(values: &Values) -> View<'_> {
		View { values, online: true }
	}

	#[test]
	fn valid_and_refused_contents() {
		let bevel =
			json!({"kind": "operator", "label": "Bevel", "payload": {"idname": "mesh.bevel", "args": {"segments": 3}}});
		assert!(Content::parse(&bevel).is_ok());
		assert!(Content::parse(&json!({"kind": "nope", "label": "x", "payload": {}})).is_err());
		let err = Content::parse(&json!({"kind": "property", "label": "x", "payload": {}})).unwrap_err();
		assert!(err.contains("path"), "{err}");
	}

	#[test]
	fn filled_operator_sends_its_args() {
		let content = Content::parse(
			&json!({"kind": "operator", "label": "Bevel", "payload": {"idname": "mesh.bevel", "args": {"segments": 3}}}),
		)
		.unwrap();
		let key = SlotKey::new(&Settings {
			content: Some(content),
			..Default::default()
		});
		let values = Values::new();
		let commands = key.press_all(&view(&values));
		assert_eq!(commands.len(), 1);
		assert_eq!(commands[0].op, "operator.run");
		assert_eq!(commands[0].params["idname"], "mesh.bevel");
		assert_eq!(commands[0].params["args"]["segments"], 3);
		assert_eq!(key.auto_icon(), Some("bevel"));
	}

	#[test]
	fn free_does_nothing() {
		let key = SlotKey::new(&Settings::default());
		let values = Values::new();
		assert!(key.press_all(&view(&values)).is_empty());
		assert!(key.render(&view(&values)).image.is_some());
	}

	#[test]
	fn property_toggle_and_value() {
		let toggle = Content::parse(
			&json!({"kind": "property", "label": "X-ray", "payload": {"path": "space_data.shading.show_xray"}}),
		)
		.unwrap();
		let key = SlotKey::new(&Settings {
			content: Some(toggle),
			..Default::default()
		});
		assert_eq!(key.paths(), vec!["space_data.shading.show_xray".to_owned()]);
		let mut values = Values::new();
		values.insert("space_data.shading.show_xray".into(), json!(true));
		let command = key.press(&view(&values)).unwrap();
		assert_eq!(
			command.params,
			json!({"path": "space_data.shading.show_xray", "value": false})
		);

		let set = Content::parse(
			&json!({"kind": "property", "label": "Solid", "payload": {"path": "space_data.shading.type", "value": "SOLID"}}),
		)
		.unwrap();
		let key = SlotKey::new(&Settings {
			content: Some(set),
			..Default::default()
		});
		assert_eq!(key.press(&view(&values)).unwrap().params["value"], "SOLID");
	}

	#[test]
	fn brush_asset() {
		let brush = Content::parse(&json!({"kind": "brush_asset", "label": "Clay", "payload": {
			"asset_library_type": "ESSENTIALS", "asset_library_identifier": "",
			"relative_asset_identifier": "brushes/essentials_brushes-mesh_sculpt.blend/Brush/Clay Strips",
			"name": "Clay Strips", "mode": "SCULPT"}}))
		.unwrap();
		let key = SlotKey::new(&Settings {
			content: Some(brush),
			..Default::default()
		});
		let mut values = Values::new();
		values.insert("active_object.type".into(), json!("MESH"));
		let commands = key.press_all(&view(&values));
		assert_eq!(commands.last().unwrap().op, "brush.activate");
	}

	#[test]
	fn brush_asset_with_preview_shows_it() {
		use base64::Engine;
		let png = "data:image/png;base64,iVBORw0KGgo=";
		let brush = Content::parse(&json!({"kind": "brush_asset", "label": "Clay", "payload": {
			"asset_library_type": "ESSENTIALS", "relative_asset_identifier": "a.blend/Brush/Clay",
			"mode": "SCULPT", "preview": png}}))
		.unwrap();
		let key = SlotKey::new(&Settings {
			content: Some(brush),
			..Default::default()
		});
		let values = Values::new();
		let url = key.render(&view(&values)).image.unwrap();
		let svg = base64::engine::general_purpose::STANDARD
			.decode(url.split_once(',').unwrap().1)
			.unwrap();
		assert!(
			String::from_utf8(svg).unwrap().contains(png),
			"the Blender preview is on the key"
		);
	}

	#[test]
	fn data_block_kinds_send_their_reference() {
		for (kind, folder, op, icon) in [
			("material", "Material", "material.apply", "solid"),
			("object", "Object", "object.add", "cube"),
			("node_group", "NodeTree", "node_group.add", "ngroup"),
		] {
			let reference = json!({
				"asset_library_type": "CUSTOM", "asset_library_identifier": "Mine",
				"relative_asset_identifier": format!("props.blend/{folder}/Red"),
			});
			let mut payload = reference.clone();
			payload["name"] = json!("Red");
			let content = Content::parse(&json!({"kind": kind, "label": "Red", "payload": payload})).unwrap();
			let settings = Settings::filled(content);
			assert!(settings.key.is_empty() && settings.upgraded().is_none());
			assert_eq!(settings.name(), "Red");
			let key = SlotKey::new(&settings);
			let values = Values::new();
			let commands = key.press_all(&view(&values));
			assert_eq!(commands.len(), 1);
			assert_eq!((commands[0].op.as_str(), &commands[0].params), (op, &reference));
			assert_eq!(key.auto_icon(), Some(icon));
			assert!(icons::Icon::path_named(icon, OPERATOR).is_some());
			let offline = View {
				values: &values,
				online: false,
			};
			assert!(key.press_all(&offline).is_empty());
			let missing = json!({"kind": kind, "label": "Red", "payload": {"asset_library_type": "LOCAL"}});
			assert!(Content::parse(&missing).is_err());
		}
	}

	fn decks(list: &[(&str, &str)]) -> BTreeMap<String, String> {
		list.iter()
			.map(|(id, name)| (id.to_string(), name.to_string()))
			.collect()
	}

	fn slot_on(device: &str, label: &str) -> Slot {
		Slot {
			place: Place {
				device: device.into(),
				row: 0,
				column: 0,
			},
			free: label.is_empty(),
			label: label.into(),
		}
	}

	#[test]
	fn slots_name_their_deck_only_with_several_decks() {
		let slots = || {
			vec![
				("a".to_owned(), slot_on("d1", "")),
				("b".to_owned(), slot_on("d2", "Bevel")),
			]
		};
		let one = message_of(slots(), &decks(&[("d1", "Stream Deck XL")]));
		assert_eq!(
			one["slots"],
			json!([{"id": "a", "free": true}, {"id": "b", "free": false, "label": "Bevel"}])
		);
		let two = message_of(slots(), &decks(&[("d1", "Stream Deck XL"), ("d2", "Stream Deck Mini")]));
		assert_eq!(two["slots"][0]["deck"], "Stream Deck XL");
		assert_eq!(two["slots"][1]["deck"], "Stream Deck Mini");
	}

	#[test]
	fn decks_of_the_same_name_are_numbered() {
		let twins = decks(&[("d1", "XL"), ("d2", "Mini"), ("d3", "XL"), ("d4", " ")]);
		let names = deck_names(&twins);
		assert_eq!(names["d1"], "XL (1)");
		assert_eq!(names["d2"], "Mini");
		assert_eq!(names["d3"], "XL (2)");
		assert_eq!(names["d4"], "Stream Deck");
	}

	#[test]
	fn settings_read_back_identically() {
		let content = Content::parse(
			&json!({"kind": "menu", "label": "Add", "icon": "add", "payload": {"idname": "VIEW3D_MT_add"}}),
		)
		.unwrap();
		let settings = Settings::filled(content);
		assert_eq!(settings.key["kind"], "menu");
		assert_eq!(settings.key["idname"], "VIEW3D_MT_add");
		let back: Settings = serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
		assert_eq!(back, settings, "persistence: setSettings then read back");
		let empty: Settings = serde_json::from_value(json!({})).unwrap();
		assert!(empty.content.is_none());
	}

	#[test]
	fn filled_slot_uses_the_settings_edited_in_its_inspector() {
		let content = Content::parse(
			&json!({"kind": "operator", "label": "Bevel", "payload": {"idname": "mesh.bevel", "args": {"segments": 3}}}),
		)
		.unwrap();
		let mut settings = Settings::filled(content);
		assert!(settings.upgraded().is_none(), "already has its key settings");
		// Edited like an Operator key: other args, run in Edit mode first.
		settings.key.insert("args".into(), json!({"segments": 5}));
		settings.key.insert("mode".into(), json!("EDIT"));
		let stored: Settings = serde_json::from_value(serde_json::to_value(&settings).unwrap()).unwrap();
		let values = Values::new();
		let commands = SlotKey::new(&stored).press_all(&view(&values));
		assert_eq!(commands[0].params["args"]["segments"], 5);
		assert_eq!(commands[0].params["mode"], "EDIT");
	}

	#[test]
	fn name_in_blender_follows_the_inspector() {
		let content =
			Content::parse(&json!({"kind": "operator", "label": "Bevel", "payload": {"idname": "mesh.bevel"}}))
				.unwrap();
		let mut settings = Settings::filled(content);
		assert_eq!(settings.name(), "Bevel");
		settings.key.insert("label".into(), json!("My bevel"));
		assert_eq!(settings.name(), "My bevel");
		settings.key.insert("label".into(), json!(""));
		assert_eq!(settings.name(), "Bevel");
		settings.key.insert("idname".into(), json!("mesh.inset"));
		assert_eq!(settings.name(), "mesh.inset");
		assert_eq!(Settings::default().name(), "");
	}

	#[test]
	fn refilled_slot_keeps_nothing_of_the_previous_one() {
		let parse = |item: Value| Content::parse(&item).unwrap();
		let bevel =
			json!({"kind": "operator", "label": "Bevel", "payload": {"idname": "mesh.bevel", "args": {"segments": 3}}});
		let mut settings = Settings::filled(parse(bevel));
		settings.key.insert("mode".into(), json!("EDIT"));
		settings = Settings::filled(parse(
			json!({"kind": "property", "label": "X-ray", "payload": {"path": "space_data.shading.show_xray"}}),
		));
		assert!(settings.key.is_empty());
		settings = Settings::filled(parse(
			json!({"kind": "operator", "label": "Inset", "payload": {"idname": "mesh.inset"}}),
		));
		assert_eq!(settings.key["idname"], "mesh.inset");
		assert_eq!(settings.key["args"], json!({}));
		assert_eq!(settings.key["mode"], "");
	}

	#[test]
	fn old_filled_slot_is_upgraded() {
		let brush = Content::parse(&json!({"kind": "brush_asset", "label": "Clay", "payload": {
			"asset_library_type": "ESSENTIALS",
			"relative_asset_identifier": "brushes/essentials_brushes-mesh_sculpt.blend/Brush/Clay Strips",
			"name": "Clay Strips", "mode": "SCULPT"}}))
		.unwrap();
		let old = Settings {
			content: Some(brush),
			..Default::default()
		};
		let up = old.upgraded().unwrap();
		assert_eq!(up.key["name"], "Clay Strips");
		assert_eq!(up.key["mode"], "SCULPT");
		let property = Content::parse(&json!({"kind": "property", "label": "x", "payload": {"path": "a.b"}})).unwrap();
		let free_like = Settings {
			content: Some(property),
			..Default::default()
		};
		assert!(free_like.upgraded().is_none(), "a property has no matching key");
		assert!(Settings::default().upgraded().is_none());
	}
}
