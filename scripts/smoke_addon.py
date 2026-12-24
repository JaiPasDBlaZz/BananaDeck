# SPDX-FileCopyrightText: 2026 jaipasdblazz
# SPDX-License-Identifier: GPL-3.0-or-later
"""What the BananaDeck add-on adds to the bridge, checked inside a real Blender.

    python3 ../BlueBerry/tools/smoke_test.py dist/BananaDeck-addon-<v>.zip \
        --check scripts/smoke_addon.py

Run by `tools/smoke_test.py` of BlueBerry, which installs the .zip file in a throwaway Blender
profile, starts the bridge and checks it, then runs this file while the add-on is enabled. It
gives `MODULE`, the name of the add-on's package, and `addon`, the package.
"""

from __future__ import annotations

import importlib

import bpy

MODULE: str = globals()["MODULE"]  # given by tools/smoke_test.py

assert MODULE.endswith(".bananadeck"), f"not the BananaDeck add-on: {MODULE}"
prefs = bpy.context.preferences.addons[MODULE].preferences
assert hasattr(prefs, "plugin_decks_off"), "preferences without the Stream Deck settings"
assert hasattr(bpy.types, "BCB_OT_full_install"), "installer not registered"
assert hasattr(bpy.types, "BCB_MT_deck_add"), "“Add to deck” menu not registered"

plan = importlib.import_module(f"{MODULE}.integration.installer.plan")
assert plan.read_package(plan.BUNDLED_PACKAGE) is not None, "plugin package not found"

updates = importlib.import_module(f"{MODULE}.integration.updates")
assert updates.manifest_version(updates.ADDON_ROOT), "version of the add-on not read"

link = importlib.import_module(f"{MODULE}.integration.plugin_link").current()
assert link is not None and link.is_active, "the plugin's messages are not on the server"
assert link.deck_slots == () and not link.plugin_connected, "a plugin, in a throwaway Blender?"
assert link.plugin_settings()["code"] == 503, "a question to no plugin must be refused"
print("ADDON OK", flush=True)
