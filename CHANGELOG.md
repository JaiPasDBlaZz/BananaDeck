# Changelog

## Planned

- **Install everything** will check that a downloaded Stream Deck plugin is genuine, once releases are
  signed and updates come straight from the repository. Today it does not check the file. The plugin
  embedded in the add-on is not downloaded.

## 0.1.3 (2026-12-24)

The plugin is unchanged. This version moves the Blender side of BananaDeck into this repository.

- **The BananaDeck add-on is made here.** It is still BlueBerry, the bridge, with the Stream Deck
  part added, but that part now lives in `addon/` of this repository, with its tests, instead of
  the repository of BlueBerry: the installer, the first installation assistant, **Add to deck**,
  the choice of decks and pages, profiles, shared pages and **Get updates from Blender**. See
  [docs/ADDON.md](docs/ADDON.md). Nothing changes in Blender: same add-on, same settings, same
  download links, and Blender offers this version as an update.
- Fixed: **Get updates from Blender** did not notice that the repository held an older version
  than the copy you run, because it looked for the version of that copy in the wrong folder. It
  now keeps your copy in that case, as it was meant to.
- The messages between Blender and the plugin (`deck_slots`, `deck_add`, `profile_install`,
  `plugin_settings`) are now added to the server by the add-on, and are the same on the wire.
  With BlueBerry alone, which never used them, the plugin logs that they are refused and goes on.
- `scripts/build_addon.py` builds the add-on (it was `tools/build_release.py` in BlueBerry), and
  `--dev` makes a folder of links to run it from the sources. The CI runs the Python tests of
  `addon/` before it builds the add-on, and the CI of BlueBerry runs them too before a release.
- The add-on's page and its issues link to this repository.

## 0.1.2 (2026-12-22)

First version under the name BlendMyDeck, identifier `jaipasdblazz.blend-my-deck`. It replaces
`com.jaipasdblazz.b3d-st` and the older Node.js plugin. Versions 0.1.0 and 0.1.1 were withdrawn:
this one holds all they had.

### Since 2023-09-01

- A release holds all it takes on Windows, macOS and Linux: `BananaDeck-addon.zip`, the add-on
  to install in Blender, which installs the plugin, and
  `jaipasdblazz.banana-deck.streamDeckPlugin`, the plugin alone. The download links of the website
  and of the user guide point to the latest release.
- Blender offers the updates of the add-on from the releases of this repository.
- Default pages: the pages that come with the plugin are now empty. Each of the 41 pages has the
  Editor key, Toggle mode, Shift, Ctrl, Alt, Save, Undo and Redo, and a free **Slot** everywhere
  else, which **Add to deck** fills from Blender. Sculpt Mask keeps its **Back** key. The pages
  that were full are on the website, as a profile to download.
- The **Slot** action has the banana as its icon in the list of actions.
- The **Test (OK)** action is gone: it only checked that the plugin was loaded.
- New page **40 Sculpt Mask**: in Sculpt Mode, it comes when the Mask brush or a mask tool has
  been active for a moment, and stays until you press its **Back** key, which brings back the
  Sculpt page and the brush you had before. It has the Mask brush, the Box, Lasso, Line and
  Polyline mask tools, Invert, Clear, Fill, Smooth, Sharpen, Grow, Shrink, Contrast, Mask from
  Cavity, Expand, Slice and Extract, and a **Show** key that shows or hides the mask. **Sculpt:
  mask tools**, in **Pages per mode**, chooses its page or turns it off. It also works with the
  Bbrush add-on, where Ctrl brings the mask tools.
- Default pages: on the Stream Deck XL, the first key of every page is the **Editor** key; the
  keys it replaces move one place to the right. On the Sculpt page, **Mesh** is now a
  **Run custom script** key: it goes back to Object Mode, then opens Add > Mesh. Its script comes
  with the plugin and is copied to your scripts folder, where you can edit it.
- Every list of the key settings is now a field to type in: click it to open the whole list, or
  type a few letters to find a mode, an editor, a page or a value of an operator.
- New **Editor** key: it shows the Blender editor under the mouse, with an icon for each editor.
  A press turns the page switching on editors on or off (**Pages follow** in the plugin settings):
  the key is lit and says **Auto on** while the pages follow the editors. It has no settings.
- 26 `editor-…` icons, one per Blender editor, that icon packs can replace. The Banana pack has
  them.
- **Run custom script** has a **Run in** setting: **Auto** (the editor under the mouse), a mode or
  an editor. Keys made before are on Auto. It needs the add-on of the same version: an older one
  keeps running every script in the 3D View.
- **Icon packs**: change the icons of the keys with a folder or a `.zip` of SVG or PNG images named
  like the icons. Pick the pack in **Plugin settings ▸ Icon pack**; **Add a pack (.zip)** installs
  one, **Create my pack** makes a folder with every icon, ready to change. An image in a `keys`
  folder covers the whole key. Guide: [ICON_PACKS.md](ICON_PACKS.md).
