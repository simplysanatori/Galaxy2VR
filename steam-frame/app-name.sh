# The one place the app is named. Sourced by every script here.
APP_NAME=${APP_NAME:-"Galaxy 2 VR"}

# The folder name follows the name: "Galaxy 2 VR" -> Galaxy2VR.
FOLDER=$(printf '%s' "$APP_NAME" | sed 's/[^A-Za-z0-9_-]//g')
[ -n "$FOLDER" ] && [ -n "$HOME" ] || { echo "app-name.sh: no folder name from \"$APP_NAME\", or no HOME" >&2; exit 1; }
APP_DIR=$HOME/Games/$FOLDER/app        # the program
DATA_DIR=$HOME/.local/share/$FOLDER    # game files, saves, settings, logs

# The Steam Frame has a Steam entry and SteamVR's settings; a PC has an entry in its app menu.
if [ "$(uname -m)" = aarch64 ] || [ -n "$G2F_ANY_ARCH" ]; then FRAME=1 MACHINE="the Frame"; else FRAME= MACHINE="this PC"; fi
MENU_ENTRY=$HOME/.local/share/applications/$(printf '%s' "$FOLDER" | tr '[:upper:]' '[:lower:]').desktop
