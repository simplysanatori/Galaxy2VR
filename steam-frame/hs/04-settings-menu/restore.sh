#!/bin/bash
# Removes the step's session file, settings and scratch save.
D=$(cd "$(dirname "$0")" && pwd)
. "$D/../common.sh"
held && exit 1
on_frame "~/$R_APP/hs-run.sh clean $STEP"
