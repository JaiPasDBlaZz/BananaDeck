//! Client of the bridge's WebSocket protocol (BlueBerry, docs/API.md,
//! “WebSocket protocol”).
//!
//! A background task owns the socket. It:
//! - connects to `<url>/` and reconnects with a backoff;
//! - watches the wanted path list (`watch`), sent again on every reconnection;
//! - keeps the path → value table up to date (full `state`, then `changes`);
//! - sends commands and returns each `result` to its caller, by `id`.
//!
//! Guaranteed order: the server sends a command's `result` before the `changes` it
//! causes, and the task handles them in order. The caller therefore gets the answer
//! before the matching [`Event::Changes`] event.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Map, Value, json};
use tokio::sync::{broadcast, mpsc, oneshot};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

/// Watched values, by bpy path (`null` if the path cannot be resolved).
pub type Values = HashMap<String, Value>;

/// Server limits (core/paths.py in the bridge).
pub const MAX_WATCH_PATHS: usize = 256;
pub const MAX_PATH_LENGTH: usize = 512;

/// Op that runs a Python file (`actions::script`).
pub const SCRIPT_OP: &str = "script.run";
/// Ops that run as long as they need to (render, remesh, script…): the bridge answers 503
/// within 5 s if they could not start, otherwise when they end. A lost connection still
/// ends the wait.
const LONG_OPS: &[&str] = &[SCRIPT_OP, "operator.run", "menu.call", "keymap.run"];
const LONG_TIMEOUT: Duration = Duration::from_secs(3600);

#[derive(Clone, Debug)]
pub struct Options {
	/// Bridge address (e.g. `ws://127.0.0.1:17112`).
	pub url: String,
	/// Timeout for the `result` of a short command (`LONG_OPS` have their own). The bridge
	/// answers 503 within 5 s if the command could not run.
	pub timeout: Duration,
	pub retry_min: Duration,
	pub retry_max: Duration,
}

impl Options {
	pub fn new(url: impl Into<String>) -> Self {
		Self {
			url: url.into(),
			timeout: Duration::from_secs(6),
			retry_min: Duration::from_millis(500),
			retry_max: Duration::from_secs(5),
		}
	}
}

/// What the task announces to subscribers.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
	/// Connection open and `welcome` received (`server`: name and protocol version).
	Connected { server: String },
	/// Connection lost: known values are cleared.
	Disconnected,
	/// Full state after a `watch`: replaces all values.
	State(Values),
	/// Only the paths that changed.
	Changes(Values),
	/// “Add to deck”: Blender pushes a content (`kind`, `label`, `icon`,
	/// `payload`) to the `slot` location (or the next free one). The plugin answers with
	/// `Bridge::reply` using the same `id`.
	DeckAdd {
		id: Value,
		slot: Option<String>,
		item: Value,
	},
	/// Blender asks to show the pages `pages` of the profile `file` (Elgato app). Answered
	/// like a `DeckAdd`.
	ProfileInstall { id: Value, file: String, pages: Vec<u32> },
	/// The add-on reads the global settings, and changes the fields of `set`.
	PluginSettings { id: Value, set: Option<Map<String, Value>> },
}

/// Answer to a command (same envelope as `POST /command`).
#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
	pub ok: bool,
	/// HTTP code of the result; 0 if no answer (not connected, timeout).
	pub code: u16,
	pub result: Option<Value>,
	pub error: Option<String>,
}

impl Reply {
	fn failure(error: &str) -> Self {
		Self {
			ok: false,
			code: 0,
			result: None,
			error: Some(error.to_owned()),
		}
	}
}

enum Request {
	Watch(Vec<String>),
	/// New address: reconnect to it right away.
	Url(String),
	/// Raw message (`deck_add` acknowledgement, `deck_slots`); lost when offline.
	Send(Value),
	Command {
		op: String,
		params: Value,
		reply: oneshot::Sender<Reply>,
	},
}

/// Access to the bridge, cloneable. The background task stops when the last one is dropped.
#[derive(Clone)]
pub struct Bridge {
	requests: mpsc::UnboundedSender<Request>,
	events: broadcast::Sender<Event>,
	values: Arc<Mutex<Values>>,
	timeout: Duration,
}

impl Bridge {
	/// Starts the background task (in the current tokio runtime).
	pub fn spawn(options: Options) -> Self {
		let (requests, rx) = mpsc::unbounded_channel();
		let (events, _) = broadcast::channel(256);
		let values = Arc::new(Mutex::new(Values::new()));
		let bridge = Self {
			requests,
			events: events.clone(),
			values: values.clone(),
			timeout: options.timeout,
		};
		tokio::spawn(Worker::new(options, rx, events, values).run());
		bridge
	}

