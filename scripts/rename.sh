#!/usr/bin/env bash
# Rename this template to a new project name.
#
# Usage: scripts/rename.sh <new-kebab-name>
# Example: scripts/rename.sh my-service
#
# Replaces, everywhere in the repo (except .git/ and target/):
#   rust-hexagonal-template -> <new-kebab-name>
# (There is no crate to rename: the workspace crates already have
# generic names.)
#
# Run it before you add your own code, then run `just ci`.
set -euo pipefail

OLD_KEBAB="rust-hexagonal-template"

if [ "$#" -ne 1 ] || [ -z "$1" ]; then
    echo "usage: $0 <new-kebab-name>" >&2
    echo "example: $0 my-service" >&2
    exit 1
fi

NEW_KEBAB="$1"

if [ "$NEW_KEBAB" = "$OLD_KEBAB" ]; then
    echo "error: new name is the same as the template name" >&2
    exit 1
fi

if ! git rev-parse --show-toplevel >/dev/null 2>&1; then
    echo "error: run this script from the repository root" >&2
    exit 1
fi

echo "Renaming $OLD_KEBAB -> $NEW_KEBAB"

# Replace in all tracked files except .git/ and target/.
# The script itself is excluded: rewriting it while it runs would
# corrupt the running script.
git grep -l -e "$OLD_KEBAB" -- ':!target' ':!scripts/rename.sh' | while IFS= read -r file; do
    sed -i "s/$OLD_KEBAB/$NEW_KEBAB/g" "$file"
done

echo "Done. Run 'just ci' to verify, then commit the rename."
