# SPDX-License-Identifier: AGPL-3.0-or-later
# Copyright (C) 2026 Fang Luo
# Source this to compare paths of cargo with those of the shell. On Windows cargo writes `C:\a\b`
# and the shell `/c/a/b`; both become `C:/a/b`. Elsewhere they are the same already, and nothing is
# changed, since a name may have a backslash in it there.
case "$(uname -s)" in
    MINGW* | MSYS* | CYGWIN*)
        # What stands between the parts of a path that cargo writes.
        between='\'
        here() { cygpath -m "$(pwd -P)"; }
        # Some programs also end a line in two characters there.
        slashes() { tr '\\' '/' | tr -d '\r'; }
        ;;
    *)
        # shellcheck disable=SC2034
        between='/'
        here() { pwd -P; }
        slashes() { cat; }
        ;;
esac

# folders: the folder of each package that `cargo tree` wrote with its path, after `slashes`.
folders() {
    sed -nE 's/^.* \((([A-Za-z]:)?\/[^)]*)\).*/\1/p'
}
