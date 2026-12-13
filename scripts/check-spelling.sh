#!/usr/bin/env bash
# The package writes American English. Finds British spellings in its code, comments and documentation; the
# changelog's old entries stay as they were written, the skills under .agents are others' text, the test of the
# English texts names the British forms it looks for, and HTML's own `aria-labelledby` is no slip.
set -euo pipefail
cd "$(dirname "$0")/.."

british='\b\w*(recognis|organis|authoris|normalis|colour|behaviour|favour|neighbour|licence|cancell(ed|ing)|centre|labelled(?!by)|misspelt)\w*'
if git grep -n -i -P "$british" -- ':!CHANGELOG.md' ':!package-lock.json' ':!scripts/check-spelling.sh' ':!frontend/tests/spelling.spec.ts' ':!.agents'; then
    echo "British spelling above: write it the American way." >&2
    exit 1
fi
