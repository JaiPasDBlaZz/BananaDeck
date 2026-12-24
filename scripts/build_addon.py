#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 jaipasdblazz
# SPDX-License-Identifier: GPL-3.0-or-later
"""Build the BananaDeck add-on for Blender: BlueBerry, the bridge, with `addon/integration/`.

    python3 scripts/build_addon.py [--blueberry <clone of BlueBerry>]
                                   [--plugin-package <jaipasdblazz.banana-deck.streamDeckPlugin>]
                                   [--blender <path to the Blender executable>]
                                   [--repository <folder>]
    python3 scripts/build_addon.py --dev <folder> [--blueberry <clone of BlueBerry>]

It writes `dist/BananaDeck-addon-<v>.zip` (id `bananadeck`): the artist drops this .zip into
Blender, then clicks “Install everything”.

The add-on is made of two repositories:
  - the bridge: the `blueberry/` package of BlueBerry, taken as it is (`--blueberry`, otherwise
    the clone next to this one, `../BlueBerry`);
  - what this repository adds: `addon/integration/`, which becomes the `integration`
    sub-package of the bridge, and `addon/blender_manifest.toml`, which replaces its manifest.
Nothing else differs: a change to the bridge reaches BlueBerry and BananaDeck alike.

Steps:
  1. read the version in `addon/blender_manifest.toml`; BlueBerry and the plugin package must
     carry the same one
  2. find the plugin package: `--plugin-package`, otherwise `dist/` of this repository. It is
     the package built by the CI (Windows, macOS, Linux binaries); the “Install everything”
     button uses it without downloading or building anything
  3. copy the sources to a temporary folder (no repository is modified)
  4. `blender --command extension build` then `validate`, with the tools of BlueBerry
     (`tools/build_release.py` there: it also finds Blender, see its help)
  5. `--repository`: copy the .zip file to that folder (it may be `dist` itself) and write its
     `index.json`. Attached to a GitHub release with the .zip file, it makes the release an
     extensions repository: Blender offers and installs the updates of an add-on installed
     from it (see addon/integration/updates.py). Older .zip files are removed from the folder.

`--dev` builds nothing: it makes `<folder>/bananadeck`, a folder of links to the sources of both
repositories, laid out like the add-on. Blender runs it as it is (a local repository of
extensions that points to `<folder>`), and an edit in either repository is live.

The add-on must embed a plugin of the same version: the installer only replaces an installed
plugin by a newer one, so a new add-on with an unchanged plugin version would leave the old
plugin in place.
"""

from __future__ import annotations

import argparse
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import tomllib
import zipfile
from collections.abc import Iterable
from pathlib import Path
from types import ModuleType

ROOT = Path(__file__).resolve().parents[1]
ADDON = ROOT / "addon"
INTEGRATION = "integration"  # the name the bridge looks for (blueberry/core/integration.py)
MANIFEST = "blender_manifest.toml"
PLUGIN_PACKAGE = "jaipasdblazz.banana-deck.streamDeckPlugin"
ZIP_NAME = "BananaDeck-addon-{}.zip"
RELEASES_URL = "https://github.com/JaiPasDBlaZz/BananaDeck/releases/latest"
BLUEBERRY_URL = "https://github.com/JaiPasDBlaZz/BlueBerry"


def default_blueberry() -> Path:
    """The clone of BlueBerry: the `BLUEBERRY` variable, otherwise next to this repository."""
    return Path(os.environ.get("BLUEBERRY") or ROOT.parent / "BlueBerry")


def bridge_tools(blueberry: Path) -> ModuleType:
    """`tools/build_release.py` of the clone of BlueBerry, as a module."""
    script = blueberry / "tools" / "build_release.py"
    if not script.is_file():
        sys.exit(
            f"BlueBerry not found at {blueberry}: clone {BLUEBERRY_URL} next to this "
            "repository, or pass --blueberry <folder>"
        )
    if str(script.parent) not in sys.path:
        sys.path.insert(0, str(script.parent))  # it imports its neighbours
    spec = importlib.util.spec_from_file_location("blueberry_build_release", script)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    if not hasattr(module, "stage") or (module.PACKAGE / INTEGRATION).exists():
        sys.exit(
            f"{blueberry} is a version of BlueBerry that still holds the Stream Deck part: "
            "update it (git pull)"
        )
    return module


