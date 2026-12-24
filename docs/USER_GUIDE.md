# BananaDeck user guide

How to install and use the plugin. To build it or change it, see the [README](../README.md).

Stream Deck plugin that follows what you do in **Blender**: change mode or move the mouse to another
editor, and the keys change with you.

- Works with the **Elgato Stream Deck app** (Windows, macOS) and **OpenDeck** (Linux).
- 41 pages for the Stream Deck XL, Standard, Mini, Plus and Neo, one per mode and editor: each has
  the shared keys, and free keys that [wait for yours](../CONTRIBUTING.md#filling-a-page).
- Keys show live values: current mode, active brush, size, strength…
- Native program written in Rust: nothing else to install.

Website and downloads: **<https://jaipasdblazz.github.io/BananaDeck/>**

The plugin talks to Blender through the
[BlueBerry](https://github.com/JaiPasDBlaZz/BlueBerry) add-on, on this computer only. The
add-on named **BananaDeck** in Blender is BlueBerry with this plugin included.

## Contents

- [Installation](#installation)
- [Pages](#pages)
- [Actions](#actions)
- [Pages of the community](#pages-of-the-community)
- [Icon packs](#icon-packs)
- [Plugin settings](#plugin-settings)
- [Linux desktops](#linux-desktops)
- [Updating](#updating)
- [Troubleshooting](#troubleshooting)
- [Contributing](#contributing)

---

## Installation

You need **Blender 5.0 or later**, and the app that drives your Stream Deck:

- **Windows, macOS**: the Elgato Stream Deck app, 6.6 or later;
- **Linux**: [OpenDeck](https://github.com/nekename/OpenDeck). If your Blender comes from Flathub, see
  [Blender from Flathub](#blender-from-flathub-flatpak).

Then:

1. Download
   [`BananaDeck-addon.zip`](https://github.com/JaiPasDBlaZz/BananaDeck/releases/latest/download/BananaDeck-addon.zip)
   and drag it into the Blender window. Do not unzip it.
2. In **Edit ▸ Preferences ▸ Add-ons ▸ BananaDeck**, click **Install everything**. You see what will
   be done before you confirm.

To check the connection, open the settings of any key: the top of the panel shows **Blender** when
the plugin is connected, **Offline** otherwise.

### Blender from Flathub (Flatpak)

Flatpak keeps Blender away from OpenDeck's folder: **Install everything** says that OpenDeck is
missing, even when it is installed. Two ways around it:

- use Blender from [blender.org](https://www.blender.org/download/) or from your distribution
  (simplest);
- or keep your Blender with the add-on, and copy the plugin yourself. Download
  [`jaipasdblazz.banana-deck.streamDeckPlugin`](https://github.com/JaiPasDBlaZz/BananaDeck/releases/latest/download/jaipasdblazz.banana-deck.streamDeckPlugin),
  quit OpenDeck, run this in the folder of the download, then start OpenDeck:

  ```bash
  unzip -o jaipasdblazz.banana-deck.streamDeckPlugin -d ~/.config/opendeck/plugins/
  ```

  If OpenDeck is a Flatpak too, its folder is
  `~/.var/app/me.amankhanna.opendeck/config/opendeck/plugins/`.

<details>
<summary><b>Installing the plugin by hand</b></summary>

The add-on is still needed in Blender.

**Windows, macOS**: download
[`jaipasdblazz.banana-deck.streamDeckPlugin`](https://github.com/JaiPasDBlaZz/BananaDeck/releases/latest/download/jaipasdblazz.banana-deck.streamDeckPlugin)
and double-click it. It contains one profile per Stream Deck model.

**Linux**: see the command in [Blender from Flathub](#blender-from-flathub-flatpak).

**From the sources**: install [Rust](https://rustup.rs), clone this repository, then run
`sh scripts/install.sh` (Linux, macOS) or
`powershell -ExecutionPolicy Bypass -File scripts\install.ps1` (Windows). Linux also needs the
`libxkbcommon` development package (`libxkbcommon-dev` on Debian and Ubuntu).

</details>

<details>
<summary><b>Coming from BlendMyDeck</b></summary>

BananaDeck is the new name of BlendMyDeck. Its identifiers were `jaipasdblazz.blend-my-deck` and, before
that, `com.jaipasdblazz.b3d-st`.

- **OpenDeck**: quit OpenDeck, click **Install everything** in the add-on (or run
  `sh scripts/install.sh`), then start OpenDeck. Keys and settings are moved to the new identifier;
  the originals are kept in `~/.config/opendeck/bananadeck-migration-<date>/`.
- **Elgato app**: uninstall the old plugin and use the profiles that come with the new one. Keys of
  the old plugin cannot be converted.
- **Your scripts** stay where they are: the plugin keeps using the `blend-my-deck/scripts` folder if you
  already have one.

</details>

---

## Pages

The editor under the mouse picks the page. In the 3D View, the current mode does. In Sculpt Mode, the
mask tools have their own page: it comes when the Mask brush or a mask tool (Box, Lasso, Line,
Polyline, Mask by Color) has been active for a moment, and then stays, whatever the tool. Its
**Back** key brings the Sculpt page back, with the brush you had before. With the Bbrush
add-on, Ctrl brings the mask tools: hold it a moment to get the page, and hold it to pick Box,
Lasso, Line or Polyline, which Bbrush only has with Ctrl.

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

The pages are designed for the **Stream Deck XL**. On smaller models, the keys shared by every page
(Toggle mode, Shift, Undo, Redo, and Ctrl, Alt and Save where there is room) keep a fixed place, and
the first keys of the page fill the rest.

Pages are yours to edit, and the plugin never overwrites one:

- **OpenDeck**: page N is the profile `Blender/N <name>`, such as `Blender/2 Sculpt`. The number
  counts, the name after it is free. A missing page is created the first time it is shown.
- **Elgato app**: page N is a page of the profile of your model (“Blender XL”, “Blender Plus”…).

---

## Actions

| Action | What it does |
|---|---|
| **Mode** | Switches to a mode; the key of the current mode lights up, and a mode the active object cannot use is greyed out. With no mode chosen, it is the **Toggle mode** key: it shows the current mode and acts as a real Tab key. |
| **Brush** | Switches to the mode of the brush if needed, then activates it. Shows its preview, and its size and strength while it is active. |
| **Operator** | Runs any Blender operator with its arguments, opens a menu, or picks a tool of the 3D View. |
| **Radial Control** | Opens the mouse adjustment of the brush size, strength, weight or angle, like **F** in Blender. Shows the value. |
| **Shortcut** | Plays a key combination: as a real keystroke, or inside Blender. |
| **Run custom script** | Runs a Python file in Blender. See [below](#run-custom-script). |
| **Editor** | Shows the editor under the mouse, with its icon. A press turns **Auto** on or off: on, the pages follow the editors (the key is lit); off, they follow the modes only. It is the **Pages follow** setting of the plugin and of the add-on. |
| **Slot** | Empty key that Blender fills. See [below](#add-to-deck). |
| **Dial** | Stream Deck Plus dials. See [below](#dial). |

Operators, menus, tools and data paths are written with their Blender (`bpy`) names, as in
Blender's Python console: `mesh.bevel`, `VIEW3D_MT_object`, `builtin.move`,
`tool_settings.sculpt.brush.size`.

**Real keystrokes** (Toggle mode, Shortcut by default, Dial) go to the window in front: Blender must
have the focus. They also work while you move something (Esc, X, Y, Z), and a Shortcut key can be
held down. Set a Shortcut to **In Blender** to run it without the focus; that does not work during a
move.

### Add to deck

1. Put the **Slot** action on one or more keys.
2. In Blender, right-click a tool, an operator, a property, a menu button, a brush, a material, an
   object or a node group, then choose **Add to deck** and the slot, or **Next free**. With several
   Stream Decks, the slots are grouped by deck.

It also works in the Asset Browser. A press on the key then:

| Content | Press |
|---|---|
| Material | Applies it to the active object. |
| Object | Adds it to the scene, at the 3D cursor. |
| Node group | Adds it as a modifier of the active object, or as a node in its editor. |

The key keeps its content after a restart. Its settings let you adjust it or clear it.

### Run custom script

In the settings of the key, pick a `.py` file (**Browse…**, or paste its path) or create one
(**New script**). A press runs it in Blender, as a single undo step.

**Run in** says where the script runs: open the list, or type a few letters to find a mode or an
editor. **Auto** runs it where you are working, in the editor under
the mouse. A mode (Sculpt, Edit…) switches Blender to it first, and an editor (Shader Editor, UV
Editor…) runs the script there wherever the mouse is. If the active object does not have that mode,
or no such editor is open, the script does not run and the key shows a warning.

You can edit the code right there. **Save** writes the file; **Save and run** also runs it and shows
what it printed, or the error and its line. The key always runs the saved file, so any other editor
works too. New scripts are kept outside the plugin, so an update does not touch them:

| System | Folder |
|---|---|
| Linux | `~/.local/share/banana-deck/scripts` |
| macOS | `~/Library/Application Support/banana-deck/scripts` |
| Windows | `%APPDATA%\banana-deck\scripts` |

A script can do anything you can do on this computer: only run the ones you trust.

### Dial

- **Adjust a value**: turn to change a brush setting, the current frame or any number in Blender,
  shown on the touch strip. Hold the dial down while turning for a finer step (at least 1 px for a
  brush size, ×10 for the frame).
- **Actions**: turning right, turning left and pressing each run a key combination or an operator.

---

## Pages of the community

Pages made by other people are on the
[Pages](https://jaipasdblazz.github.io/BananaDeck/pages.html) page of the website, where you can
search them by Stream Deck model and by kind of work. To install one, or to share yours, use
**Install pages someone shared** and **Share pages with the community** in the add-on preferences:
see [the guide](https://github.com/JaiPasDBlaZz/jaipasdblazz.github.io/blob/main/pages/README.md).

---

## Icon packs

An icon pack changes the icons of the keys. BananaDeck comes with two: **Built-in** (line icons)
and **Banana** (the same drawings in the yellows of the logo).

- **Switch**: open the settings of any key, then **Plugin settings ▸ Icon pack**, and pick a pack.
  Every key changes at once.
- **Install**: click **Add a pack (.zip)** there and choose the file you downloaded.
- **Make your own**: click **Create my pack**. You get a folder with every icon as an SVG file:
  change the images you want in any drawing program, then click **Refresh**. No code needed.
- **Find more, share yours**: packs of the community are on the
  [Icon packs page](https://jaipasdblazz.github.io/BananaDeck/packs.html). **Share this pack** makes
  the `.zip` to send.

[ICON_PACKS.md](../ICON_PACKS.md) explains the images, the colors, the names of the icons and how to
share a pack.

---

## Plugin settings

At the bottom of the settings of any key. They apply to the whole plugin.

| Setting | Role |
|---|---|
| **Icon pack** | Images of the icons, on every page. See [Icon packs](#icon-packs). |
| **BlueBerry ▸ Address** | Where Blender is. Default: `ws://127.0.0.1:17112`. **Test** connects to it right away. |
| **Stream Decks with the Blender pages** | Uncheck a Stream Deck to leave it alone: no page is created or shown on it. |
| **Switch pages when the mode changes** | Turn it off to change pages yourself, for editors too. |
| **Also for the editor under the mouse** | Turn it off to follow the modes only. |
| **Profile** | Name of the profile. Default: `Blender`. |
| **Use the pages installed from Blender** | Elgato app, once you installed pages from Blender: uncheck it to go back to the pages of the plugin. |
| **Pages per mode** | Page of each mode. A mode without a page stays on the current one. **Sculpt: mask tools** is the page of the mask tools; on **Follow mode**, they keep the Sculpt page. |
| **Pages per editor** | Page of each editor, or **Follow mode**. |
| **Keystrokes sent through** | Linux only: see [Linux desktops](#linux-desktops). |
| **Plugin log** | Path of the log file, with a button to copy it. |

---

## Linux desktops

There is one plugin for every Linux desktop. Only **real keystrokes** (Toggle mode, Shortcut by
default, key combinations of a Dial) depend on it: the plugin looks at your session and picks the way
to send them.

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

With the portal, the desktop asks for permission at the first keystroke, again each time the plugin
starts. When a keystroke cannot be sent, the key shows an alert.

Everything else goes through the add-on and works the same everywhere: page changes, live values, the
keys of a chosen mode, Brush, Operator, Radial Control, Run custom script, Slot and dials that adjust
a value. A **Shortcut** key set to **In Blender** does too, except during a move.

---

## Updating

Install the new version over the old one, in the same way. Your pages are kept.

⚠️ **With OpenDeck, do not remove the plugin first**: removing a plugin erases its keys from your
pages. If you already did, quit OpenDeck before installing again.

---

## Troubleshooting

| Problem | What to check |
|---|---|
| Keys show “offline” | Blender is open with the add-on enabled, and its **Network** panel (3D View ▸ **N** ▸ **BlueBerry**) says **Online**. The port must match **BlueBerry ▸ Address** in the plugin settings. |
| The page does not change | **Switch pages when the mode changes** is on, and your Stream Deck is checked in **Plugin settings**. |
| Toggle mode or a shortcut does nothing | Blender must be the window in front. On macOS, allow the Stream Deck app in **System Settings ▸ Privacy & Security ▸ Accessibility**. On Linux with Wayland, accept the remote control request of your desktop if there is one, and see [Linux desktops](#linux-desktops). |
| A key shows an alert | Blender refused the command. The reason is in the log. |

**Logs**: `logs/banana-deck.log` in the folder of the installed plugin (its path is shown in
**Plugin settings**). OpenDeck also keeps
`~/.local/share/opendeck/logs/plugins/jaipasdblazz.banana-deck.sdPlugin.log`.

---

## Contributing

Bug reports, ideas and pull requests are welcome. [CONTRIBUTING.md](../CONTRIBUTING.md) explains how the
code is organized, how to build and test it, and how versions are published. Changes are listed in
[CHANGELOG.md](../CHANGELOG.md).

A question, or something to show? Come to the [BananaDeck Discord](https://discord.gg/JpmWuTXefY).

Found a security problem? Please report it privately: see [SECURITY.md](../SECURITY.md).

To write your own client for Blender instead of a Stream Deck plugin, see the
[API of BlueBerry](https://github.com/JaiPasDBlaZz/BlueBerry/blob/main/docs/API.md).

## License

GPL-3.0-or-later, see [LICENSE](../LICENSE). Like Blender, any modified version you distribute must
stay open source.

The logos, the share image and the banana models are not free: they belong to JaiPasDBlaZz, all
rights reserved, see [LICENSE-ARTWORK.txt](../LICENSE-ARTWORK.txt). A modified version you distribute
must replace them and take another name.

The icons of the keys and the icon packs that come with the plugin are in the public domain (CC0
1.0, see [LICENSE-CC0.txt](../LICENSE-CC0.txt)). The list of both is in
[assets/README.md](../assets/README.md).

Blender is a registered trademark of the Blender Foundation; Stream Deck and
Elgato are trademarks of Corsair. This project is not affiliated with either.
