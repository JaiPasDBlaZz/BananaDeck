# SPDX-FileCopyrightText: 2026 jaipasdblazz
# SPDX-License-Identifier: GPL-3.0-or-later
"""Puts `integration/` in the bridge, as the build does: `blueberry.integration` for the tests.

The add-on is BlueBerry with this repository's `addon/integration/` added as a sub-package. The
tests need the sources of BlueBerry: the clone next to this one (`../BlueBerry`), or the folder
named by the `BLUEBERRY` variable.
"""

from __future__ import annotations

import os
import pathlib
import sys

_ADDON = pathlib.Path(__file__).resolve().parents[1]
_BLUEBERRY = pathlib.Path(os.environ.get("BLUEBERRY") or _ADDON.parents[1] / "BlueBerry")

if not (_BLUEBERRY / "blueberry" / "__init__.py").is_file():
    sys.exit(
        f"BlueBerry not found at {_BLUEBERRY}: clone https://github.com/JaiPasDBlaZz/BlueBerry "
        "next to this repository, or set BLUEBERRY to its folder"
    )
if str(_BLUEBERRY) not in sys.path:
    sys.path.insert(0, str(_BLUEBERRY))

import blueberry  # noqa: E402 - after the path above

if str(_ADDON) not in blueberry.__path__:
    blueberry.__path__.append(str(_ADDON))
