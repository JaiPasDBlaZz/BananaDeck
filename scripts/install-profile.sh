#!/bin/sh
# Installs the converted Blender profile (#27) into OpenDeck, as a new profile.
#
#   sh scripts/install-profile.sh <device> [name]
#   sh scripts/install-profile.sh sd-XXXXXXXXXXXX "Blender native"
#
# <device>: folder in ~/.config/opendeck/profiles (sd-…). The profile (40 pages) is
# copied into <device>/<name>/; an existing profile with the same name is refused
# (nothing is overwritten). Then: plugin settings, “Profile” field = <name>. OpenDeck may
# need to be restarted by the user to see it.
# These are the Stream Deck XL pages (8 × 4). For another model, do not use this script:
# the plugin writes each missing page itself, adapted to the device (src/layouts.rs).
set -eu

cd "$(dirname "$0")/.."
DEVICE="${1:?missing device (e.g. sd-XXXXXXXXXXXX)}"
NAME="${2:-Blender native}"
SRC="plugin/jaipasdblazz.banana-deck.sdPlugin/profiles/opendeck/Blender"
ROOT="${XDG_CONFIG_HOME:-$HOME/.config}/opendeck/profiles/$DEVICE"
[ -d "$ROOT" ] || { echo "unknown device: $ROOT" >&2; exit 1; }
DEST="$ROOT/$NAME"
[ -e "$DEST" ] && { echo "already exists, nothing overwritten: $DEST" >&2; exit 1; }
mkdir -p "$DEST"
cp "$SRC"/*.json "$DEST/"
echo "Profile installed: $DEST"
