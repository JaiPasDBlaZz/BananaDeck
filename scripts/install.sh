#!/bin/sh
# Builds the plugin and installs it into the local host, without restarting the host.
#
#   sh scripts/install.sh            # build release
#   sh scripts/install.sh --debug    # debug build (faster)
#
# Linux: OpenDeck (~/.config/opendeck/plugins), reloaded over D-Bus.
#        NEVER relaunch the `opendeck` binary while it runs: that restarts the app.
# macOS: Elgato app (~/Library/Application Support/com.elgato.StreamDeck/Plugins),
#        to restart by hand (or `streamdeck restart` with the Elgato CLI).
# Windows: see scripts/install.ps1.
set -eu

cd "$(dirname "$0")/.."
ID=jaipasdblazz.banana-deck.sdPlugin
# Identifiers used before BananaDeck, the latest first: an installed copy is migrated.
OLD_IDS="jaipasdblazz.blend-my-deck com.jaipasdblazz.b3d-st"
SRC="plugin/$ID"

PROFILE=release
FLAG=--release
if [ "${1:-}" = "--debug" ]; then PROFILE=debug; FLAG=; fi
cargo build $FLAG

case "$(uname -s)" in
Linux)
	BIN="bin/banana-deck-linux-$(uname -m)"
	ROOT="${XDG_CONFIG_HOME:-$HOME/.config}/opendeck/plugins"
	;;
Darwin)
	BIN=bin/banana-deck-macos
	ROOT="$HOME/Library/Application Support/com.elgato.StreamDeck/Plugins"
	;;
*)
	echo "Unsupported OS: $(uname -s)" >&2
	exit 1
	;;
esac

# OpenDeck: the old plugin may already be uninstalled while keys still point to it.
MIGRATE=
for OLD in $OLD_IDS; do
	if [ -e "$ROOT/$OLD.sdPlugin" ]; then
		MIGRATE=1
	elif [ "$(uname -s)" = Linux ] && grep -rqsF "$OLD.sdPlugin" "$ROOT/../profiles"; then
		MIGRATE=1
	fi
done
if [ "$(uname -s)" = Linux ] && [ -n "$MIGRATE" ] && pgrep -x opendeck >/dev/null; then
	echo "The plugin has a new identifier and your keys must be moved to it." >&2
	echo "Quit OpenDeck (tray icon, Quit), run this script again, then start OpenDeck." >&2
	exit 1
fi

# Plugin removed from OpenDeck's window while it runs: its keys are erased in memory, and
# each page would be saved empty once shown. Quitting keeps the pages on disk.
if [ "$(uname -s)" = Linux ] && [ ! -e "$ROOT/$ID" ] && grep -rqsF "$ID" "$ROOT/../profiles" && pgrep -x opendeck >/dev/null; then
	echo "The plugin was removed while OpenDeck runs: installing now would empty your pages." >&2
	echo "Quit OpenDeck (tray icon, Quit), run this script again, then start OpenDeck." >&2
	exit 1
fi

mkdir -p "$SRC/bin"
install -m 755 "target/$PROFILE/banana-deck" "$SRC/$BIN"
DEST="$ROOT/$ID"
mkdir -p "$ROOT"
rm -rf "$DEST"
cp -R "$SRC" "$DEST"
echo "Installed: $DEST"

if [ -n "$MIGRATE" ]; then
	if [ "$(uname -s)" = Linux ]; then
		# Keys, plugin settings and old plugin folder; originals go to the backup folder.
		CONFIG="$(dirname "$ROOT")"
		BACKUP="$CONFIG/bananadeck-migration-$(date +%Y%m%d-%H%M%S)"
		mkdir -p "$BACKUP"
		[ ! -d "$CONFIG/profiles" ] || cp -R "$CONFIG/profiles" "$BACKUP/profiles"
		for OLD in $OLD_IDS; do
			[ ! -d "$CONFIG/profiles" ] || find "$CONFIG/profiles" -type f -name '*.json' \
				-exec sed -i "s/$(echo "$OLD" | sed 's/\./\\./g')/${ID%.sdPlugin}/g" {} +
			SETTINGS="$CONFIG/settings/$OLD.sdPlugin.json"
			if [ -f "$SETTINGS" ]; then
				cp "$SETTINGS" "$BACKUP/"
				if [ -e "$CONFIG/settings/$ID.json" ]; then
					rm "$SETTINGS"
				else
					mv "$SETTINGS" "$CONFIG/settings/$ID.json"
				fi
			fi
			[ ! -e "$ROOT/$OLD.sdPlugin" ] || mv "$ROOT/$OLD.sdPlugin" "$BACKUP/"
		done
		echo "Keys and settings moved to the new identifier. Backup: $BACKUP"
	else
		for OLD in $OLD_IDS; do rm -rf "${ROOT:?}/$OLD.sdPlugin"; done
		echo "Old plugin removed. Its keys no longer work: use the profiles bundled with the new one."
	fi
fi

if [ "$(uname -s)" = Linux ]; then
	if pgrep -x opendeck >/dev/null; then
		busctl --user -- call me.amankhanna.opendeck.SingleInstance /me/amankhanna/opendeck/SingleInstance \
			org.SingleInstance.DBus ExecuteCallback ass 3 opendeck --reload-plugin "$ID" /
		echo "Plugin reloaded in OpenDeck."
	else
		echo "OpenDeck is not running: the plugin will be loaded on its next start."
	fi
else
	echo "Restart the Stream Deck app to load the plugin."
fi
