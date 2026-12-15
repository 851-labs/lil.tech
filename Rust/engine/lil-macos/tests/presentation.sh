#!/bin/sh
# Opt in on a logged-in Mac. This is deliberately separate from check.sh.
set -eu
cd "$(dirname "$0")/.."
out=$(mktemp -d "${TMPDIR:-/tmp}/lil-presentation.XXXXXXXX")
trap 'if [ -f "$out/presentation" ]; then rm "$out/presentation"; fi; rmdir "$out"' EXIT
xcrun --sdk macosx clang -fobjc-arc -mmacosx-version-min=14.0 \
    -Wall -Wextra -Werror -Wno-unused-parameter \
    tests/presentation.m native/access.m native/appearance.m native/controls.m \
    native/editor.m native/field.m native/metal.m native/watch.m \
    -framework AppKit -framework CoreMedia -framework CoreVideo -framework Metal \
    -framework QuartzCore -framework ScreenCaptureKit -o "$out/presentation"
"$out/presentation"
