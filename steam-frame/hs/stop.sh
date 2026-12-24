#!/bin/bash
# Ends whatever step is running, at any moment. It only ever ends a step's own run.
. "$(dirname "$0")/../app-name.sh"
ssh -o ConnectTimeout=10 "${FRAME:-frame}" "~/Games/$FOLDER/app/hs-run.sh stop"
