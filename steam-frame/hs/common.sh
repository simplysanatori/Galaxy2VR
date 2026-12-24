# Desktop side of the steps, sourced by each step's scripts (D is the step's folder).
HS=$(cd "$D/.." && pwd)
. "$HS/../app-name.sh"
. "$HS/presses.sh"
STEP=$(basename "$D")
FRAME=${FRAME:-frame}
RESULTS=${RESULTS:-$HS/../../../../builds/hs-results}/$STEP
R_APP=Games/$FOLDER/app            # on the Frame, from its home
R_DATA=.local/share/$FOLDER
# The hold file: with it the Frame is not touched.
held() { [ -e "$HOME/.cache/headset-in-use" ] && { echo "$STEP: ~/.cache/headset-in-use exists; the Frame is not touched"; return 0; }; return 1; }
on_frame() { ssh -o ConnectTimeout=10 "$FRAME" "$@"; }

step_start() { # SECONDS SESSION_LINES [SETTINGS]
  held && exit 1
  if [ -f "$D/NOT-READY" ]; then
    echo "$STEP: NOT READY"; cat "$D/NOT-READY"
    [ -n "${TRY_ANYWAY:-}" ] || exit 1
  fi
  # A step with no settings plays with the defaults (an empty file).
  on_frame "mkdir -p ~/$R_DATA/hs" || exit 1
  printf '%s\n' "$2" | on_frame "cat > ~/$R_DATA/hs/$STEP.env" || exit 1
  printf '%s\n' "${3:-}" | on_frame "cat > ~/$R_DATA/hs/$STEP.toml" || exit 1
  on_frame "SOUND=${SOUND:-} ~/$R_APP/hs-run.sh start $STEP $1"
}
