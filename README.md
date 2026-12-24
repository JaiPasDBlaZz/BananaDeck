<p align="center"><img src="assets/share.png" alt="BananaDeck: stop hunting for shortcuts, just create. Your Stream Deck follows you in Blender." width="100%"></p>

# BananaDeck

Stream Deck plugin that follows what you do in **Blender**: change mode or move the mouse to another
editor, and the keys change with you.

This page is for people who want to **build the plugin, read its code or change it**. It is a
native program written in Rust, for the **Elgato Stream Deck app** (Windows, macOS) and
**OpenDeck** (Linux), and a client of
[BlueBerry](https://github.com/JaiPasDBlaZz/BlueBerry), the add-on that lets any program read
and drive Blender over a local WebSocket.

**You only want to use it?** The [website](https://jaipasdblazz.github.io/BananaDeck/) has the
downloads, and the [user guide](docs/USER_GUIDE.md) explains the installation, the pages, the keys
and their settings.

## Contents

- [How it works](#how-it-works)
- [Talking to Blender](#talking-to-blender)
- [Repository layout](#repository-layout)
- [Build and test](#build-and-test)
- [Install your build](#install-your-build)
- [Actions](#actions)
- [Pages and profiles](#pages-and-profiles)
- [Icons and icon packs](#icons-and-icon-packs)
- [Linux desktops](#linux-desktops)
- [Environment variables and logs](#environment-variables-and-logs)
- [Contributing](#contributing)
- [License](#license)

---

## How it works

```
┌────────────────┐  ws://127.0.0.1:17112   ┌──────────────────────────┐  plugin protocol   ┌───────────────┐
│    Blender     │ ── state, changes ────► │  banana-deck (Rust)      │ ── images, titles ►│  Elgato app   │
│  + BlueBerry   │ ◄── watch, commands ─── │  bridge ► store ► hub    │ ◄── key events ─── │  or OpenDeck  │
└────────────────┘                         │          actions, pages  │                    └───────┬───────┘
                                           └────────────▲─────────────┘                            │
                                                        │ sendToPlugin                        Stream Deck
                                               inspectors (HTML, JS)
```

Three programs, two connections:

- **Blender with BlueBerry** runs a local server. The plugin opens one WebSocket to it, says which
  values it wants to follow, and sends commands.
- **The plugin** is one binary, `banana-deck`, started by the host app. It keeps no copy of Blender's
  logic: it draws what Blender says and sends what a key asks.
- **The host app** (Elgato or OpenDeck) owns the device. The plugin talks to it with the Stream Deck
  plugin protocol, through the [`openaction`](https://crates.io/crates/openaction) crate.

Inside the plugin:

| Part | File | Role |
|---|---|---|
| Bridge | `src/bridge.rs` | The WebSocket client. A background task owns the socket, reconnects by itself (every 0.5 s at first, up to 5 s), watches the wanted paths again on each connection, keeps the path → value table, and gives each command its answer. |
| Store | `src/store.rs` | What each visible key watches and shows. Pure code, no network: a change only wakes the keys that watch a changed path, and an image or a title already shown is never sent again. |
| Hub | `src/hub.rs` | The link between the host, the store and the bridge: keeps the watch list up to date and pushes the updates to the host. |
| Actions | `src/actions/` | One file per kind of key: what it watches, what it draws, what a press sends. |
| Pages | `src/pages.rs`, `src/host.rs` | Which page the mode and the editor under the mouse call for, and how to ask the host for it. |
| Render | `src/render.rs`, `src/icons.rs`, `src/packs.rs` | Key images, drawn as SVG (144 px), with the icons of the pack in use. |

The host delivers its events one at a time, so an event handler never waits for Blender or for the
system keyboard: that would freeze every key. Such work goes through `in_order` (`src/hub.rs`),
which runs it in the background and keeps the order for each key.

---

## Talking to Blender

The plugin is an ordinary client of BlueBerry's
[WebSocket protocol](https://github.com/JaiPasDBlaZz/BlueBerry/blob/main/docs/API.md). Data paths,
operators, modes, menus and editors are Blender's own (`bpy`) names, never renamed: `mode`,
`area.ui_type`, `tool_settings.sculpt.brush.size`, `mesh.bevel`. Only the command names
(`mode.set`, `operator.run`…) are BlueBerry's.

**Reading.** The plugin sends one `watch` message with the paths of every visible key, plus the
ones the page switching needs. BlueBerry answers with a full `state`, then with `changes` that only
hold what changed. The list is sent again when a key appears or disappears.

```json
{ "type": "watch", "id": 1, "paths": ["mode", "active_object.type", "area.ui_type"] }
```

**Writing.** A press sends a `command`, and BlueBerry sends its `result` before the `changes` the
command caused, so a key gets its answer before its new value. The plugin waits 6 s for the answer
to a short command; an operator, a menu, a shortcut or a script may wait for the user, so these
have no such limit. When Blender refuses a command, the key shows the alert of the host.

```json
{ "type": "command", "id": 7, "op": "mode.set", "params": { "mode": "SCULPT" } }
```

What each action watches and sends:

| Action | Watches | Sends on a press |
|---|---|---|
| Mode | `mode`, `active_object.type` | `mode.set`; with no mode chosen, a real Tab keystroke |
| Brush | the brush of the mode, its size and strength (unified or not) | `brush.activate` |
| Operator | the active tool, for a tool key | `operator.run`, or `menu.call` for a menu |
| Radial Control | the paths of the block BlueBerry gives for the mode (`query.radial_controls`) | that block, as is, to `operator.run` |
| Shortcut | nothing | a real keystroke, or `keymap.run` when set to **In Blender** |
| Run custom script | nothing | `script.run` |
| Editor | `area.ui_type`, `space_data.ui_mode` | nothing: it changes a setting of the plugin |
| Slot | what its content needs | what its content is: an operator, a tool, a menu, a brush, a property, or `material.apply`, `object.add`, `node_group.add` |
| Dial | the value it adjusts | `property.adjust` on each turn, or a keystroke or an operator |

**Lists for the settings panels.** The inspectors (the settings of a key, plain HTML and
JavaScript) need Blender's operators, brushes, menus, editors and shortcuts. BlueBerry refuses web
pages, so they ask the plugin with `sendToPlugin`, and the plugin asks BlueBerry
(`src/catalog.rs`). The last answer is kept on disk: the lists still work, marked as old, when
Blender is closed.

**Messages only a Stream Deck plugin uses.** They are part of the same protocol:

| Message | Direction | Use |
|---|---|---|
| `deck_slots` | plugin → Blender | The free and filled **Slot** keys, so that Blender can list them in its **Add to deck** menu. |
| `deck_add` | Blender → plugin | Content for a Slot: the plugin stores it in the settings of the key. |
| `profile_install` | Blender → plugin | Elgato app: pages to write in a profile of the plugin (`src/imports.rs`). |
| `plugin_settings` | Blender → plugin | The add-on reads and changes the Stream Decks and pages chosen. |

A script runs only if the user allowed it in Blender (**Allow clients to run scripts**, off by
default). To write your own client instead of a Stream Deck plugin, start from the
[BlueBerry README](https://github.com/JaiPasDBlaZz/BlueBerry#readme).

---

## Repository layout

```
BananaDeck/
├── src/                  # The plugin (Rust)
│   ├── main.rs           # Registers the actions, starts the host loop
│   ├── actions/          # One file per action
│   ├── bridge.rs         # WebSocket client of BlueBerry
│   ├── store.rs, hub.rs  # What keys watch and show; link with the host
│   ├── pages.rs, host.rs # Page wanted, page switching
│   ├── layouts.rs        # Stream Deck models, XL pages adapted to the smaller ones
│   ├── keyboard.rs       # Real keystrokes (keyboard/linux.rs for Linux)
│   └── render.rs, icons.rs, packs.rs   # Key images, icons, icon packs
├── plugin/jaipasdblazz.banana-deck.sdPlugin/   # The folder that gets installed
│   ├── manifest.json     # Actions, profiles and binaries declared to the host
│   ├── bin/              # Binaries, filled by the build
│   ├── pi/               # Inspectors: settings of the keys, HTML and JavaScript
│   ├── profiles/opendeck/Blender/   # The 41 pages, in the Stream Deck XL layout
│   ├── *.streamDeckProfile          # Elgato profiles, generated from these pages
│   └── icon-packs/banana/           # The Banana icon pack, generated
├── addon/                # What the BananaDeck add-on adds to BlueBerry in Blender (Python)
│   ├── integration/      # Installer, Add to deck, decks and pages, profiles, updates
│   ├── blender_manifest.toml   # Manifest of the add-on
│   └── tests/            # Its tests, without Blender
├── examples/             # Probes against a real Blender, and builders
├── tests/                # Fake bridge, fake Wayland desktop, manifest, profiles
├── scripts/              # Build and install on this computer; build_addon.py, release.py
├── docs/USER_GUIDE.md    # How to install and use the plugin
├── docs/ADDON.md         # The add-on: what it adds, how it is made and built
└── assets/               # Logos and banana models: read by no code
```

The full table, file by file, is in [CONTRIBUTING.md](CONTRIBUTING.md#where-things-live).

The work is split over three repositories:

- **BananaDeck** (this one): the plugin and its pages, and the Blender side of BananaDeck.
  **BananaDeck-addon** (extension id `bananadeck`) is BlueBerry with this plugin inside, its
  installer and the **Add to deck** menus: that part is in `addon/`, see
  [docs/ADDON.md](docs/ADDON.md).
- **[BlueBerry](https://github.com/JaiPasDBlaZz/BlueBerry)**: the bridge, a Blender add-on of
  its own. It runs the commands, so a new command starts there. It knows nothing of the Stream
  Deck.
- **[jaipasdblazz.github.io](https://github.com/JaiPasDBlaZz/jaipasdblazz.github.io)**: the
  websites, their downloads, and the pages and icon packs shared by the community.

---

## Build and test

Install [Rust](https://rustup.rs). On Linux, also install the `libxkbcommon` development package
(`libxkbcommon-dev` on Debian and Ubuntu).

```bash
cargo fmt --check
```

```bash
cargo clippy --all-targets -- -D warnings
```

```bash
cargo test
```

The CI runs these three on Linux, Windows and macOS. The tests need neither Blender nor a Stream
Deck: the client is tested against a fake bridge, and the Linux keystrokes against a fake Wayland
desktop.

### Against a real Blender

The examples named `*_probe` talk to a real BlueBerry. Start one without a window from a BlueBerry
clone. It runs in a Blender of its own, on port 17190, so your open Blender is left alone:

```bash
python tools/serve_blender.py
```

Then, here:

```bash
cargo run --example bridge_probe -- ws://127.0.0.1:17190
```

| Example | What it does |
|---|---|
| `bridge_probe` | Watches a few paths, switches mode, changes the brush size, prints what arrives. |
| `brush_probe`, `operator_probe`, `radial_probe` | Try one action each. |
| `catalog_probe` | Shows what an inspector receives. |
| `render_keys -- <folder>` | Writes a few keys as SVG files, to look at them. |
| `build_elgato_profiles` | Writes the Elgato profiles from the OpenDeck pages. |
| `build_banana_pack` | Writes the Banana icon pack from the built-in icons. |

To run the whole plugin against that test Blender, start the host app with
`BANANA_DECK_BRIDGE=ws://127.0.0.1:17190` in its environment.

---

## Install your build

One script builds the plugin and copies it where the host app looks for it.

**Linux (OpenDeck)** and **macOS (Elgato app)**:

```bash
sh scripts/install.sh
```

`--debug` makes a faster build. The plugin goes to `~/.config/opendeck/plugins/` on Linux, where
OpenDeck reloads it at once, and to `~/Library/Application Support/com.elgato.StreamDeck/Plugins/`
on macOS, where the Stream Deck app must be restarted.

**Windows (Elgato app)**:

```
powershell -ExecutionPolicy Bypass -File scripts\install.ps1
```

The plugin goes to `%APPDATA%\Elgato\StreamDeck\Plugins\`, and the script restarts the Stream Deck
app.

Blender needs BlueBerry (or BananaDeck-addon) enabled: the plugin then connects by itself. To check,
open the settings of any key: the top of the panel shows **Blender** when the plugin is connected,
**Offline** otherwise.

⚠️ **With OpenDeck, never remove the plugin before installing again**: removing a plugin erases its
keys from your pages. The script installs over the old copy, and refuses to go on when it would empty
pages.

**The package.** The CI assembles `jaipasdblazz.banana-deck.streamDeckPlugin`, with the binaries of
the three systems (Linux x86_64 and aarch64, Windows, macOS universal). With the Elgato app,
double-click it. With OpenDeck, quit OpenDeck, then unzip it into the plugins folder:

```bash
unzip -o jaipasdblazz.banana-deck.streamDeckPlugin -d ~/.config/opendeck/plugins/
```

**For users**, the add-on does all this: **Install everything** in the preferences of
BananaDeck-addon. See the [user guide](docs/USER_GUIDE.md#installation).

### Blender from Flathub (Flatpak)

Flatpak keeps Blender away from OpenDeck's folder: **Install everything** says that OpenDeck is
missing, even when it is installed. Use Blender from [blender.org](https://www.blender.org/download/)
or from your distribution, or copy the plugin by hand with the `unzip` command above. If OpenDeck is
a Flatpak too, its folder is `~/.var/app/me.amankhanna.opendeck/config/opendeck/plugins/`.

---

## Actions

Declared in `manifest.json`, one file each in `src/actions/`, one inspector each in `plugin/…/pi/`.
Their identifiers are `jaipasdblazz.banana-deck.<name>` (`src/ids.rs`, checked against the manifest
by `tests/manifest.rs`).

| Action | Identifier | What it does |
|---|---|---|
| **Mode** | `mode` | Switches to a mode; the key of the current mode lights up, and a mode the active object cannot use is greyed out. With no mode chosen, it is the **Toggle mode** key: it shows the current mode and acts as a real Tab key. |
| **Brush** | `brush` | Switches to the mode of the brush if needed, then activates it. Shows its preview, and its size and strength while it is active. |
| **Operator** | `operator` | Runs any Blender operator with its arguments, opens a menu, or picks a tool of the 3D View. |
| **Radial Control** | `radial` | Opens the mouse adjustment of the brush size, strength, weight or angle, like **F** in Blender. Shows the value. |
| **Shortcut** | `shortcut` | Plays a key combination: as a real keystroke, or inside Blender. |
| **Run custom script** | `script` | Runs a Python file in Blender, as a single undo step. |
| **Editor** | `editor` | Shows the editor under the mouse. A press turns on or off the pages that follow the editors. |
| **Slot** | `slot` | Empty key that Blender fills, with **Add to deck** in a right-click menu. |
| **Dial** | `dial` | Stream Deck Plus dials: adjusts a value shown on the touch strip, or runs actions. |

**Real keystrokes** (Toggle mode, Shortcut by default, Dial) go to the window in front: Blender must
have the focus. Key names are Blender's (`F`, `TAB`, `NUMPAD_7`, `LEFT_SHIFT`…), the same as for
`keymap.run`, so a Shortcut key can change from one way to the other without changing its settings.

Each action is described for users in the [user guide](docs/USER_GUIDE.md#actions).

---

## Pages and profiles

The editor under the mouse picks the page. In the 3D View, the current mode does. In Sculpt Mode,
the mask tools have their own page, which stays until its **Back** key (`src/pages.rs`).

| Pages | Shown for |
|---|---|
| 0 to 6 | Object, Edit, Sculpt, Pose, Weight Paint, Vertex Paint, Texture Paint |
| 7 to 11 | Grease Pencil: Draw, Edit, Sculpt, Vertex Paint, Weight Paint |
| 12 | Particle Edit |
| 13 to 16 | Geometry Nodes, Shader Editor, Compositor, Texture Nodes |
| 17 to 20 | Image Editor, UV Editor, Video Sequencer, Movie Clip |
| 21 to 25 | Dope Sheet, Timeline, Graph Editor, Drivers, NLA |
| 26 to 30 | Text Editor, Python Console, Info, Outliner, Properties |
| 31 to 34 | File Browser, Asset Browser, Spreadsheet, Preferences |
| 35 to 39 | Dope Sheet modes: Action, Shape Key, Grease Pencil, Mask, Cache File |
| 40 | Sculpt Mode, from a mask tool until its **Back** key |

The two host apps do not have the same idea of a page (`src/host.rs`):

- **OpenDeck** has no pages, only profiles. Page N is the profile `Blender/N <name>`, such as
  `Blender/2 Sculpt`: the number counts, the name after it is free. The plugin asks OpenDeck to
  switch over D-Bus. A missing page is written from the page that comes with the plugin, adapted to
  the model of the device, never over an existing file.
- **The Elgato app** only lets a plugin switch to its own profiles. The plugin comes with one profile
  per model (“Blender XL”, “Blender Standard”, “Blender Mini”, “Blender Plus”, “Blender Neo”), and
  page N is a page of that profile. The “My Blender 1 XL”… profiles are empty places for the pages a
  user installs from Blender.

The source of every page is `plugin/…/profiles/opendeck/Blender/`, in the Stream Deck XL layout.
`src/layouts.rs` adapts it to the smaller models: the keys shared by every page (Toggle mode, Shift,
Undo, Redo, and Ctrl, Alt and Save where there is room) keep a fixed place, and the first keys of
the page fill the rest. After changing a page, rebuild the Elgato profiles:

```bash
cargo run --example build_elgato_profiles
```

Tests check that the profiles are up to date, that the shared keys are in place on every page and
that every other key is a free Slot. The pages that come with the plugin are empty on purpose:
filled pages are shared by the community, see
[Filling a page](CONTRIBUTING.md#filling-a-page).

---

## Icons and icon packs

Key images are SVG drawn by the plugin (`src/render.rs`). The built-in icons are path data in
`src/icons/catalog.rs`. An **icon pack** replaces them with image files: a folder or a `.zip`, read
by `src/packs.rs`, which only keeps what is safe to draw in an SVG. The plugin comes with two packs,
**Built-in** and **Banana**, and users make, install and share their own from the settings of any
key.

After adding or changing a built-in icon, rebuild the Banana pack:

```bash
cargo run --example build_banana_pack
```

[ICON_PACKS.md](ICON_PACKS.md) explains the format of a pack, the names of the icons and how to
share one. No code is needed to draw a pack.

---

## Linux desktops

There is one plugin for every Linux desktop. Only **real keystrokes** (Toggle mode, Shortcut by
default, key combinations of a Dial) depend on it: the plugin looks at the session and picks the way
to send them (`src/keyboard/linux.rs`). Windows and macOS use the
[`enigo`](https://crates.io/crates/enigo) crate.

| Desktop | Keystrokes | Sent through |
|---|---|---|
| KDE Plasma, Wayland | ✅ Tested with Blender (Plasma 6.8) | RemoteDesktop portal |
| Sway | ✅ Tested with Blender (Sway 1.12) | Virtual keyboard protocol |
| Xfce, Cinnamon, MATE, KDE, GNOME and others, X11 | 🟢 Should work: tested with Blender on a bare X11 server, not on each desktop | XTEST |
| GNOME 45 or later, Wayland | 🟢 Should work, not tested | RemoteDesktop portal |
| Hyprland and desktops based on wlroots | 🟢 Should work: same way as Sway, not tested | Virtual keyboard protocol |
| COSMIC, niri, Cinnamon on Wayland | ❔ Not sure | Virtual keyboard protocol or portal, if they have one |
| OpenDeck from Flathub | ❔ Not sure: the sandbox is not tested | As above |
| Another Wayland desktop with neither | ❌ No | — |

**Plugin settings ▸ Keystrokes sent through** shows the way in use once a key has been sent, or why
there is none. Please copy that line when you report a problem, or to tell us that your desktop works.

Everything else goes through BlueBerry and works the same everywhere.

---

## Environment variables and logs

| Variable | Role |
|---|---|
| `BANANA_DECK_BRIDGE` | Address of BlueBerry, such as `ws://127.0.0.1:17190`. It wins over the plugin settings. Default: `ws://127.0.0.1:17112`. |
| `BANANA_DECK_PACKS` | Folder of the user's icon packs, to try things without touching yours. |

**Logs**: `logs/banana-deck.log` in the folder of the installed plugin (its path is shown in
**Plugin settings**), and the standard error output. OpenDeck keeps that one in
`~/.local/share/opendeck/logs/plugins/jaipasdblazz.banana-deck.sdPlugin.log`.

---

## Contributing

Bug reports, ideas and pull requests are welcome, and you do not need to code to help: fill a page
for a mode you know well, or draw an icon pack.

- [CONTRIBUTING.md](CONTRIBUTING.md): where things live, how to change a page or an icon, the CI and
  how versions are published.
- [CHANGELOG.md](CHANGELOG.md): what each version contains.
- [SECURITY.md](SECURITY.md): how to report a security problem privately.
- [BananaDeck Discord](https://discord.gg/JpmWuTXefY): a question, or something to show.

<!-- Donations are hidden for now: take the comment marks away to show this section again.
## Support

BananaDeck is free and open source. If it helps you, you can
[buy me a coffee](https://buymeacoffee.com/JaiPasDBlaZz).
-->

## License

GPL-3.0-or-later, see [LICENSE](LICENSE). Like Blender, any modified version you distribute must
stay open source.

The logos, the share image and the banana models are not free: they belong to JaiPasDBlaZz, all
rights reserved, see [LICENSE-ARTWORK.txt](LICENSE-ARTWORK.txt). A modified version you distribute
must replace them and take another name.

The icons of the keys and the icon packs that come with the plugin are in the public domain (CC0
1.0, see [LICENSE-CC0.txt](LICENSE-CC0.txt)). The list of both is in
[assets/README.md](assets/README.md).

Blender is a registered trademark of the Blender Foundation; Stream Deck and
Elgato are trademarks of Corsair. This project is not affiliated with either.