	pub fn subscribe(&self) -> broadcast::Receiver<Event> {
		self.events.subscribe()
	}

	/// Sends a raw message to the bridge (lost when offline: resend on connection).
	pub fn send(&self, message: Value) {
		let _ = self.requests.send(Request::Send(message));
	}

	/// Acknowledgement of a `deck_add`: `result` envelope.
	pub fn reply(&self, id: Value, result: Result<Value, (u16, String)>) {
		let message = match result {
			Ok(result) => json!({"type": "result", "id": id, "status": "ok", "code": 200, "result": result}),
			Err((code, error)) => json!({"type": "result", "id": id, "status": "error", "code": code, "error": error}),
		};
		self.send(message);
	}

	/// Changes the bridge address: the current connection is closed and the new
	/// address tried right away (#38). No effect if it does not change.
	pub fn set_url(&self, url: impl Into<String>) {
		let _ = self.requests.send(Request::Url(url.into()));
	}

	/// Copy of the known values (after a subscriber lag, for example).
	pub fn values(&self) -> Values {
		self.values.lock().expect("bridge values").clone()
	}

	/// Replaces the watch list. Sent right away if connected, otherwise on connection.
	pub fn watch<I, S>(&self, paths: I)
	where
		I: IntoIterator<Item = S>,
		S: AsRef<str>,
	{
		let _ = self.requests.send(Request::Watch(normalize(paths)));
	}

	/// Sends a command (ops from COMMANDS.md) and waits for its `result`.
	pub async fn command(&self, op: &str, params: Value) -> Reply {
		let (reply, rx) = oneshot::channel();
		let request = Request::Command {
			op: op.to_owned(),
			params,
			reply,
		};
		if self.requests.send(request).is_err() {
			return Reply::failure("bridge stopped");
		}
		let timeout = if LONG_OPS.contains(&op) {
			LONG_TIMEOUT
		} else {
			self.timeout
		};
		match tokio::time::timeout(timeout, rx).await {
			Ok(Ok(reply)) => reply,
			Ok(Err(_)) => Reply::failure("connection closed"),
			Err(_) => Reply::failure("no answer from the bridge"),
		}
	}
}

/// Cleaned paths, without duplicates, in order, within the server limits.
fn normalize<I, S>(paths: I) -> Vec<String>
where
	I: IntoIterator<Item = S>,
	S: AsRef<str>,
{
	let mut out: Vec<String> = Vec::new();
	for path in paths {
		let path = path.as_ref().trim();
		if path.is_empty() || out.iter().any(|p| p == path) {
			continue;
		}
		if path.len() > MAX_PATH_LENGTH {
			log::warn!("path ignored (more than {MAX_PATH_LENGTH} characters): {path:.60}…");
			continue;
		}
		if out.len() == MAX_WATCH_PATHS {
			log::warn!("more than {MAX_WATCH_PATHS} watched paths: the next ones are ignored");
			break;
		}
		out.push(path.to_owned());
	}
	out
}

type ConnectResult = Result<
	(
		tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
		tokio_tungstenite::tungstenite::handshake::client::Response,
	),
	tokio_tungstenite::tungstenite::Error,
>;

struct Worker {
	options: Options,
	requests: mpsc::UnboundedReceiver<Request>,
	events: broadcast::Sender<Event>,
	values: Arc<Mutex<Values>>,
	paths: Vec<String>,
	pending: HashMap<String, oneshot::Sender<Reply>>,
	next_id: u64,
}

/// Outcome of a wait while offline.
enum Flow<T> {
	Go(T),
	/// Address changed: try again right away.
	Moved,
	/// No `Bridge` left: stop.
	Stop,
}

/// End of a connection.
enum End {
	/// Socket closed or in error: reconnect.
	Lost,
	/// Address changed: reconnect right away.
	Moved,
	/// No `Bridge` left: stop.
	Stop,
}

impl Worker {
	fn new(
		options: Options,
		requests: mpsc::UnboundedReceiver<Request>,
		events: broadcast::Sender<Event>,
		values: Arc<Mutex<Values>>,
	) -> Self {
		Self {
			options,
			requests,
			events,
			values,
			paths: Vec::new(),
			pending: HashMap::new(),
			next_id: 1,
		}
	}

