# The checks before anything is done on the Frame (frame-dev rules). Sourced.
gate() {
  [ -n "$FRAME" ] || return 0   # a PC's games and headset are none of this script's business
  [ ! -e "$HOME/.cache/headset-in-use" ] || { echo "$1: the headset is marked in use (~/.cache/headset-in-use); nothing done" >&2; return 1; }
  ! pgrep -f "[A]ppId=" > /dev/null || { echo "$1: a Steam game is running; nothing done" >&2; return 1; }
}
# This install's own game, never another program of the same name.
our_game() { pgrep -f "$APP_DIR/sb4-game( |\$)"; }
