#!/bin/bash
# The level of step 02 in the diorama. The last argument is settings.toml for this step only.
D=$(cd "$(dirname "$0")" && pwd)
. "$D/../common.sh"
step_start 210 "PETARI_PERFLOG=1
SB4_STAGE_ANYWHERE=1
G2F_ARGS='--sound $TO_LEVEL --stage $TEST_LEVEL@f3400'" "[headset]
giant_screen = 0"
