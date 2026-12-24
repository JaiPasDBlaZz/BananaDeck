# The BananaDeck add-on for Blender

The add-on named **BananaDeck** in Blender is
[BlueBerry](https://github.com/JaiPasDBlaZz/BlueBerry), the bridge that lets a program read and
drive Blender, with everything the plugin needs on the Blender side added to it: the plugin
itself, its installer, the “Add to deck” menus and the tools for profiles and pages. This page
describes what it adds, for those who use it and for those who change it. Its code is in
[`addon/`](../addon) of this repository.

Install BananaDeck or BlueBerry, not both. If both are enabled, BananaDeck runs and BlueBerry
stands down: its preferences say so. Neither ever disables the other.

## Installation

1. Install the app that drives the Stream Deck: the **Elgato Stream Deck** app 6.6 or later
   (Windows, macOS) or **OpenDeck** (Linux, see [Linux](#linux)).
2. Drag `BananaDeck-addon.zip` into the Blender window and confirm.
3. Open **Edit ▸ Preferences ▸ Add-ons ▸ BananaDeck** and click **Install everything**. A window
   lists what will be done on your computer before you confirm.

With the Elgato app, its own window then asks you to confirm the plugin. With OpenDeck, the plugin
and the pages are copied for you.

The Stream Deck then changes page with the mode (Object, Edit, Sculpt…) and with the editor under
the mouse (Shader Editor, Timeline, Graph Editor…). Pages, keys and settings are described in the
[BananaDeck user guide](https://github.com/JaiPasDBlaZz/BananaDeck/blob/main/docs/USER_GUIDE.md).

The installer never runs anything that needs administrator rights, and never overwrites a page you
already have. When something is missing, it shows the link or the command to run. To leave a Stream
Deck alone (OpenDeck), uncheck it under **Blender pages on** before installing.

The plugin is embedded in the add-on for Windows, macOS and Linux. Under **Advanced**,
**Build from source** compiles it on your computer instead (for developers; installs Rust with
rustup if it is missing). Set **Plugin sources** to a local clone of BananaDeck: downloading the
plugin or its sources from GitHub only works once that repository is public and has a release.

After an update of the add-on, the preferences say when it brings a newer Stream Deck plugin than
the one installed: **Update the Stream Deck plugin** installs it.

## Add to deck

Right-click a tool, an operator, a property, a menu
button, a brush, a material, an object or a node group, then **Add to deck** puts it on a **Slot** key
of your Stream Deck. It also works in the Asset Browser. With several Stream Decks, the menu groups the
Slots by deck.

## Profiles and pages

In the preferences of the add-on:

- The **first installation assistant** opens by itself the first time the add-on runs on a
  computer, never after an update (a marker is kept in Blender's configuration folder,
  `bananadeck/first-install.json`). It is shown in the Preferences window, in place of the
  settings of the add-on: Hello, the Stream Decks, the pages of each one, then the installation,
  shown while it runs; the window closes by itself at the end. With the Elgato app the Stream
  Decks are only known once the plugin runs, so they are chosen right after the installation.
  `BANANADECK_NO_FIRST_RUN=1` in the environment turns it off.
- **Choose decks and pages** is an assistant in three steps: the Stream Decks that get the Blender
  pages, the pages of each one, a summary. **Install everything** opens it first (OpenDeck). The pages
  of each deck are listed under it: take one away, or change the modes and editors that show it. In a
  mode or an editor whose page is left out, the deck keeps the page it shows. **Pages follow** chooses
  what changes the page: the modes only, or the modes and the editor under the mouse. With OpenDeck
  only the chosen pages are copied, and a page taken away is moved to `bananadeck-replaced-<date>/`
  when OpenDeck is closed. In the Elgato app the profile keeps every page, only the chosen ones are shown;
  the app must be open, with the plugin installed.
- **Export** saves a profile as it is now, with your keys, settings and icons, in a
  `.streamDeckProfile` file: from OpenDeck to the Elgato app, or from the Elgato app to OpenDeck.
  With OpenDeck, **Export an OpenDeck profile for OpenDeck** saves it as a `.zip` of its pages
  instead, for another computer with OpenDeck: the keys of every plugin stay, also those that
  only exist in OpenDeck.
- **Install** opens such a file on the other computer. Choose the pages you want, in a new profile or
  in the existing one (OpenDeck), whose replaced pages are kept in `bananadeck-replaced-<date>/`.
- **New page** (OpenDeck) adds a page and connects it to the modes and editors you choose: it is shown
  each time you use them.

## Sharing pages with other people

- **Share pages with the community** makes a file of the pages you choose, with a name, your name
  and a description. **Format** chooses the file: a `.streamDeckProfile` like the one **Export**
  makes, or a `.zip` of OpenDeck pages. Both are shared under the CC BY 4.0 license, and the
  add-on installs both in either app. The Python files run by your **Run custom script** keys go in the file, so
  everyone can read them. The paths of your computer do not: the window tells you if a key still
  holds one, or uses an asset of your own library.
- **Install pages someone shared** opens such a file. You see who made the pages, with which
  Blender, and what the keys of each page do, then choose the pages and where they go, as for
  **Install**. Nothing replaces a page of yours unless you ask for it.
  Both buttons also open a `.zip` of pages made for OpenDeck, such as the OpenDeck download of
  the website, for one page or a whole profile, whichever app you use.

**Scripts.** A script can do anything on your computer. When the chosen pages run scripts, the
window shows a warning and the first lines of each one, and **Read the scripts in the Text Editor**
puts their full code in Blender to read. They are installed only if you check **I have read these
scripts: install them**; otherwise the pages are installed without the keys that run a script. An
installed script goes to a `shared` folder next to your own scripts, never over a file, and runs
only when you press its key.

Send the file on the [BananaDeck Discord](https://discord.gg/JpmWuTXefY) to propose it to everyone.

Install the plugins used by your keys on the other computer first. Keys that only exist on one side
(folders and multi-actions of the Elgato app, OpenDeck's Run Command…) are left out and listed; the
Hotkeys of the Elgato app become Shortcut keys. In the Elgato app, a plugin can only switch the
pages of its own profiles: with **Follow the Blender mode**, the plugin puts your pages in one of them
(“My Blender 1 XL”…), which the app asks you to install. With OpenDeck, the same option puts them in
the “Blender” profile, in place of the pages with the same numbers, which are kept in a backup
folder: close OpenDeck first. Unchecked, you get an ordinary profile, which does not follow the mode.

## Linux

**Stream Deck.** Elgato has no Linux app; [OpenDeck](https://github.com/nekename/OpenDeck) replaces
it. Its packages set the **udev** rules that give access to the device. **Install everything** saves
a copy of your OpenDeck profiles in `bananadeck-backups/` in the OpenDeck folder, copies the plugin
to `~/.config/opendeck/plugins/` (or the folder of the OpenDeck Flatpak), then asks OpenDeck to load
it. If OpenDeck does not show it, restart OpenDeck.

To update, run the installation again **without removing the plugin first**: removing a plugin in
OpenDeck erases its keys from your pages.

Keys that press real keyboard keys depend on your desktop: tested on KDE Plasma (Wayland) and
Sway, should work on GNOME, Xfce, Cinnamon, MATE and Hyprland. See
[Linux desktops](https://github.com/JaiPasDBlaZz/BananaDeck#linux-desktops).

**Blender from Flathub (Flatpak) does not find OpenDeck.** Flatpak keeps Blender away from OpenDeck's
folder, so **Install everything** says that OpenDeck is missing. Either use Blender from
[blender.org](https://www.blender.org/download/) or from your distribution, or
[copy the plugin by hand](https://github.com/JaiPasDBlaZz/BananaDeck#blender-from-flathub-flatpak).

**Where Blender keeps its add-ons** (`<version>`: `5.3`…):

| Blender | Extensions | Classic add-ons |
|---|---|---|
| Distribution package, official archive | `~/.config/blender/<version>/extensions/user_default/` | `~/.config/blender/<version>/scripts/addons/` |
| Flatpak (`org.blender.Blender`) | `~/.var/app/org.blender.Blender/config/blender/<version>/extensions/user_default/` | `~/.var/app/org.blender.Blender/config/blender/<version>/scripts/addons/` |

## How it is made

The add-on is made of two repositories:

- **the bridge**: the `blueberry/` package of BlueBerry, taken as it is. Nothing of it is copied
  or changed here;
- **what this repository adds**, in `addon/`: `integration/`, which becomes the `integration`
  sub-package of the bridge, and `blender_manifest.toml`, the manifest of the add-on (its id
  `bananadeck`, its name, its permissions).

The bridge loads that sub-package by itself when it is there, and calls five functions of
`addon/integration/__init__.py`: the preferences, the classes, `connect` (the messages of the
plugin, added to the server), `register` and `unregister`. What `integration/` may import from the
bridge is a short list kept stable there: see
[Integration](https://github.com/JaiPasDBlaZz/BlueBerry/blob/main/docs/ARCHITECTURE.md#integration)
in the architecture of BlueBerry. Imports of the bridge are relative (`from ..core import …`):
installed, the package is called `bl_ext.<repository>.bananadeck`.

| Path | Role |
|---|---|
| `addon/blender_manifest.toml` | manifest of the add-on; holds its version |
| `addon/integration/__init__.py` | the whole interface the bridge sees |
| `addon/integration/plugin_link.py`, `deck.py` | messages exchanged with the plugin, on the server of the bridge |
| `addon/integration/installer/` | **Install everything**: the plan (`plan.py`), its execution (`run.py`), its window (`ui.py`) |
| `addon/integration/first_install_ui.py`, `first_run.py` | first installation assistant |
| `addon/integration/deck_add.py`, `deck_capture.py` | “Add to deck” menus, and what a right-click sends |
| `addon/integration/deck_pages.py`, `pages.py` and their `_ui.py` | choice of the decks and pages, new pages |
| `addon/integration/profiles.py`, `opendeck.py`, `share.py` | profiles: export, install, shared pages |
| `addon/integration/updates.py`, `updates_ui.py` | **Get updates from Blender** |
| `addon/integration/preferences.py` | preferences of the add-on: those of the bridge, and these |
| `addon/tests/` | tests of all the above, without Blender |
| `scripts/build_addon.py` | assembles and builds the add-on |
| `scripts/smoke_addon.py` | checks run inside a real Blender, add-on installed |

### Working on it

Clone BlueBerry next to this repository (`../BlueBerry`), or set `BLUEBERRY` to its folder. Then:

```bash
python -m pip install pytest ruff fake-bpy-module numpy
python -m ruff check addon scripts
python -m pytest -q
```

The tests put `addon/integration/` in the bridge of that clone, as the build does. They need no
Blender. A change to the bridge that breaks them is seen in both repositories: the CI of BlueBerry
runs these tests too, before a release.

To run the add-on from the sources in Blender, without building it:

```bash
python3 scripts/build_addon.py --dev ~/blender-dev
```

It makes `~/blender-dev/bananadeck`, a folder of links to the sources of both repositories, laid
out like the add-on. In Blender, **Preferences ▸ Get Extensions ▸ Repositories ▸ + ▸ Add Local
Repository**, with `~/blender-dev` as its custom directory, then enable BananaDeck. An edit in
either repository is live after Blender restarts, or after the add-on is disabled and enabled.
The plugin package is not in that folder: **Install everything** then downloads it, or builds it
from **Plugin sources**.

### Building it

```bash
python3 scripts/build_addon.py --plugin-package path/to/jaipasdblazz.banana-deck.streamDeckPlugin
python3 ../BlueBerry/tools/smoke_test.py dist/BananaDeck-addon-*.zip --check scripts/smoke_addon.py
```

The first line writes `dist/BananaDeck-addon-<version>.zip`; without `--plugin-package`, it looks
for the package in `dist/` of this repository (download it from the
[latest release](https://github.com/JaiPasDBlaZz/BananaDeck/releases/latest)). It refuses a
BlueBerry or a plugin package of another version than the add-on, and checks that the bridge
inside the `.zip` file is the one of BlueBerry, file for file. The second line installs the file
in a throwaway Blender profile, starts it and checks it: your own Blender is not touched. See
[CONTRIBUTING.md](../CONTRIBUTING.md#ci-and-releases).

### Versions

**The installer never goes back to an older version** (`is_update` in
`addon/integration/installer/plan.py`):

- versions are ordered like semver: `0.10.0` is newer than `0.9.0`, `0.2.0-beta.1` is older than
  `0.2.0`, and `0.1.0.0` equals `0.1.0`;
- an installed plugin that is the same or newer is up to date, and kept. This also holds for a
  downloaded release, whose version is only known after the download;
- a package whose version cannot be read never replaces an installed plugin;
- “Build from source” installs the same version again, but refuses older sources.

So a bad release is fixed by publishing a higher number, not by putting the previous one back.

## Messages between Blender and the plugin

The plugin is a client of the bridge like any other: it watches data paths and sends commands
([API of BlueBerry](https://github.com/JaiPasDBlaZz/BlueBerry/blob/main/docs/API.md)). The add-on
adds four message types to the server of the bridge, for what Blender asks the plugin. They use
the envelope of the bridge (`status`, `code`, `result` or `error`). BlueBerry alone does not know
them: it answers an `error` message, and the plugin goes on without them.

| `type` | Direction | Fields |
|---|---|---|
| `deck_slots` | plugin → Blender | `id`, `slots` |
| `deck_add` | Blender → plugin | `id`, `slot`, `kind`, `label`, `icon`?, `payload` |
| `profile_install` | Blender → plugin | `id`, `file`, `pages` |
| `plugin_settings` | Blender → plugin | `id`, `set`? |

Kinds of “Add to deck” content: `operator`, `tool`, `brush_asset`, `property`, `menu`,
`material`, `object`, `node_group`.

### Add to deck

Blender pushes an action to a "Slot" key of the Stream Deck plugin (the Elgato
app does not let a plugin create a key: slots are placed once, and
Blender fills them).

**The plugin announces its slots** whenever they change (and on connection):

```json
{ "type": "deck_slots", "id": 3, "slots": [
  { "id": "ctx-1", "free": false, "label": "Bevel", "page": 1 },
  { "id": "ctx-2", "free": true, "deck": "Stream Deck XL" }
] }
```

`id`: stable identifier of the key on the plugin side; `free` required; `label`, `page` and
`deck` optional (≤ 200 slots). `deck` is the name of the slot's Stream Deck, sent only when several
are connected: Blender then groups the slots by deck. Reply `result` (`op: "deck_slots"`), `400` if
the list is invalid. Blender uses it for its "Add to deck ▸ Next free / slot X" submenu. On
disconnection, the client's slots disappear.

**Blender sends the content** to the plugin that owns the target (the named slot, otherwise the
most recent one that has a free slot):

```json
{ "type": "deck_add", "id": "d4", "slot": null, "kind": "operator", "label": "Bevel",
  "icon": "bevel", "payload": { "idname": "mesh.bevel", "args": { "segments": 3 } } }
```

| `kind` | `payload` |
|--------|-----------|
| `operator` | `idname`, `args`? (operator arguments) |
| `tool` | `idname` (`builtin.move`) |
| `brush_asset` | `asset_library_type`, `asset_library_identifier`, `relative_asset_identifier`, `name`?, `mode`? (as in `/brushes`), `preview`? (PNG data URL, added by Blender's menus) |
| `property` | `path` (bpy path, as in `watch`), `value`? (without a value: toggles a boolean) |
| `menu` | `idname` (`VIEW3D_MT_add`, opened by `wm.call_menu`) |
| `material`, `object`, `node_group` | `asset_library_type`, `asset_library_identifier`, `relative_asset_identifier`, `name`?: parameters of [`material.apply`, `object.add`, `node_group.add`](COMMANDS.md#materialapply) |

`slot: null` = next free. `label` is at most 64 characters long. The plugin **acknowledges** with a
`result` of the same `id`: `{ "type": "result", "id": "d4", "status": "ok", "code": 200, "result": { "slot": "ctx-2" } }`.

On the Blender side, the `bcb.deck_add` operator (`kind`, `label`, `icon`, `payload` as JSON,
`slot`) sends and waits for the acknowledgement (3 s); it reports clearly, without an exception:
`503` no plugin connected, `409` no free slot, `404` unknown slot,
`504` no reply.

### Profiles in the Elgato app

The Elgato app only lets a plugin switch the pages of its own profiles. To follow the Blender mode with
other pages, Blender sends the plugin a `.streamDeckProfile` file of the same computer and the numbers
of the pages to take from it:

```json
{ "type": "profile_install", "id": "d5", "file": "C:\\Users\\me\\Blender.streamDeckProfile", "pages": [0, 2] }
```

The plugin writes them in a profile of its own, its pages keeping the other numbers, shows it, and
acknowledges with `result: { "profile": "My Blender 1 XL", "pages": 2, "used_before": false }`
(`500` and `error` if it cannot). With OpenDeck, the add-on installs the pages itself.

### Decks and pages chosen in Blender

The add-on reads and changes the plugin's settings, to choose the Stream Decks that get the Blender
pages and the pages each one gets:

```json
{ "type": "plugin_settings", "id": "d6", "set": { "decks_off": [], "pages_off": { "<deck id>": [9, 10, 11] } } }
```

Without `set`, nothing changes. The plugin answers with its state:
`result: { "host": "elgato", "decks": [{ "id": "…", "name": "Stream Deck XL", "model": "XL", "on": true }], "globals": { … } }`.
A page in `pages_off` is never created nor shown on that deck: it keeps the page it shows.

### Right-click menus

**Right-click on a Blender button** (`UI_MT_button_context_menu`, the menu that holds "Add to Quick
Favorites"): "Add to deck ▸" sends what the button does.

| Button | Sent as |
|---|---|
| Toolbar tool (`wm.tool_set_by_id`) | `tool` |
| `wm.call_menu`, `wm.call_menu_pie` | `menu` |
| Asset Shelf brush (`brush.asset_activate`) | `brush_asset` |
| Node group of an Add menu (`node.add_group_asset`, `object.modifier_add_node_group`) | `node_group` |
| Name of a material, object or node group, or field that links to one | `material`, `object`, `node_group` (data-block of the open file) |
| Other operator | `operator`, with the properties set on the button |
| Property | `property`; a checkbox becomes a toggle |

The path of a property is relative to the context when possible (`space_data.…`, `tool_settings.…`,
`active_object.…`), otherwise it starts with `bpy.data`. A property that cannot be sent (read only,
link to a data-block…) shows the reason in the menu.

Blender does not tell which menu a menu button opens. On such a button, "Add a menu to the deck ▸"
lists the menus of the editor's header and their submenus, and "Search for a menu…" lists all menus.

**Right-click on an Asset Shelf brush** (`VIEW3D_MT_brush_context_menu`): "Add to deck ▸" sends the
active brush, which the right-click has just activated, as `brush_asset`.

**Right-click in the Asset Browser** (`ASSETBROWSER_MT_context_menu`): "Add to deck ▸" sends the active
asset if it is a material, an object, a node group or a brush. Nothing is shown for the other types
(worlds, collections, poses…), for an online asset and for a Geometry Nodes group that is
only a tool.

