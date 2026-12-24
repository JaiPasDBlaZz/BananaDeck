# SPDX-FileCopyrightText: 2026 jaipasdblazz
# SPDX-License-Identifier: GPL-3.0-or-later
"""The messages exchanged with the Stream Deck plugin, on the server of the bridge.
NEVER imports bpy.

The bridge knows `watch` and `command`. This adds, through `transport.handle` and
`transport.request` (see `transport/server.py` in BlueBerry), the messages described in
`deck.py`: `deck_slots` (the plugin announces its slots), then `deck_add`, `profile_install`
and `plugin_settings` (asked to the plugin, which acknowledges).

Threads: the plugin's messages arrive on the server thread, the questions come from Blender's
main thread. What the main thread reads (`deck_slots`, `plugin_connected`) is replaced as a
whole on the server thread, never changed in place.
"""

from __future__ import annotations

import time
from collections.abc import Callable
from typing import Any

from . import deck

# What the bridge says about any client, said about the plugin.
_PLUGIN_WORDS = {
    "the client did not reply": "the Stream Deck plugin did not reply",
    "client disconnected": "Stream Deck plugin disconnected",
}


def _error(code: int, message: str) -> dict[str, Any]:
    return {"status": "error", "code": code, "error": message}


class PluginLink:
    """What Blender asks the plugin connected to one server of the bridge."""

    def __init__(self, transport: Any) -> None:  # noqa: ANN401 - WebSocketTransport
        self._transport = transport
        # Server thread only: client -> (announcement time, slots).
        self._clients: dict[Any, tuple[float, list[dict[str, Any]]]] = {}
        self._slots: tuple[dict[str, Any], ...] = ()
        self._connected = False
        transport.handle("deck_slots", self._on_slots, on_disconnect=self._on_gone)

    @property
    def transport(self) -> Any:  # noqa: ANN401 - WebSocketTransport
        return self._transport

    @property
    def is_active(self) -> bool:
        return bool(self._transport.is_active)

    @property
    def deck_slots(self) -> tuple[dict[str, Any], ...]:
        """“Add to deck” slots announced by the plugins (main thread)."""
        return self._slots

    @property
    def plugin_connected(self) -> bool:
        """A Stream Deck plugin announced itself (main thread)."""
        return self._connected

    def deck_add(
        self, item: dict[str, Any], slot: str | None = None, timeout: float = 3.0
    ) -> dict[str, Any]:
        """Send a `deck_add` to the plugin and wait for its acknowledgement. THREAD: main.

        Blocks at most `timeout` s (the server loop runs on its own thread).
        Returns the plugin's `result` envelope, or an error (503 without a plugin, 409 without
        a free slot, 404 unknown slot, 504 without a reply).
        """

        def pick() -> tuple[Any, dict[str, Any]]:
            announced = self._announced()
            client, problem = deck.pick_client(announced, slot)
            code = 503 if not announced else 404 if slot else 409
            return client, _error(code, problem or "")

        return self._ask("deck_add", pick, {"slot": slot, **item}, timeout)

    def profile_install(
        self, file: str, pages: list[int], timeout: float = 10.0
    ) -> dict[str, Any]:
        """Ask the plugin to show the pages `pages` of a profile in the Elgato app, and wait for
        its acknowledgement. THREAD: main, like `deck_add`."""
        return self._ask(
            "profile_install", self._latest, {"file": file, "pages": pages}, timeout
        )

    def plugin_settings(
        self, changes: dict[str, Any] | None = None, timeout: float = 3.0
    ) -> dict[str, Any]:
        """Ask the plugin for its settings and its connected Stream Decks, after changing the
        settings `changes`. THREAD: main, like `deck_add`."""
        fields = {} if changes is None else {"set": changes}
        return self._ask("plugin_settings", self._latest, fields, timeout)

    # --- main thread -------------------------------------------------------

    def _ask(
        self,
        op: str,
        pick: Callable[[], tuple[Any, dict[str, Any]]],
        fields: dict[str, Any],
        timeout: float,
    ) -> dict[str, Any]:
        reply: dict[str, Any] = self._transport.request(op, pick, fields, timeout)
        words = _PLUGIN_WORDS.get(str(reply.get("error")))
        return {**reply, "error": words} if words else reply

    # --- server thread -----------------------------------------------------

    def _announced(self) -> list[tuple[Any, list[dict[str, Any]]]]:
        """(client, slots) of the plugins that announced their slots, most recent first."""
        clients = sorted(self._clients.items(), key=lambda item: item[1][0], reverse=True)
        return [(client, slots) for client, (_at, slots) in clients]

    def _latest(self) -> tuple[Any, dict[str, Any]]:
        announced = self._announced()
        missing = _error(503, "no Stream Deck plugin connected")
        return (announced[0][0] if announced else None), missing

    def _on_slots(self, client: Any, message: dict[str, Any]) -> dict[str, Any]:  # noqa: ANN401
        slots = deck.parse_slots(message.get("slots"))
        if slots is None:
            return _error(400, f"slots: list of ≤ {deck.MAX_SLOTS} {{id, free}}")
        self._clients[client] = (time.monotonic(), slots)
        self._publish()
        return {"status": "ok", "code": 200, "result": {"slots": len(slots)}}

    def _on_gone(self, client: Any) -> None:  # noqa: ANN401
        if self._clients.pop(client, None) is not None:
            self._publish()

    def _publish(self) -> None:
        announced = self._announced()
        self._slots = deck.all_slots(announced)
        self._connected = bool(announced)


_link: PluginLink | None = None


def connect(transport: Any) -> None:  # noqa: ANN401 - WebSocketTransport
    """A new server of the bridge, not started yet: it will take the plugin's messages."""
    global _link

    _link = PluginLink(transport)


def current() -> PluginLink | None:
    """The link on the running server of the bridge, None while the bridge is stopped."""
    from .. import server

    link = _link
    return link if link is not None and link.transport is server() else None
