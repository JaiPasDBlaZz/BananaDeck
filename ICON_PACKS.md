# Icon packs

An icon pack changes the icons of the keys. It is a folder of images: no code, no tool to install.
Each image has the name of the icon it replaces, and an icon the pack does not have keeps its
built-in drawing. One pack is used on every page.

BananaDeck comes with two styles: **Built-in** (line icons) and **Banana** (the same drawings in
the two yellows of the logo).

- [Switch packs](#switch-packs)
- [Install a pack](#install-a-pack)
- [Make your own pack](#make-your-own-pack)
- [Share a pack](#share-a-pack)
- [Names of the icons](#names-of-the-icons)
- [When something goes wrong](#when-something-goes-wrong)

## Switch packs

1. In the Stream Deck app or in OpenDeck, click any BananaDeck key to open its settings.
2. At the bottom, open **Plugin settings**.
3. Under **Icon pack**, pick a pack.

Every key changes at once, even when Blender is closed. Pick **Built-in** to go back to the line
icons. The choice is kept when the plugin restarts and when it is updated.

## Install a pack

Packs made by the community are on the
[Icon packs page](https://jaipasdblazz.github.io/BananaDeck/packs.html) of the website. A pack you
downloaded is a `.zip` file. Do not unzip it.

1. Open **Plugin settings ▸ Icon pack**.
2. Click **Add a pack (.zip)** and choose the file.

The pack is added to the list and used right away. You can also click **Open the folder** and drop
the `.zip`, or the unzipped folder, there yourself, then click **Refresh**.

Packs are kept outside the plugin, so an update does not remove them:

| System | Folder |
|---|---|
| Linux | `~/.local/share/banana-deck/icon-packs` |
| macOS | `~/Library/Application Support/banana-deck/icon-packs` |
| Windows | `%APPDATA%\banana-deck\icon-packs` |

To remove a pack, delete its folder or its `.zip` there.

## Make your own pack

1. Open **Plugin settings ▸ Icon pack** and click **Create my pack**. A folder named `my-pack`
   opens. It holds every built-in icon as an SVG file, and your pack is already in use.
2. Change the images you want with any drawing program: Inkscape, Illustrator, Figma, Affinity,
   Krita… Keep the file names.
3. Delete the images you did not change, if you like: a missing icon keeps the built-in drawing.
4. Click **Refresh** to see your changes on the keys.

A pack looks like this:

```text
my-pack/
  pack.json         name, author and license of the pack
  bevel.svg         replaces the icon named "bevel"
  save.png
  mode-sculpt.svg   icon of the Sculpt mode key
  keys/
    undo.png        covers the whole key of the "undo" icon
```

### Images

- **SVG or PNG.** An SVG stays sharp at any size and is the best choice. For a PNG, use a square
  image of 144 × 144 pixels or more, with a transparent background.
- **Square.** An image that is not square is centered, not stretched.
- **Leave room.** The icon is drawn small (about a third of the key), above the name of the key.
  Simple shapes and thick lines read best.
- **Size.** An SVG can weigh up to 256 KB, a PNG up to 512 KB.

### Colors

A key gives its icon a color: blue for operators, the color of the mode for brushes and Mode keys,
grey for shortcuts. In an SVG, write `currentColor` where you want that color:

```xml
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"
     fill="none" stroke="currentColor" stroke-width="2">
  <path d="M4 20V10l6-6h10"/>
</svg>
```

Any other color is kept as you drew it. The files made by **Create my pack** use `currentColor`
everywhere; the Banana pack uses its own yellows, and `currentColor` for the line of the Mode icons.

A PNG always keeps its own colors.

### Whole-key images

An image placed in a `keys` folder covers the whole key instead of its icon. The name of the key
and its caption are written over it, on a dark veil at the bottom, so keep the important part of
the picture in the top two thirds.

### Name, author, license

`pack.json` is a small text file. Every line is optional:

```json
{
  "name": "Neon",
  "author": "Your name",
  "license": "CC BY 4.0",
  "description": "Bright icons for dark rooms."
}
```

Without it, the pack has the name of its folder.

### What a pack does not change

- The name and the caption of a key, its background and its outline.
- Keys that show text instead of an icon: axes (X, Y, Z), Shift, Ctrl, Alt, views of the numeric
  keypad, live values of dials and Radial Control keys.
- The preview of a brush, when the key shows it.
- An icon you chose yourself in the settings of a key stays the icon of that key; the pack gives it
  its image.

## Share a pack

1. Fill in `pack.json`: your name and a license. Packs of the website are shared under
   [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/): anyone can use and change the pack,
   and must name you.
2. Choose your pack in **Plugin settings ▸ Icon pack**, then click **Share this pack**. A folder
   opens with the `.zip`. It holds only the icons you changed: the others keep the built-in drawing
   for everyone who uses your pack. The settings tell you if your name or the license is missing.
3. Post the file on the [BananaDeck Discord](https://discord.gg/JpmWuTXefY).

Once checked, the pack joins the
[Icon packs page](https://jaipasdblazz.github.io/BananaDeck/packs.html) of the website, with your
name on it. [This list](https://github.com/JaiPasDBlaZz/jaipasdblazz.github.io/blob/main/packs/README.md) says what is checked. Packs the community likes can
also ship with BananaDeck.

Only share images you made, or that their license lets you share. You can also send the `.zip` to
a friend directly: they add it with **Add a pack (.zip)**.

## Names of the icons

An image must have one of these names (plus `.svg` or `.png`). Capital letters do not matter.

| | | |
|---|---|---|
| `move` Move | `rotate` Rotate | `scale` Scale |
| `dup` Duplicate | `del` Delete | `esc` Cancel action |
| `apply` Apply | `origin` Origin | `snap` Snap |
| `prop` Proportional | `mirror` Mirror | `cube` Cube |
| `zin` Zoom + | `zout` Zoom − | `frame` Frame selected |
| `frameall` Frame all | `full` Fullscreen | `xray` X-ray |
| `cam` Camera | `local` Local view | `solid` Solid |
| `wire` Wireframe | `render` Rendered | `overlay` Overlays |
| `loopcut` Loop cut | `bevel` Bevel | `add` Add |
| `addmesh` Add mesh | `select` Select | `extrude` Extrude |
| `inset` Inset | `knife` Knife | `subdiv` Subdivide |
| `merge` Merge | `fillf` Fill face | `vert` Vertices |
| `edge` Edges | `face` Faces | `draw` Draw |
| `clay` Clay Strips | `crease` Crease | `inflate` Inflate |
| `grab` Grab | `pinch` Pinch | `smooth` Smooth |
| `scrape` Scrape | `mask` Mask | `invmask` Invert mask |
| `clearmask` Clear mask | `voxel` Voxel size | `remesh` Remesh |
| `snake` Snake Hook | `flatten` Flatten | `layer` Layer |
| `facesets` Face Sets | `pen` Ink Pen | `pencil` Pencil |
| `marker` Marker | `air` Airbrush | `eraser` Eraser |
| `wheel` Tool wheel | `layers` Layers | `newlayer` New layer |
| `line` Straight line | `join` Join | `curve` Stroke type |
| `poly` Poly build | `menu` Menu Draw | `bucket` Fill |
| `onion` Onion skin | `save` Save | `undo` Undo |
| `redo` Redo | `play` Play | `script` Script |
| `key` Keyframe | `search` Search | `size` Size |
| `strength` Strength | `bone` Mirror bone | `reset` Reset position |
| `paste` Paste pose | `pastemir` Paste mirrored | `hide` Hide bones |
| `hier` Parent bone | `drop` Paint | `blur` Blur |
| `avg` Average | `smear` Smear | `grad` Gradient |
| `pick` Sample | `norm` Normalize | `vgroup` Active group |
| `stamp` Clone | `stencil` Stencil mask | `ptsel` Points |
| `strokesel` Strokes | `dissolve` Dissolve | `separate` Separate |
| `simplify` Simplify | `cyclic` Cyclic | `palette` Palette |
| `lmerge` Merge layers | `playrev` Play reverse | `fnext` Frame +1 |
| `fprev` Frame −1 | `jstart` Start | `jend` End |
| `knext` Next key | `kprev` Previous key | `kdel` Delete key |
| `rec` Auto-key | `node` Add node | `ngroup` Group |
| `nungroup` Ungroup | `nframe` Node frame | `mute` Mute |
| `unwrap` Unwrap | `smartuv` Smart UV | `seam` Seam |
| `noseam` Clear seam | `pack` Pack | `sync` Sync selection |
| `selall` Select all | `desel` Deselect | `circsel` Circle select |
| `pivot` Pivot | `joinobj` Join | `parent` Parent |
| `modsub` Subdivision 1 | `open` Open | `pie` Switch mode |
| `copy` Copy pose | `mode-object` Object mode | `mode-edit` Edit mode |
| `mode-sculpt` Sculpt mode | `mode-pose` Pose mode | `mode-weight` Weight mode |
| `mode-vertex` Vertex mode | `mode-texture` Texture mode | `mode-particles` Particles mode |
| `mode-curves-sculpt` Curves Sculpt mode | `mode-gp-draw` GP Draw mode | `mode-gp-edit` GP Edit mode |
| `mode-gp-sculpt` Sculpt GP mode | `mode-gp-weight` Weight GP mode | `mode-gp-vertex` Vertex GP mode |
| `editor` Editor | `editor-view3d` 3D Viewport | `editor-nodes` Node Editor |
| `editor-geometry` Geometry Node Editor | `editor-compositor` Compositor | `editor-shader` Shader Editor |
| `editor-texture` Texture Node Editor | `editor-project` Project Settings | `editor-image` Image Editor |
| `editor-uv` UV Editor | `editor-sequencer` Video Sequencer | `editor-clip` Movie Clip Editor |
| `editor-dopesheet` Dope Sheet | `editor-timeline` Timeline | `editor-graph` Graph Editor |
| `editor-drivers` Drivers | `editor-nla` Nonlinear Animation | `editor-text` Text Editor |
| `editor-console` Python Console | `editor-info` Info | `editor-outliner` Outliner |
| `editor-properties` Properties | `editor-files` File Browser | `editor-assets` Asset Browser |
| `editor-spreadsheet` Spreadsheet | `editor-preferences` Preferences |

The key picks its icon from its action: a Shortcut key set to Ctrl S shows `save`, an Operator key
set to `mesh.bevel` shows `bevel`, a brush named “Clay Strips” shows `clay`, the Editor key shows
the `editor-…` icon of the editor under the mouse. **Icon ▸ Choose an icon**, in the settings of a
key, shows every icon with its name and the image of the pack in use.

## When something goes wrong

| Problem | What to check |
|---|---|
| My image does not show | Its name must be in the list above, and the file must end with `.svg` or `.png`. Click **Refresh** after a change. |
| “Files of this pack not used” | Open that line under the list of packs: it names each file and says why. |
| My SVG is empty or incomplete | Only drawing elements are kept: shapes, paths, groups, gradients, clip paths, masks, text. Scripts, animations, links and images loaded from the web are removed. Convert text to paths, and embed pictures in the file. |
| My SVG is not in the color of the key | Use `currentColor` as its stroke or fill color. |
| Colors look right on OpenDeck but not in the Elgato app | Keep to plain fills and strokes: filters and CSS styles are not drawn the same everywhere. |
| The pack is not in the list | It must be a folder, or a `.zip`, directly in the packs folder (**Open the folder**). |
