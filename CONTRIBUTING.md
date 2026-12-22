# Contributing

Thanks for your interest: bug reports, ideas and pull requests are all welcome.

For a big change, open an issue first so that we can agree on the approach. Security problems are
reported privately: see [SECURITY.md](SECURITY.md).

## Three repositories

- **BananaDeck** (this one): the Stream Deck plugin and its pages, nothing else.
- **[BlueBerry](https://github.com/JaiPasDBlaZz/BlueBerry)**: the Blender add-on. It runs the
  commands the plugin sends, and contains the “Install everything” installer. A new command starts
  there.
- **[jaipasdblazz.github.io](https://github.com/JaiPasDBlaZz/jaipasdblazz.github.io)**: the websites of
  BananaDeck and BlueBerry, their downloads, and the icon packs and pages shared by the
  community.

The plugin is a client of BlueBerry's
[WebSocket protocol](https://github.com/JaiPasDBlaZz/BlueBerry/blob/main/docs/API.md). Data
paths, operators, modes and editors are Blender's own (`bpy`) names, never renamed. Command names
(`mode.set`, `operator.run`…) are the bridge's.

## Development

Install [Rust](https://rustup.rs). On Linux, also install the `libxkbcommon` development package
(`libxkbcommon-dev` on Debian and Ubuntu).

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The CI runs these three on Linux, Windows and macOS.

To build the plugin and install it on your computer:

- Linux, macOS: `sh scripts/install.sh` (`--debug` for a faster build). OpenDeck reloads the plugin;
  the Elgato app must be restarted.
- Windows: `powershell -ExecutionPolicy Bypass -File scripts\install.ps1`. It restarts the Stream
  Deck app.

### Testing against Blender

The examples named `*_probe` talk to a real bridge. Start one without a window from a BlueBerry
clone. It runs in a Blender of its own, on port 17190, so your open Blender, its preferences and its
last session are left alone:

```bash
python tools/serve_blender.py
```

Then, here:

```bash
cargo run --example bridge_probe -- ws://127.0.0.1:17190
```

The `BANANA_DECK_BRIDGE` variable sets the bridge address of the plugin itself. It wins over the
plugin settings.

## Where things live

`plugin/…` is `plugin/jaipasdblazz.banana-deck.sdPlugin/`, the folder that gets installed.

### Plugin folder

| Path | Role |
|---|---|
| `plugin/…/manifest.json` | actions, profiles and binaries declared to the host |
| `plugin/…/bin/` | binaries, filled by the build: `banana-deck.exe`, `banana-deck-macos` (universal), `banana-deck-linux-x86_64`, `banana-deck-linux-aarch64` |
| `plugin/…/pi/` | settings of the keys (property inspectors), plain HTML and JavaScript |
| `plugin/…/pi/lib/` | shared by the inspectors: `pi.js` (connection, components, plugin settings), `pi.css`, and the Operator and Brush panels, also used by filled Slots |
| `plugin/…/icon-packs/banana/` | the Banana icon pack, generated from the built-in icons |
| `plugin/…/profiles/opendeck/Blender/` | the 41 pages, in the Stream Deck XL layout: the source of every other layout |
| `plugin/…/Blender <model>.streamDeckProfile` | Elgato profiles, generated from these pages |

### Source files

| Path | Role |
|---|---|
| `src/main.rs` | registers the actions, starts the host loop |
| `src/lib.rs` | list of the modules, shared with the tests and the examples |
| `src/ids.rs` | plugin and action identifiers (checked against the manifest by `tests/manifest.rs`) |
| `src/actions/` | one file per action |
| `src/bridge.rs` | WebSocket client: watch, changes, commands, reconnection |
| `src/store.rs` | paths watched by each key; which keys to redraw when a value changes |
| `src/hub.rs` | link between the host, the store and the bridge |
| `src/globals.rs` | plugin settings |
| `src/catalog.rs` | passes the bridge's lists (operators, brushes…) to the inspectors |
| `src/modes.rs` | Blender modes: labels, colors, allowed objects |
| `src/pages.rs` | page wanted for the mode and the editor under the mouse |
| `src/host.rs` | page switching: D-Bus for OpenDeck, `switchToProfile` for the Elgato app |
| `src/layouts.rs` | Stream Deck models, XL pages adapted to the smaller ones |
| `src/elgato_profile.rs` | writes the Elgato profiles |
| `src/imports.rs` | Elgato app: pages installed from Blender, written in a profile of the plugin (“My Blender 1 XL”…) |
| `src/keyboard.rs` | real keystrokes, with Blender's key names |
| `src/keyboard/linux.rs` | Linux: X11, virtual keyboard or portal, chosen from the session |
| `src/scripts.rs` | script files: list, read, save, create, file dialog |
| `src/render.rs`, `src/icons.rs` | key images (SVG) and icons; `src/icons/catalog.rs` holds the drawings and their labels |
| `src/packs.rs` | icon packs: reads a folder or a `.zip`, the pack in use, creating and sharing one |
| `src/packs/image.rs` | one image of a pack: keeps what is safe to draw in an SVG, draws it in a key |
| `src/dialog.rs` | file dialog and file manager of the system, for the inspectors |
| `src/logging.rs` | log file |

### The rest

| Path | Role |
|---|---|
| `examples/` | probes against a real bridge (`*_probe`), and builders: `render_keys` (keys as SVG files), `build_elgato_profiles`, `build_banana_pack` |
| `tests/` | client against a fake bridge, keystrokes against a fake Wayland desktop, manifest, profiles |
| `scripts/` | local installation; `install-profile.sh` copies the XL pages to OpenDeck under another name |
| `assets/` | sources and logos: read by no code, see `assets/README.md` |
| `plugin/` | the `.sdPlugin` folder as installed: manifest, inspectors, images, profiles |

The host protocol is handled by the [`openaction`](https://crates.io/crates/openaction) crate. It
delivers the events one at a time, so an event handler never waits for Blender or the system
keyboard: that would freeze every key. Such work goes through `in_order` (`src/hub.rs`), which runs
it in the background and keeps the order for each key.

## Filling a page

The pages that come with the plugin are empty: each one has the Editor key, the keys shared by
every page (Toggle mode, Shift, Ctrl, Alt, Save, Undo, Redo), and a free Slot, the key with the
banana, everywhere else. Sculpt Mask also has its Back key.

If you know one of these modes or editors well, you do not need to code to help. Fill the page on
your own Stream Deck, then share it from the add-on: [its guide](https://github.com/JaiPasDBlaZz/jaipasdblazz.github.io/blob/main/pages/README.md) explains
how, and the page can go on the website with your name. Or tell us on the
[BananaDeck Discord](https://discord.gg/JpmWuTXefY) the name of the page
and the keys you use most there (the operator, menu or shortcut, and where you would put it). To
change a page of the plugin yourself, see [Changing a page](#changing-a-page).

## Drawing icons

You do not need to code to draw icons: make an icon pack and share it, as explained in
[ICON_PACKS.md](ICON_PACKS.md).

To add or change a built-in icon, edit `PATHS` and `LABELS` in `src/icons/catalog.rs`, add its name to the
list of [ICON_PACKS.md](ICON_PACKS.md), then rebuild the Banana pack:

```bash
cargo run --example build_banana_pack
```

Then rebuild the galleries of the website, which draw their keys with this code: see the README of
[jaipasdblazz.github.io](https://github.com/JaiPasDBlaZz/jaipasdblazz.github.io).

Tests check that the pack and the list are up to date. `BANANA_DECK_PACKS` sets the
folder of the user's packs, to try things without touching yours.

## Changing a page

Edit the page in `plugin/…/profiles/opendeck/Blender/`, then rebuild the Elgato profiles:

```bash
cargo run --example build_elgato_profiles
```

Tests check that the profiles are up to date, that the shared keys are in place on every page
and that every other key is a free Slot.

## CI and releases

`.github/workflows/ci.yml` runs on pull requests, when a release is published, and by hand from the
Actions tab. Pushing to a branch does not start it. It tests on the three systems, builds the
binaries, and assembles `jaipasdblazz.banana-deck.streamDeckPlugin`, attached to the run and to the
release.

The website and its downloads are in [jaipasdblazz.github.io](https://github.com/JaiPasDBlaZz/jaipasdblazz.github.io).

**To publish a version:**

1. Set it in `Cargo.toml` and in `plugin/…/manifest.json` (four numbers there: `0.1.0.0`), and add it
   to [CHANGELOG.md](CHANGELOG.md).
2. Run the CI and copy its package to `BananaDeck/downloads/BananaDeck-plugin-<version>.streamDeckPlugin`
   in that repository.
3. Build both variants of the add-on with this package and copy them to the same folder (see
   [BlueBerry's guide](https://github.com/JaiPasDBlaZz/BlueBerry/blob/main/docs/CONTRIBUTING.md#ci-and-releases)).
4. Update the links, versions and sizes of the website (see its README) and the links of the README
   here.

## Pull requests

- Write code, comments and interface text in English.
- Keep each pull request focused on one change.
- Say what you tested: operating system, Stream Deck model and host app (Elgato or OpenDeck).

## License

By contributing, you agree that your contribution is licensed under GPL-3.0-or-later.
