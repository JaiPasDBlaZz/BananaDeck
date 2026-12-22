# Assets

Everything made for BananaDeck that is not loaded by the plugin itself: sources and logos. Nothing here is read by the code, so it is safe to add,
rename or reorganize.

## `banana/`

The banana of the logo, as a Blender model.

- `banana-quads.blend`: the reference model, by JaiPasDBlaZz. All quads (845 faces, 847 vertices),
  colored with the "Banana peel" material. The `banana.glb` of the website comes from an earlier save of this model.
- `drafts/banana-triangles.blend` and `drafts/banana-triangles.glb`: the first version, in triangles
  (1640 faces).
- `drafts/banana-quads-early.blend`: an earlier save of the reference model, by JaiPasDBlaZz.
- `drafts/banana-quads-auto.blend`: the same draft converted to quads automatically (800 quads and
  2 n-gons), before the reference model replaced it.

## `logo/`

- `bananadeck.svg`: the logo, a banana on a dark key. The favicon of the website is the same file.
- `banana-key.png`: the logo as the plugin draws it on a free key.

## `share.png`

The banner at the top of the README: the share image of the website, by JaiPasDBlaZz.

## License of the drawings and models

Everything drawn or modeled for BananaDeck is by JaiPasDBlaZz, who places it in the public domain:
CC0 1.0 Universal, see [LICENSE-CC0.txt](../LICENSE-CC0.txt). The code stays under GPL-3.0-or-later.

- **Logos**: `assets/logo/bananadeck.svg`, `assets/logo/banana-key.png`, `assets/share.png`, and the icon of the plugin,
  `plugin/jaipasdblazz.banana-deck.sdPlugin/imgs/icon.png` and `icon@2x.png`.
- **Icons of the keys**: the other images of `plugin/jaipasdblazz.banana-deck.sdPlugin/imgs/`, and
  the drawings of the built-in icons written in `src/icons/catalog.rs`.
- **Icon packs that come with the plugin**: `plugin/jaipasdblazz.banana-deck.sdPlugin/icon-packs/`.
  Their `pack.json` says CC BY 4.0, the license every pack of the gallery carries: CC0 comes on top
  of it, so you may also use them without naming the author.
- **Banana models**: everything in `assets/banana/`.

CC0 covers the drawings and the models, not the name: it gives no right to present another project
as BananaDeck. Packs and pages made by other people keep their own license.
