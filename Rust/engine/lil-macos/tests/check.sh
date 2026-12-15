#!/bin/sh
# Run in a logged-in session. All windows are invisible and non-activating.
set -eu
cd "$(dirname "$0")/.."
out=$(mktemp -d "${TMPDIR:-/tmp}/lil-appkit.XXXXXXXX")
trap 'rm -rf "$out"' EXIT
for check in access controls editor field watch window; do
    xcrun --sdk macosx clang -fobjc-arc -mmacosx-version-min=14.0 \
        -Wall -Wextra -Werror -Wno-unused-parameter "$@" \
        "tests/$check.m" native/access.m native/appearance.m native/controls.m native/editor.m native/field.m native/preview.m native/watch.m \
        -framework AppKit -framework Metal -framework QuartzCore -o "$out/$check"
    "$out/$check"
    echo "$check passed"
done
