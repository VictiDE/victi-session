#!/bin/sh
# Checks that the manual is true to its sources:
#   - the generated key table (chapter 5) and settings tables (chapter 6) are
#     up to date, and no key is missing from the settings reference;
#   - every TOML example passes `victi-config check`, and every command line
#     uses only options and orders its program's usage text has.
# Needs python3 (3.11 or newer), the repositories side by side (ROOT, default:
# the directory above victi-session) and a victi-config binary (VICTI_CONFIG).
#
#   sh docs/manual/tools/check.sh [ROOT]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
manual=$(dirname "$here")
root=${1:-}
set -- ${root:+--root "$root"}
python3 "$here/gen-shortcuts.py" "$@" --check "$manual/05-shortcuts.md"
python3 "$here/gen-settings.py" "$@" --check "$manual/06-settings.md"
python3 "$here/check-examples.py" "$@"
echo "the manual is consistent with its sources"
