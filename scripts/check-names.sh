#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
# The decks take this repository, and nothing here knows them: no deck is named in any file but
# this one, its test and the README, which says where the decks are.
# Usage: scripts/check-names.sh [folder]
set -euo pipefail
export LC_ALL=C
cd "${1:-$(dirname "$0")/..}"

decks='sim[0-9]+x?\b|sim[0-9]+x?[-_]'
status=0
found="$(grep -rnIiE "$decks" . --exclude-dir=.git --exclude-dir=target \
    --exclude='check-names*.sh' --exclude=README.md)" || status=$?
if [ "$status" -gt 1 ]; then
    echo "check-names: the files cannot be searched" >&2
    exit 1
fi
if [ -n "$found" ]; then
    echo "check-names: a deck is named here:" >&2
    cut -c1-160 <<<"$found" >&2
    exit 1
fi
echo "check-names: ok"