def manifest() -> dict[str, object]:
    return tomllib.loads((ADDON / MANIFEST).read_text(encoding="utf-8"))


def version() -> str:
    """Version of the add-on: its manifest holds it."""
    return str(manifest()["version"])


def default_plugin_package() -> Path | None:
    """The plugin package in `dist/` of this repository."""
    candidate = ROOT / "dist" / PLUGIN_PACKAGE
    return candidate if candidate.is_file() else None


def plugin_version(package: Path) -> str | None:
    """`Version` in the manifest of a .streamDeckPlugin package."""
    try:
        with zipfile.ZipFile(package) as archive:
            for name in archive.namelist():
                if name.endswith(".sdPlugin/manifest.json"):
                    found = json.loads(archive.read(name).decode("utf-8-sig")).get("Version")
                    return str(found) if found else None
    except (OSError, ValueError, zipfile.BadZipFile):
        pass
    return None


def same_version(addon: str, plugin: str | None) -> bool:
    """'0.2.0' and '0.2.0.0' are the same: Elgato versions have a fourth number."""

    def key(text: str) -> list[str]:
        parts = text.strip().removeprefix("v").split(".")
        while len(parts) > 1 and parts[-1] == "0":
            parts.pop()
        return parts

    return plugin is not None and key(addon) == key(plugin)


def stage(bridge: ModuleType, target: Path, embedded: Iterable[Path] = ()) -> None:
    """Copy the sources of the add-on to `target`, with the plugin packages to embed."""
    bridge.stage(target)
    shutil.copytree(
        ADDON / INTEGRATION,
        target / INTEGRATION,
        ignore=shutil.ignore_patterns("__pycache__", "*.streamDeckPlugin"),
    )
    shutil.copy2(ADDON / MANIFEST, target / MANIFEST)
    for package in embedded:
        shutil.copy2(package, target / INTEGRATION / package.name)
        print(f"plugin embedded: {package}")


def bridge_differences(bridge: ModuleType, built: Path) -> list[str]:
    """Files that break the rule “BananaDeck = BlueBerry + `integration/`”.

    Outside `integration/`, the .zip file must hold the bridge of the clone, byte for byte.
    Only the manifest differs.
    """
    with tempfile.TemporaryDirectory() as tmp:
        bridge.stage(Path(tmp) / "bridge")
        ours = {
            path.relative_to(Path(tmp) / "bridge").as_posix(): path.read_bytes()
            for path in (Path(tmp) / "bridge").rglob("*")
            if path.is_file()
        }
    ours.pop(MANIFEST, None)
    with zipfile.ZipFile(built) as archive:
        theirs = {
            name: archive.read(name)
            for name in archive.namelist()
            if not name.endswith("/")
            and not name.startswith(f"{INTEGRATION}/")
            and name != MANIFEST
        }
    return sorted(n for n in ours.keys() | theirs.keys() if ours.get(n) != theirs.get(n))


def dev_tree(bridge: ModuleType, folder: Path) -> Path:
    """`<folder>/bananadeck`: links to the sources of both repositories, laid out like the
    add-on. Made again from scratch each time."""
    target = folder / str(manifest()["id"])
    if target.exists():
        for entry in target.iterdir():
            if not entry.is_symlink():
                sys.exit(f"{target} holds {entry.name}, which this script did not make: remove it")
        shutil.rmtree(target)
    target.mkdir(parents=True)
    skipped = {"__pycache__", "tests", MANIFEST, INTEGRATION}
    for entry in sorted(bridge.PACKAGE.iterdir()):
        if entry.name not in skipped:
            (target / entry.name).symlink_to(entry, target_is_directory=entry.is_dir())
    (target / INTEGRATION).symlink_to(ADDON / INTEGRATION, target_is_directory=True)
    (target / MANIFEST).symlink_to(ADDON / MANIFEST)
    return target


