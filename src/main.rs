use banana_deck::globals::Globals;
use banana_deck::{actions, hub, ids, keyboard, logging};
use openaction::global_events::{
	DeviceDidConnectEvent, DeviceDidDisconnectEvent, DidReceiveGlobalSettingsEvent, GlobalEventHandler,
	set_global_event_handler,
};

/// Global settings (#38): requested from the host at startup, applied on every send.
struct Global;

#[openaction::async_trait]
impl GlobalEventHandler for Global {
	async fn plugin_ready(&self) -> openaction::OpenActionResult<()> {
		openaction::get_global_settings().await
	}

	async fn did_receive_global_settings(
		&self,
		event: DidReceiveGlobalSettingsEvent,
	) -> openaction::OpenActionResult<()> {
		hub::apply_globals(Globals::from_value(&event.payload.settings));
		Ok(())
	}

	async fn device_did_connect(&self, _: DeviceDidConnectEvent) -> openaction::OpenActionResult<()> {
		hub::device_connected();
		Ok(())
	}

	async fn device_did_disconnect(&self, event: DeviceDidDisconnectEvent) -> openaction::OpenActionResult<()> {
		hub::device_disconnected(&event.device);
		Ok(())
	}
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
	logging::init();
	keyboard::abort_on_panic_elsewhere();
	log::info!("{} {} starting", ids::PLUGIN, env!("CARGO_PKG_VERSION"));

	hub::start();
	set_global_event_handler(&Global);
	openaction::register_action(actions::mode::ModeAction::default()).await;
	openaction::register_action(actions::brush::BrushAction).await;
	openaction::register_action(actions::operator::OperatorAction).await;
	openaction::register_action(actions::radial::RadialAction).await;
	openaction::register_action(actions::shortcut::ShortcutAction::default()).await;
	openaction::register_action(actions::script::ScriptAction).await;
	openaction::register_action(actions::editor::EditorAction).await;
	openaction::register_action(actions::slot::SlotAction).await;
	openaction::register_action(actions::dial::DialAction::default()).await;
	openaction::run(std::env::args().collect()).await?;
	Ok(())
}