	async fn run(mut self) {
		let mut retry = self.options.retry_min;
		loop {
			let url = format!("{}/", self.options.url.trim_end_matches('/'));
			let connection = match self.connect(&url).await {
				Flow::Stop => return,
				Flow::Moved => {
					retry = self.options.retry_min;
					continue;
				}
				Flow::Go(connection) => connection,
			};
			match connection {
				Ok((socket, _)) => {
					retry = self.options.retry_min;
					let end = self.serve(socket).await;
					self.lost();
					match end {
						End::Stop => return,
						End::Moved => continue,
						End::Lost => {}
					}
				}
				Err(error) => log::debug!("bridge unreachable ({url}): {error}"),
			}
			match self.wait(retry).await {
				Flow::Stop => return,
				Flow::Moved => {
					retry = self.options.retry_min;
					continue;
				}
				Flow::Go(()) => {}
			}
			retry = (retry * 2).min(self.options.retry_max);
		}
	}

	/// New address received: `true` if it really changes.
	fn moved(&mut self, url: String) -> bool {
		let url = url.trim().trim_end_matches('/').to_owned();
		if url.is_empty() || url == self.options.url.trim_end_matches('/') {
			return false;
		}
		log::info!("bridge: {url}");
		self.options.url = url;
		true
	}

	/// Connection attempt, handling requests while it lasts: on Windows, a closed port
	/// only answers after about 2 s. `None`: stop.
	async fn connect(&mut self, url: &str) -> Flow<ConnectResult> {
		let connect = connect_async(url.to_owned());
		tokio::pin!(connect);
		loop {
			tokio::select! {
				result = &mut connect => return Flow::Go(result),
				request = self.requests.recv() => match self.offline(request) {
					Flow::Go(()) => {}
					Flow::Stop => return Flow::Stop,
					Flow::Moved => return Flow::Moved,
				},
			}
		}
	}

	/// Waits before reconnecting, handling requests.
	async fn wait(&mut self, delay: Duration) -> Flow<()> {
		let sleep = tokio::time::sleep(delay);
		tokio::pin!(sleep);
		loop {
			tokio::select! {
				() = &mut sleep => return Flow::Go(()),
				request = self.requests.recv() => match self.offline(request) {
					Flow::Go(()) => {}
					other => return other,
				},
			}
		}
	}

	/// Request received while offline: commands are refused right away.
	fn offline(&mut self, request: Option<Request>) -> Flow<()> {
		match request {
			None => return Flow::Stop,
			Some(Request::Watch(paths)) => self.paths = paths,
			Some(Request::Url(url)) => {
				if self.moved(url) {
					return Flow::Moved;
				}
			}
			Some(Request::Send(_)) => {}
			Some(Request::Command { reply, .. }) => {
				let _ = reply.send(Reply::failure("not connected to Blender"));
			}
		}
		Flow::Go(())
	}

	async fn serve<S>(&mut self, socket: S) -> End
	where
		S: StreamExt<Item = Result<Message, tokio_tungstenite::tungstenite::Error>>
			+ SinkExt<Message, Error = tokio_tungstenite::tungstenite::Error>
			+ Unpin,
	{
		let (mut write, mut read) = socket.split();
		if !self.paths.is_empty() {
			let watch = self.watch_message();
			if write.send(watch).await.is_err() {
				return End::Lost;
			}
		}
		loop {
			tokio::select! {
				message = read.next() => match message {
					Some(Ok(Message::Text(text))) => self.receive(&text),
					Some(Ok(Message::Close(_))) | Some(Err(_)) | None => return End::Lost,
					Some(Ok(_)) => {}
				},
				request = self.requests.recv() => {
					let message = match request {
						None => {
							let _ = write.close().await;
							return End::Stop;
						}
						Some(Request::Url(url)) => {
							if self.moved(url) {
								let _ = write.close().await;
								return End::Moved;
							}
							continue;
						}
						Some(Request::Send(message)) => Message::text(message.to_string()),
						Some(Request::Watch(paths)) => {
							if paths == self.paths {
								continue;
							}
							self.paths = paths;
							self.watch_message()
						}
						Some(Request::Command { op, params, reply }) => {
							let id = self.id();
							self.pending.retain(|_, waiting| !waiting.is_closed());
							self.pending.insert(id.clone(), reply);
							let params = if params.is_null() { json!({}) } else { params };
							Message::text(json!({"type": "command", "id": id, "op": op, "params": params}).to_string())
						}
					};
					if write.send(message).await.is_err() {
						return End::Lost;
					}
				}
			}
		}
	}

	fn id(&mut self) -> String {
		let id = format!("r{}", self.next_id);
		self.next_id += 1;
		id
	}

