#!/bin/bash
# collect.sh STEP_DIR: the step's logs into builds/hs-results/STEP, and five lines of them.
D=$(cd "$1" && pwd)
. "$D/../common.sh"
held && exit 1
mkdir -p "$RESULTS"
# A copy that fails must not leave the last run's log to be read as this one's.
for f in launch.log petari_log.txt vrtiming.log "$STEP.run.log"; do
  : > "${RESULTS:?}/${f:?}"
done
for f in launch.log vr/petari_log.txt vrtiming.log hs/$STEP.run.log; do
  scp -q -o ConnectTimeout=10 "$FRAME:$R_DATA/$f" "$RESULTS/" 2> /dev/null
done
L=$RESULTS/launch.log V=$RESULTS/petari_log.txt
[ -s "$L" ] || { echo "collect: no launch.log came over"; exit 1; }
echo "1 build: $(head -n 1 "$L" | cut -c1-150)"
echo "2 run: $(grep -E 'game up|over|by itself|did not' "$RESULTS/$STEP.run.log" | tr '\n' ' ' | cut -c1-160) | $(grep 'game ended' "$L" | tail -n 1 | cut -c21-)"
echo "3 trouble: $(grep -ciE 'panicked|fatal|segv|abort|error' "$L") lines; first: $(grep -m1 -iE 'panicked|fatal|segv|abort|error' "$L" | cut -c1-150)"
echo "4 pacing: $(grep -E 'vr: (Vulkan pacing|pacing|new eyes|dropped)' "$V" | tail -n 1 | cut -c1-180)"
echo "5 compositor: $(tail -n 2 "$RESULTS/vrtiming.log" | tr '\n' ' ' | cut -c1-200)"
echo "logs: $RESULTS"
