#!/bin/sh
# Packages or publishes the crates without the parts that crates.io cannot take.
#
# crates.io rejects a feature that needs a git dependency, so the `libsql` feature is marked and left out of the
# published crates. It stays in the repository. The marks are comments (`#` in TOML, `//` in Rust):
#
#   publish:skip-begin ... publish:skip-end   the lines between them, and the marks, are left out
#   publish:skip-file                         on the first line: the whole file is left out
#
# The work happens in a temporary copy of the commit, so the working tree never changes.
#
# TEMPORARY: arbor-diesel takes diesel-cte-ext 0.4.0 from git, at one commit, because it is not on crates.io yet. Until
# it is, arbor-diesel cannot be published: the check builds it but packages only the other crates, and --execute stops.
# Any other git dependency is an error. Remove `interim_pin` and its uses when diesel-cte-ext 0.4.0 is on crates.io.
#
# Usage: scripts/publish.sh             build the packages from HEAD; uploads nothing
#        scripts/publish.sh --execute   publish them. This cannot be undone.
#        scripts/publish.sh --strip DIR remove the marked parts under DIR (used by the self-test)
#        scripts/publish.sh --git-deps DIR  report the git dependencies under DIR (used by the self-test):
#                                       0 none, 3 only the interim pin, 1 any other
set -eu

interim_pin='git = "https://github.com/leynos/diesel-cte-ext", rev = "95ca9fdf84c161cb85ee94366e19cde982f81b14"'

strip() { # $1 = directory
    grep -rlE '^(#|//) publish:skip-file$' "$1" --include='*.rs' --include='*.toml' | while IFS= read -r file; do
        case $(head -n 1 "$file") in *publish:skip-file) rm "$file" ;; esac
    done
    grep -rlE 'publish:skip-(begin|end)' "$1" --include='*.rs' --include='*.toml' | while IFS= read -r file; do
        awk '
            /^[[:space:]]*(#|\/\/) publish:skip-begin$/ { if (skip) exit 1; skip = 1; next }
            /^[[:space:]]*(#|\/\/) publish:skip-end$/   { if (!skip) exit 1; skip = 0; next }
            !skip { print }
            END { if (skip) exit 1 }
        ' "$file" >"$file.stripped" || { echo "publish: $file: skip-begin and skip-end do not match" >&2; return 1; }
        mv "$file.stripped" "$file"
    done
}

git_deps() { # $1 = workspace directory
    found=$(grep -nE '^[^#]*git *=' "$1"/Cargo.toml "$1"/crates/*/Cargo.toml || true)
    [ -n "$found" ] || return 0
    if other=$(printf '%s\n' "$found" | grep -vF "$interim_pin"); then
        printf '%s\n' "$other" >&2
        return 1
    fi
    return 3
}

mode=${1:-check}
case $mode in
    --strip) strip "$2"; exit ;;
    --git-deps) git_deps "$2"; exit ;;
    check | --execute) ;;
    *) echo "publish: unknown option $mode" >&2; exit 2 ;;
esac

root=$(git rev-parse --show-toplevel)
cd "$root"
if [ "$mode" = --execute ] && [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "publish: commit or stash your changes first: the crates are built from HEAD" >&2
    exit 1
fi

copy=$(mktemp -d)
trap 'rm -rf "$copy"' EXIT HUP INT TERM
# -m: the files get the current time, not the commit's, or cargo would take a build of an older copy as fresh.
git archive HEAD | tar -x -m -C "$copy"
strip "$copy"
skipped=
git_deps "$copy" || case $? in
    3) skipped=arbor-diesel ;;
    *) echo "publish: crates.io does not take git dependencies: mark them with publish:skip" >&2; exit 1 ;;
esac
if [ -n "$skipped" ]; then
    notice="$skipped is NOT packaged and cannot be published: diesel-cte-ext 0.4.0 is not on crates.io yet"
    echo "publish: $notice" >&2
    [ -z "${GITHUB_ACTIONS:-}" ] || echo "::warning title=$skipped not packaged::$notice"
    [ "$mode" != --execute ] || exit 1
fi

cd "$copy"
CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$root/target}/publish
export CARGO_TARGET_DIR
if [ "$mode" = --execute ]; then
    cargo publish --workspace
else
    # Between releases the workspace version is already on crates.io, and cargo would verify a package against
    # that published dependency. So the copy is built instead; `cargo publish` verifies the packages itself.
    cargo build --workspace --all-features
    cargo package --workspace --no-verify ${skipped:+--exclude "$skipped"}
fi
echo "publish: $mode finished for $(git -C "$root" rev-parse --short HEAD)"