- **Share this pack** makes the `.zip` of your pack, with only the icons you changed. The website has
  an Icon packs page to download the packs of the community.
- The **Banana** pack comes with the plugin: the built-in drawings in the two yellows of the logo.
- The website also shows the pages shared by the community, on a page of their own, with a picture
  of their keys and a search by words, Stream Deck model and kind of work. A first one,
  **Timeline**, fills page 22 with the keys to play and step through an animation. Complete
  profiles are there too, starting with the 40 pages that come with BananaDeck.
- **BlendMyDeck is now BananaDeck**, identifier `jaipasdblazz.banana-deck`. With OpenDeck, keys and
  settings of `jaipasdblazz.blend-my-deck` are moved to it, after a backup. With the Elgato app, use
  the profiles of the new plugin.
- New website, new logo: in the plugin, the add-on, the README and on shared links.
- A free **Slot** shows the banana of the logo.
- **Toggle mode** and the **Mode** keys show an icon for each mode.
- Node pages: Add, Group, Link, Delete, Dissolve, Frame and Mute have their own icon.
- Keys without a label show the name Blender uses: “Move”, “Scale”, “Maximize” instead of
  “Translate”, “Resize”, “Screen full area”.
- New drawings for Voxel size, Invert mask and Copy pose, which looked like other icons.

### Plugin

- Native Rust plugin for the Elgato app (Windows, macOS) and OpenDeck (Linux). It uses
  BlueBerry's WebSocket protocol 0.1: one connection, only the changes.
- Actions: Mode, Brush, Operator, Radial Control, Shortcut, Run custom script, Slot, Dial and
  Test (OK).
- **Toggle mode** is a real Tab key, so it follows your Blender keymap.
- **Slot** keys are filled from Blender with “Add to deck”: tools, operators, properties, menus,
  brushes, materials, objects and node groups. With several Stream Decks, Blender groups the Slots by
  deck.
- **Run custom script** picks, creates, edits and runs a Python file from the key's settings.
- **Dial** for the Stream Deck Plus: adjusts a value, or runs one action per direction and on press.

### Pages

- 40 pages: one per mode, one per editor, and one per Dope Sheet mode.
- Profiles for the Stream Deck XL, Standard, Mini, Plus and Neo. With OpenDeck, a missing page is
  created for the model of the device.
- Elgato app: pages installed from Blender follow the mode too. The plugin puts them in a profile of
  its own (“My Blender 1 XL”…), and its settings can go back to the original pages. Needs version 6.6
  of the app.
- Toggle mode, the modifiers, Save, Undo and Redo are at the same place on every page.
- Choice of the Stream Decks that get the Blender pages.
- Choice of the pages of each Stream Deck, made in Blender (“Choose decks and pages”). In a mode or
  an editor whose page is left out, the deck keeps the page it shows.
- Pages can follow the modes only, or the modes and the editor under the mouse.

### Fixes

- The settings of a Slot key follow when Blender puts something else on it: they kept showing the
  previous action, and renaming a property there brought the previous one back.
- A Slot renamed in its settings has that name in Blender's “Add to deck” menu.
- Linux: keystrokes no longer need the desktop portal. They also work under X11 (Xfce, Cinnamon,
  MATE…) and on desktops with the virtual keyboard protocol (Sway, Hyprland…). The plugin picks the
  way by itself and shows it in its settings.
- Linux: a keystroke no longer arrives twice in Blender, and KDE no longer asks for a second
  permission that took the focus away.
- A refused desktop portal (Linux) no longer stops the plugin when a key sends a
  keystroke: the key shows an alert.
- A long command no longer freezes the other keys, nor shows an alert although it succeeds.
- Quick mode changes, and an editor reached while keys are loading, no longer leave the wrong page.
- The page is shown again when Blender reconnects, when a Stream Deck is plugged in and when the
  profile name changes.
- Radial Control keys and dials show their value when Blender starts after the Stream Deck app.
- A brush chosen while previews load is kept, and gets its own preview.
- “GP Edit” is no longer offered as a mode to switch to: **Edit** does it. Keys that use it work.
- Dial held down: the brush size changes by at least one pixel.
- A shortcut recorded on an AZERTY or another non-QWERTY keyboard keeps the letter you pressed.
- Shortcut keys can use `;`, `'`, `[`, `]`, `\` and `=`.
- One unreadable plugin setting no longer resets all the others.
- Grease Pencil drawing brushes show their own size and strength before Blender 5.3.
- The lists of the plugin settings no longer close while you choose a page.
- “Call in Blender” quotes a text that contains an apostrophe correctly.

### Installation

- Scripts for Linux, macOS and Windows; the add-on can also install everything.
- With OpenDeck, keys and settings of `com.jaipasdblazz.b3d-st` are moved to the new identifier, with
  a backup. The installation stops when it would empty your pages.
- License: GPL-3.0-or-later.
