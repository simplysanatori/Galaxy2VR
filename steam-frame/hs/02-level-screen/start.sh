#!/bin/bash
# Star Creek (StarCreekGalaxy 1) on the giant screen, reached by itself.
D=$(cd "$(dirname "$0")" && pwd)
. "$D/../common.sh"
step_start 210 "PETARI_PERFLOG=1
SB4_STAGE_ANYWHERE=1
G2F_ARGS='--sound $TO_LEVEL --stage $TEST_LEVEL@f3400'"
