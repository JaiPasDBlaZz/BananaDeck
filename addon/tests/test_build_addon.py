# SPDX-FileCopyrightText: 2026 jaipasdblazz
# SPDX-License-Identifier: GPL-3.0-or-later
"""Assembling the add-on from the two repositories with scripts/build_addon.py."""

from __future__ import annotations

import importlib.util
import json
import os
import pathlib
import re
import shutil
import sys
import tomllib
import zipfile
from types import ModuleType

import pytest

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_BLUEBERRY = pathlib.Path(os.environ.get("BLUEBERRY") or _ROOT.parent / "BlueBerry")


def _load() -> ModuleType:
    spec = importlib.util.spec_from_file_location("build_addon", _ROOT / "scripts/build_addon.py")
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.fixture
def ba() -> ModuleType:
    return _load()


@pytest.fixture
def bridge(ba: ModuleType) -> ModuleType:
    return ba.bridge_tools(_BLUEBERRY)


def _zip(folder: pathlib.Path, name: pathlib.Path) -> pathlib.Path:
    return pathlib.Path(shutil.make_archive(str(name), "zip", folder))


def test_blueberry_is_looked_for_next_to_this_repository(
    ba: ModuleType, tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("BLUEBERRY", raising=False)
    assert ba.default_blueberry() == _ROOT.parent / "BlueBerry"
    monkeypatch.setenv("BLUEBERRY", str(tmp_path))
    assert ba.default_blueberry() == tmp_path
    with pytest.raises(SystemExit, match="BlueBerry not found"):
        ba.bridge_tools(tmp_path)


def test_a_blueberry_that_still_holds_the_stream_deck_part_is_refused(
    ba: ModuleType, tmp_path: pathlib.Path
) -> None:
    tools = tmp_path / "tools"
    tools.mkdir()
    (tools / "build_release.py").write_text("def find_blender(): ...\n", encoding="utf-8")
    with pytest.raises(SystemExit, match="update it"):
        ba.bridge_tools(tmp_path)


def test_default_plugin_package_is_the_one_in_dist(
    ba: ModuleType, tmp_path: pathlib.Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr(ba, "ROOT", tmp_path)
    assert ba.default_plugin_package() is None
    package = tmp_path / "dist" / ba.PLUGIN_PACKAGE
    package.parent.mkdir()
    package.write_bytes(b"")
    assert ba.default_plugin_package() == package


def test_stage_is_the_bridge_plus_the_integration(
    ba: ModuleType, bridge: ModuleType, tmp_path: pathlib.Path
) -> None:
    package = tmp_path / ba.PLUGIN_PACKAGE
    package.write_bytes(b"plugin")
    target = tmp_path / "staged"
    ba.stage(bridge, target, [package])
    assert (target / "bridge" / "engine.py").is_file()
    assert (target / "integration" / "installer" / "plan.py").is_file()
    assert (target / "integration" / "logo.png").is_file()
    assert (target / "integration" / ba.PLUGIN_PACKAGE).read_bytes() == b"plugin"
    assert not (target / "tests").exists()
    assert not list(target.rglob("__pycache__"))
    manifest = tomllib.loads((target / "blender_manifest.toml").read_text(encoding="utf-8"))
    assert manifest["id"] == "bananadeck" and manifest["name"] == "BananaDeck"
    assert manifest["version"] == ba.version()
    assert sorted(manifest["permissions"]) == ["clipboard", "files", "network"]


def test_the_manifest_differs_from_the_bridge_by_what_names_the_addon_only(
    ba: ModuleType, bridge: ModuleType
) -> None:
    """Blender versions, licence, what the build leaves out: the same in both add-ons."""
    ours = ba.manifest()
    theirs = tomllib.loads((bridge.PACKAGE / "blender_manifest.toml").read_text(encoding="utf-8"))
    own = {"id", "name", "tagline", "version", "permissions", "website", "support"}
    assert {k: v for k, v in ours.items() if k not in own} == {
        k: v for k, v in theirs.items() if k not in own
    }
    assert set(theirs["permissions"]) < set(ours["permissions"])


def test_the_addon_holds_the_bridge_as_it_is(
    ba: ModuleType, bridge: ModuleType, tmp_path: pathlib.Path
) -> None:
    """A change to the bridge reaches BlueBerry and BananaDeck: one source, no copied code."""
    ba.stage(bridge, tmp_path / "addon")
    assert ba.bridge_differences(bridge, _zip(tmp_path / "addon", tmp_path / "addon-zip")) == []

    # The check does see a file of the bridge that differs, is missing, or is added.
    (tmp_path / "addon" / "bridge" / "engine.py").write_text("changed")
    (tmp_path / "addon" / "only_here.py").write_text("")
    (tmp_path / "addon" / "operators.py").unlink()
    drifted = _zip(tmp_path / "addon", tmp_path / "drifted")
    assert ba.bridge_differences(bridge, drifted) == [
        "bridge/engine.py",
        "only_here.py",
        "operators.py",
    ]


def test_nothing_of_the_integration_takes_the_place_of_a_file_of_the_bridge(
    ba: ModuleType, bridge: ModuleType
) -> None:
    assert not (bridge.PACKAGE / ba.INTEGRATION).exists()
    assert sorted(p.name for p in ba.ADDON.iterdir() if p.name != "__pycache__") == [
        "blender_manifest.toml", "integration", "tests",
    ]


@pytest.mark.skipif(sys.platform == "win32", reason="links need the developer mode")
def test_dev_tree_links_both_repositories(
    ba: ModuleType, bridge: ModuleType, tmp_path: pathlib.Path
) -> None:
    for _again in range(2):  # made again from scratch
        target = ba.dev_tree(bridge, tmp_path)
    assert target == tmp_path / "bananadeck"
    assert (target / "bridge").resolve() == bridge.PACKAGE / "bridge"
    assert (target / "integration").resolve() == ba.ADDON / "integration"
    assert (target / "blender_manifest.toml").resolve() == ba.ADDON / "blender_manifest.toml"
    assert not (target / "tests").exists()
    (target / "mine.txt").write_text("")
    with pytest.raises(SystemExit, match="mine.txt"):
        ba.dev_tree(bridge, tmp_path)


def _plugin(path: pathlib.Path, version: str) -> pathlib.Path:
    with zipfile.ZipFile(path, "w") as archive:
        archive.writestr(
            "jaipasdblazz.banana-deck.sdPlugin/manifest.json", json.dumps({"Version": version})
        )
    return path


def test_plugin_version_is_read_from_the_package(ba: ModuleType, tmp_path: pathlib.Path) -> None:
    assert ba.plugin_version(_plugin(tmp_path / "p.streamDeckPlugin", "0.2.0.0")) == "0.2.0.0"
    assert ba.plugin_version(tmp_path / "missing.streamDeckPlugin") is None


@pytest.mark.parametrize(
    ("addon", "plugin", "same"),
    [
        ("0.1.0", "0.1.0.0", True),
        ("0.1.0", "0.1.0", True),
        ("0.2.0", "0.1.0.0", False),
        ("0.1.0", "0.1.0.1", False),
        ("0.10.0", "0.1.0.0", False),
        ("0.1.0", None, False),
    ],
)
def test_addon_and_plugin_versions_must_match(
    ba: ModuleType, addon: str, plugin: str | None, same: bool
) -> None:
    assert ba.same_version(addon, plugin) is same


def test_the_addon_the_plugin_and_the_bridge_carry_the_same_version(
    ba: ModuleType, bridge: ModuleType
) -> None:
    """scripts/release.py writes them together: a file it forgets shows here."""
    cargo = tomllib.loads((_ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    plugin = json.loads(
        (_ROOT / "plugin/jaipasdblazz.banana-deck.sdPlugin/manifest.json").read_text("utf-8-sig")
    )
    assert cargo["package"]["version"] == ba.version()
    assert ba.same_version(ba.version(), plugin["Version"])
    assert bridge.version() == ba.version()
    release = (_ROOT / "scripts" / "release.py").read_text(encoding="utf-8")
    assert re.search(r"addon/blender_manifest\.toml", release)
