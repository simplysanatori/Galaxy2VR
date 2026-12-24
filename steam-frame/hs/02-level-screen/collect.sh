#!/bin/bash
D=$(cd "$(dirname "$0")" && pwd)
exec "$D/../collect.sh" "$D"
