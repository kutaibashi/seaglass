#!/bin/sh
# What tools/tour.sh starts on its hidden screen.
kscreen-doctor output.1.scale.2 > /dev/null 2>&1
sleep 1
code=0
# The stations are several words.
# shellcheck disable=SC2086
build/app/tour $TOUR_STATIONS || code=$?
echo "$code" > build/tour/code