def _blender(bridge: ModuleType, given: Path | None) -> list[str]:
    if given is not None:
        if not given.is_file():
            sys.exit(f"Blender not found: {given}")
        return [str(given)]
    found, tried = bridge.find_blender(ROOT)
    if found is None:
        sys.exit(
            "Blender not found. Locations tried:\n  - "
            + "\n  - ".join(tried)
            + "\nPass --blender <path> or set BLENDER_BIN."
        )
    command: list[str] = found
    return command


def main() -> None:
    parser = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawTextHelpFormatter
    )
    parser.add_argument(
        "--blueberry", type=Path, help="clone of BlueBerry (otherwise: BLUEBERRY, ../BlueBerry)"
    )
    parser.add_argument(
        "--plugin-package", type=Path, help=".streamDeckPlugin package of the plugin to embed"
    )
    parser.add_argument("--blender", type=Path, help="Blender executable (otherwise: search)")
    parser.add_argument(
        "--repository",
        type=Path,
        help="folder that gets the .zip file and the index.json listing it: attached to\n"
        "the GitHub release, they make it an extensions repository",
    )
    parser.add_argument(
        "--dev", type=Path, help="build nothing: make <folder>/bananadeck, links to the sources"
    )
    args = parser.parse_args()

    bridge = bridge_tools((args.blueberry or default_blueberry()).resolve())
    current = version()
    if bridge.version() != current:
        sys.exit(
            f"the add-on is v{current} and BlueBerry is v{bridge.version()} ({bridge.ROOT}): "
            "they are published together, with the same number. Check out the same version"
        )
    if args.dev is not None:
        print(f"Add-on sources linked: {dev_tree(bridge, args.dev.resolve())}")
        return

    package = args.plugin_package or default_plugin_package()
    if package is None or not package.is_file():
        sys.exit(
            f"plugin package not found: {package or ROOT / 'dist' / PLUGIN_PACKAGE}. Pass "
            f"--plugin-package <{PLUGIN_PACKAGE}> (download it from {RELEASES_URL})"
        )
    embedded_version = plugin_version(package)
    if not same_version(current, embedded_version):
        sys.exit(
            f"the add-on is v{current} and the plugin package is v{embedded_version}: "
            "they must be the same, or an update of the add-on would leave the old plugin "
            "installed (the installer only replaces it by a newer version)"
        )
    blender = _blender(bridge, args.blender)
    print(f"Blender : {' '.join(blender)}")
    print(f"BlueBerry : {bridge.ROOT}")
    print(f"Release v{current}")

    dist = ROOT / "dist"
    dist.mkdir(exist_ok=True)
    zip_path = dist / ZIP_NAME.format(current)
    # Inside the repository: the Flatpak sandbox only sees this folder.
    with tempfile.TemporaryDirectory(prefix=".build-", dir=dist) as tmp:
        # The add-on looks for this exact name, whatever the given file is called.
        embedded = Path(shutil.copy2(package, Path(tmp) / PLUGIN_PACKAGE))
        source = Path(tmp) / "bananadeck"
        stage(bridge, source, [embedded])
        bridge.build(source, zip_path, blender, ROOT)
    if different := bridge_differences(bridge, zip_path):
        sys.exit("the add-on does not hold the bridge as it is: " + ", ".join(different))
    print("\nSame bridge as BlueBerry")
    print(f"\nExtension ready: {zip_path}  ({zip_path.stat().st_size // 1024} KB)")
    if args.repository is not None:
        bridge.write_repository(
            args.repository,
            [zip_path],
            blender,
            root=ROOT,
            patterns=(ZIP_NAME,),
            minimum=str(manifest()["blender_version_min"]),
        )


if __name__ == "__main__":
    main()
