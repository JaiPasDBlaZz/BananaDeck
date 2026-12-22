//! WebSocket client (`src/bridge.rs`) against a fake bridge.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use banana_deck::bridge::{Bridge, Event, Options, Reply};
use futures_util::{FutureExt, SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinHandle;
use tokio_tungstenite::tungstenite::Message;

const WAIT: Duration = Duration::from_secs(3);

/// Fake bridge: sends `welcome` on every connection, forwards to the test what the
/// client sends, and sends what the test gives it on the current connection.
struct FakeBridge {
	port: u16,
	inbox: mpsc::UnboundedReceiver<Value>,
	current: Arc<Mutex<Option<mpsc::UnboundedSender<Message>>>>,
	task: JoinHandle<()>,
}

impl FakeBridge {
	async fn start(port: u16) -> Self {
		let listener = TcpListener::bind(("127.0.0.1", port)).await.expect("fake bridge port");
		let port = listener.local_addr().unwrap().port();
		let (inbox_tx, inbox) = mpsc::unbounded_channel();
		let current: Arc<Mutex<Option<mpsc::UnboundedSender<Message>>>> = Arc::default();
		let slot = current.clone();
		let task = tokio::spawn(async move {
			while let Ok((stream, _)) = listener.accept().await {
				let Ok(socket) = tokio_tungstenite::accept_async(stream).await else {
					continue;
				};
				let (mut write, mut read) = socket.split();
				let (out_tx, mut out_rx) = mpsc::unbounded_channel::<Message>();
				*slot.lock().unwrap() = Some(out_tx);
				let welcome = json!({"type": "welcome", "protocol_version": "0.1", "server": "fake-bridge"});
				let _ = write.send(Message::text(welcome.to_string())).await;
				let inbox_tx = inbox_tx.clone();
				tokio::spawn(async move {
					loop {
						tokio::select! {
							incoming = read.next() => match incoming {
								Some(Ok(Message::Text(text))) => {
									let _ = inbox_tx.send(serde_json::from_str(&text).unwrap());
								}
								Some(Ok(_)) => {}
								_ => break,
							},
							outgoing = out_rx.recv() => match outgoing {
								Some(Message::Close(_)) | None => {
									let _ = write.close().await;
									break;
								}
								Some(message) => {
									let _ = write.send(message).await;
								}
							},
						}
					}
				});
			}
		});
		Self {
			port,
			inbox,
			current,
			task,
		}
	}

	fn url(&self) -> String {
		format!("ws://127.0.0.1:{}", self.port)
	}

	async fn recv(&mut self) -> Value {
		tokio::time::timeout(WAIT, self.inbox.recv())
			.await
			.expect("the client sent nothing")
			.unwrap()
	}

	fn send(&self, value: Value) {
		let current = self.current.lock().unwrap();
		current
			.as_ref()
			.expect("no client connected")
			.send(Message::text(value.to_string()))
			.unwrap();
	}

	/// Cuts the current connection (the client must reconnect).
	fn drop_connection(&self) {
		if let Some(out) = self.current.lock().unwrap().take() {
			let _ = out.send(Message::Close(None));
		}
	}

	fn stop(self) {
		self.drop_connection();
		self.task.abort();
	}
}

fn options(url: String) -> Options {
	Options {
		timeout: Duration::from_millis(400),
		retry_min: Duration::from_millis(30),
		retry_max: Duration::from_millis(100),
		..Options::new(url)
	}
}

async fn next_event(events: &mut broadcast::Receiver<Event>) -> Event {
	tokio::time::timeout(WAIT, events.recv())
		.await
		.expect("no event")
		.unwrap()
}

/// Waits for a `watch` from the client, answers it, then sends `state`.
async fn answer_watch(fake: &mut FakeBridge, values: Value) -> Value {
	let watch = fake.recv().await;
	assert_eq!(watch["type"], "watch");
	fake.send(json!({"type": "result", "id": watch["id"], "op": "watch", "status": "ok", "code": 200, "result": {}}));
	fake.send(json!({"type": "state", "seq": 1, "values": values}));
	watch
}

#[tokio::test]
async fn watch_sent_on_connect_then_state() {
	let mut fake = FakeBridge::start(0).await;
	let bridge = Bridge::spawn(options(fake.url()));
	let mut events = bridge.subscribe();
	bridge.watch(["mode", "area.ui_type", "mode"]);

	let watch = answer_watch(&mut fake, json!({"mode": "SCULPT", "area.ui_type": "VIEW_3D"})).await;
	assert_eq!(watch["paths"], json!(["mode", "area.ui_type"]));

	assert_eq!(
		next_event(&mut events).await,
		Event::Connected {
			server: "fake-bridge 0.1".into()
		}
	);
	let Event::State(values) = next_event(&mut events).await else {
		panic!("state expected")
	};
	assert_eq!(values["mode"], "SCULPT");
	assert_eq!(bridge.values()["area.ui_type"], "VIEW_3D");
	fake.stop();
}

#[tokio::test]
async fn command_result_before_the_changes_it_causes() {
	let mut fake = FakeBridge::start(0).await;
	let bridge = Bridge::spawn(options(fake.url()));
	let mut events = bridge.subscribe();
	bridge.watch(["mode"]);
	answer_watch(&mut fake, json!({"mode": "OBJECT"})).await;
	assert!(matches!(next_event(&mut events).await, Event::Connected { .. }));
	assert!(matches!(next_event(&mut events).await, Event::State(_)));

	let command = bridge.command("mode.set", json!({"mode": "SCULPT"}));
	tokio::pin!(command);
	assert!(
		command.as_mut().now_or_never().is_none(),
		"the command waits for its answer"
	);

	let sent = fake.recv().await;
	assert_eq!(sent["type"], "command");
	assert_eq!(sent["op"], "mode.set");
	assert_eq!(sent["params"], json!({"mode": "SCULPT"}));
	fake.send(json!({"type": "result", "id": sent["id"], "op": "mode.set", "status": "ok", "code": 200, "result": {"mode": "SCULPT"}}));
	fake.send(json!({"type": "changes", "seq": 2, "values": {"mode": "SCULPT"}}));

	let Event::Changes(changes) = next_event(&mut events).await else {
		panic!("changes expected")
	};
	assert_eq!(changes["mode"], "SCULPT");
	let reply = command
		.now_or_never()
		.expect("answer already there when changes arrives");
	assert_eq!(
		reply,
		Reply {
			ok: true,
			code: 200,
			result: Some(json!({"mode": "SCULPT"})),
			error: None
		}
	);
	fake.stop();
}

#[tokio::test]
async fn error_with_id_returned_to_the_command() {
	let mut fake = FakeBridge::start(0).await;
	let bridge = Bridge::spawn(options(fake.url()));
	let mut events = bridge.subscribe();
	assert!(matches!(next_event(&mut events).await, Event::Connected { .. }));

	let command = tokio::spawn({
		let bridge = bridge.clone();
		async move { bridge.command("unknown", Value::Null).await }
	});
	let sent = fake.recv().await;
	assert_eq!(sent["params"], json!({}), "missing params: empty object");
	fake.send(json!({"type": "error", "id": sent["id"], "error": "unknown op"}));
	let reply = command.await.unwrap();
	assert!(!reply.ok);
	assert_eq!(reply.code, 400);
	assert_eq!(reply.error.as_deref(), Some("unknown op"));
	fake.stop();
}

#[tokio::test]
async fn command_without_answer_times_out() {
	let mut fake = FakeBridge::start(0).await;
	let bridge = Bridge::spawn(options(fake.url()));
	let mut events = bridge.subscribe();
	assert!(matches!(next_event(&mut events).await, Event::Connected { .. }));

	let reply = bridge.command("mode.set", json!({"mode": "EDIT"})).await;
	assert_eq!(fake.recv().await["op"], "mode.set");
	assert_eq!((reply.ok, reply.code), (false, 0));
	assert_eq!(reply.error.as_deref(), Some("no answer from the bridge"));
	fake.stop();
}

#[tokio::test]
async fn command_without_bridge_refused_right_away() {
	let port = TcpListener::bind("127.0.0.1:0")
		.await
		.unwrap()
		.local_addr()
		.unwrap()
		.port();
	let bridge = Bridge::spawn(options(format!("ws://127.0.0.1:{port}")));
	let started = std::time::Instant::now();
	let reply = bridge.command("mode.set", json!({"mode": "EDIT"})).await;
	assert_eq!(reply.error.as_deref(), Some("not connected to Blender"));
	assert!(started.elapsed() < Duration::from_millis(300));
}

#[tokio::test]
async fn reconnect_and_resend_watch() {
	let mut fake = FakeBridge::start(0).await;
	let bridge = Bridge::spawn(options(fake.url()));
	let mut events = bridge.subscribe();
	bridge.watch(["mode"]);
	answer_watch(&mut fake, json!({"mode": "OBJECT"})).await;
	assert!(matches!(next_event(&mut events).await, Event::Connected { .. }));
	assert!(matches!(next_event(&mut events).await, Event::State(_)));

	// The bridge goes down then comes back on the same port (Blender restarted).
	let port = fake.port;
	fake.stop();
	assert_eq!(next_event(&mut events).await, Event::Disconnected);
	assert!(bridge.values().is_empty(), "no values without a bridge");
	// List change during the outage: that one is sent on reconnection.
	bridge.watch(["mode", "tool_settings.sculpt.brush.size"]);
	tokio::time::sleep(Duration::from_millis(150)).await;

	let mut fake = FakeBridge::start(port).await;
	let watch = answer_watch(
		&mut fake,
		json!({"mode": "EDIT", "tool_settings.sculpt.brush.size": 48}),
	)
	.await;
	assert_eq!(watch["paths"], json!(["mode", "tool_settings.sculpt.brush.size"]));
	assert!(matches!(next_event(&mut events).await, Event::Connected { .. }));
	let Event::State(values) = next_event(&mut events).await else {
		panic!("state expected")
	};
	assert_eq!(values["tool_settings.sculpt.brush.size"], 48);
	fake.stop();
}

#[tokio::test]
async fn identical_watch_not_resent() {
	let mut fake = FakeBridge::start(0).await;
	let bridge = Bridge::spawn(options(fake.url()));
	bridge.watch(["mode"]);
	answer_watch(&mut fake, json!({"mode": "OBJECT"})).await;
	bridge.watch(["mode"]);
	let _command = tokio::spawn({
		let bridge = bridge.clone();
		async move { bridge.command("mode.toggle", Value::Null).await }
	});
	assert_eq!(
		fake.recv().await["type"],
		"command",
		"the second identical watch is not sent"
	);
	fake.stop();
}

#[tokio::test]
async fn changing_address_reconnects_without_restart() {
	let mut first = FakeBridge::start(0).await;
	let bridge = Bridge::spawn(options(first.url()));
	let mut events = bridge.subscribe();
	bridge.watch(["mode"]);
	answer_watch(&mut first, json!({"mode": "OBJECT"})).await;
	assert!(matches!(next_event(&mut events).await, Event::Connected { .. }));
	assert!(matches!(next_event(&mut events).await, Event::State(_)));

	// Second bridge (another Blender): the connection moves to it, watch included.
	let mut second = FakeBridge::start(0).await;
	bridge.set_url(second.url());
	assert_eq!(next_event(&mut events).await, Event::Disconnected);
	let watch = answer_watch(&mut second, json!({"mode": "SCULPT"})).await;
	assert_eq!(watch["paths"], json!(["mode"]));
	assert!(matches!(next_event(&mut events).await, Event::Connected { .. }));
	let Event::State(values) = next_event(&mut events).await else {
		panic!("state expected")
	};
	assert_eq!(values["mode"], "SCULPT");
	second.stop();
	first.stop();
}

#[tokio::test]
async fn changing_address_while_offline_tries_right_away() {
	let port = TcpListener::bind("127.0.0.1:0")
		.await
		.unwrap()
		.local_addr()
		.unwrap()
		.port();
	let mut opts = options(format!("ws://127.0.0.1:{port}"));
	opts.retry_min = Duration::from_secs(30);
	opts.retry_max = Duration::from_secs(30);
	let bridge = Bridge::spawn(opts);
	let mut events = bridge.subscribe();
	bridge.watch(["mode"]);
	tokio::time::sleep(Duration::from_millis(100)).await;
	// Without `set_url`, the next attempt would be in 30 s.
	let mut fake = FakeBridge::start(0).await;
	bridge.set_url(fake.url());
	answer_watch(&mut fake, json!({"mode": "OBJECT"})).await;
	assert!(matches!(next_event(&mut events).await, Event::Connected { .. }));
	fake.stop();
}

#[tokio::test]
async fn deck_add_received_then_acknowledged() {
	let mut fake = FakeBridge::start(0).await;
	let bridge = Bridge::spawn(options(fake.url()));
	let mut events = bridge.subscribe();
	bridge.watch(["mode"]);
	answer_watch(&mut fake, json!({"mode": "OBJECT"})).await;
	assert!(matches!(next_event(&mut events).await, Event::Connected { .. }));
	assert!(matches!(next_event(&mut events).await, Event::State(_)));

	bridge.send(json!({"type": "deck_slots", "id": "slots", "slots": [{"id": "k1", "free": true}]}));
	assert_eq!(fake.recv().await["type"], "deck_slots");

	fake.send(
		json!({"type": "deck_add", "id": "d1", "slot": null, "kind": "operator", "label": "Bevel",
		"payload": {"idname": "mesh.bevel"}}),
	);
	let Event::DeckAdd { id, slot, item } = next_event(&mut events).await else {
		panic!("deck_add expected")
	};
	assert_eq!((id.clone(), slot), (json!("d1"), None));
	assert_eq!(item["payload"]["idname"], "mesh.bevel");
	bridge.reply(id, Ok(json!({"slot": "k1"})));
	assert_eq!(
		fake.recv().await,
		json!({"type": "result", "id": "d1", "status": "ok", "code": 200, "result": {"slot": "k1"}})
	);
	bridge.reply(json!("d2"), Err((409, "full".into())));
	assert_eq!(fake.recv().await["code"], 409);
	fake.stop();
}