	fn watch_message(&mut self) -> Message {
		let id = self.id();
		Message::text(json!({"type": "watch", "id": id, "paths": self.paths}).to_string())
	}

	fn receive(&mut self, text: &str) {
		let Ok(Value::Object(message)) = serde_json::from_str::<Value>(text) else {
			log::warn!("unreadable message from the bridge: {text:.120}");
			return;
		};
		match message.get("type").and_then(Value::as_str) {
			Some("welcome") => {
				let field = |key| message.get(key).and_then(Value::as_str).unwrap_or("?");
				let server = format!("{} {}", field("server"), field("protocol_version"));
				log::info!("connected to the bridge: {server}");
				let _ = self.events.send(Event::Connected { server });
			}
			Some("result") => self.settle(&message),
			Some("error") => {
				log::warn!("bridge error: {}", message.get("error").unwrap_or(&Value::Null));
				if message.get("id").is_some_and(|id| !id.is_null()) {
					self.settle(&message);
				}
			}
			Some("state") => {
				let values = take_values(&message);
				*self.values.lock().expect("bridge values") = values.clone();
				let _ = self.events.send(Event::State(values));
			}
			Some("changes") => {
				let values = take_values(&message);
				self.values.lock().expect("bridge values").extend(values.clone());
				let _ = self.events.send(Event::Changes(values));
			}
			Some("deck_add") => {
				let id = message.get("id").cloned().unwrap_or(Value::Null);
				let slot = message.get("slot").and_then(Value::as_str).map(String::from);
				let item = json!({
					"kind": message.get("kind"),
					"label": message.get("label"),
					"icon": message.get("icon"),
					"payload": message.get("payload"),
				});
				let _ = self.events.send(Event::DeckAdd { id, slot, item });
			}
			Some("profile_install") => {
				let id = message.get("id").cloned().unwrap_or(Value::Null);
				let file = message
					.get("file")
					.and_then(Value::as_str)
					.unwrap_or_default()
					.to_owned();
				let pages = message.get("pages").and_then(Value::as_array).into_iter().flatten();
				let pages = pages.filter_map(|p| p.as_u64()?.try_into().ok()).collect();
				let _ = self.events.send(Event::ProfileInstall { id, file, pages });
			}
			Some("plugin_settings") => {
				let id = message.get("id").cloned().unwrap_or(Value::Null);
				let set = message.get("set").and_then(Value::as_object).cloned();
				let _ = self.events.send(Event::PluginSettings { id, set });
			}
			_ => log::debug!("bridge message ignored: {text:.120}"),
		}
	}

	/// Returns a `result` (or an `error` with `id`) to the command waiting for it.
	fn settle(&mut self, message: &Map<String, Value>) {
		let id = match message.get("id") {
			Some(Value::String(id)) => id.clone(),
			Some(id) => id.to_string(),
			None => return,
		};
		let Some(waiting) = self.pending.remove(&id) else {
			return; // answer to a `watch`, or command already abandoned
		};
		let error = message.get("error").and_then(Value::as_str).map(str::to_owned);
		let is_error = message.get("type").and_then(Value::as_str) == Some("error");
		let ok = !is_error && message.get("status").and_then(Value::as_str) == Some("ok");
		let default_code = if is_error { 400 } else { 0 };
		let code = message
			.get("code")
			.and_then(Value::as_u64)
			.map_or(default_code, |c| c as u16);
		let _ = waiting.send(Reply {
			ok,
			code,
			result: message.get("result").cloned(),
			error,
		});
	}

	fn lost(&mut self) {
		for (_, waiting) in self.pending.drain() {
			let _ = waiting.send(Reply::failure("connection closed"));
		}
		self.values.lock().expect("bridge values").clear();
		log::info!("bridge connection lost");
		let _ = self.events.send(Event::Disconnected);
	}
}

fn take_values(message: &Map<String, Value>) -> Values {
	match message.get("values") {
		Some(Value::Object(values)) => values.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
		_ => Values::new(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn normalize_cleans_and_dedups() {
		let paths = normalize(["mode", " mode ", "", "area.ui_type", "mode"]);
		assert_eq!(paths, ["mode", "area.ui_type"]);
	}

	#[test]
	fn normalize_respects_limits() {
		let long = "a".repeat(MAX_PATH_LENGTH + 1);
		let many: Vec<String> = (0..300).map(|i| format!("p{i}")).collect();
		assert!(normalize([long]).is_empty());
		assert_eq!(normalize(many).len(), MAX_WATCH_PATHS);
	}
}
