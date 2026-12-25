#!/bin/sh
# Self-test of the marks that scripts/publish.sh leaves out.
set -eu
script=$(dirname "$0")/../publish.sh
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
fail=0
check() { # name, command...
    name=$1; shift
    if "$@"; then echo "ok   $name"; else echo "FAIL $name" >&2; fail=1; fi
}

mkdir "$d/a"
printf 'keep = 1\n# publish:skip-begin\ndrop = 2\n# publish:skip-end\nlast = 3\n' >"$d/a/Cargo.toml"
printf 'mod a;\n// publish:skip-begin\nmod b;\n// publish:skip-end\n' >"$d/a/lib.rs"
printf '// publish:skip-file\nfn x() {}\n' >"$d/a/whole.rs"
printf 'fn y() {}\n' >"$d/a/other.rs"
sh "$script" --strip "$d/a"
check "marked TOML lines are left out" [ "$(cat "$d/a/Cargo.toml")" = "$(printf 'keep = 1\nlast = 3')" ]
check "marked Rust lines are left out" [ "$(cat "$d/a/lib.rs")" = "mod a;" ]
check "a marked file is left out" [ ! -e "$d/a/whole.rs" ]
check "an unmarked file is kept" [ "$(cat "$d/a/other.rs")" = "fn y() {}" ]

for text in '# publish:skip-begin\nx = 1\n' 'x = 1\n# publish:skip-end\n'; do
    rm -rf "$d/b"; mkdir "$d/b"
    # shellcheck disable=SC2059
    printf "$text" >"$d/b/Cargo.toml"
    if sh "$script" --strip "$d/b" 2>/dev/null; then unmatched=accepted; else unmatched=rejected; fi
    check "an unmatched mark is rejected" [ "$unmatched" = rejected ]
done
exit $fail
