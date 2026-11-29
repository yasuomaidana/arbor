#!/bin/sh
# Self-test of scripts/ci-scope.sh on throwaway repositories. Usage: sh scripts/tests/ci-scope.test.sh
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
fails=0

run_case() { # name expected event setup-commands...
  name=$1; want=$2; event=$3; shift 3
  rm -rf "$tmp/r" "$tmp/origin"; git init -q "$tmp/origin"; (
    cd "$tmp/origin"; git config user.email t@t; git config user.name t
    mkdir -p src docs; echo a > src/lib.rs; echo a > README.md; echo a > CHANGELOG.md; echo a > docs/a.md
    git add -A; git commit -qm base; echo "base=$(git rev-parse HEAD)" > "$tmp/base"
  )
  git clone -q "$tmp/origin" "$tmp/r"
  (cd "$tmp/r" && git config user.email t@t && git config user.name t && eval "$@" && git add -A && git commit -qm change)
  . "$tmp/base"
  got=$(cd "$tmp/r" && GITHUB_EVENT_NAME=$event BASE_SHA=$base GITHUB_OUTPUT="$tmp/o" sh "$here/ci-scope.sh" >/dev/null; sed -n 's/^code=//p' "$tmp/o"; rm -f "$tmp/o")
  if [ "$got" = "$want" ]; then echo "ok   $name"; else echo "FAIL $name: wanted code=$want, got code=$got"; fails=1; fi
}

run_case "markdown only"            false pull_request 'echo b >> README.md; echo c >> docs/a.md'
run_case "new markdown file"        false pull_request 'echo n > docs/new.md'
run_case "licence file"             false pull_request 'echo l > LICENSE-MIT'
run_case "source change"            true  pull_request 'echo b >> src/lib.rs'
run_case "markdown plus source"     true  pull_request 'echo b >> README.md; echo b >> src/lib.rs'
run_case "workflow change"          true  pull_request 'mkdir -p .github/workflows; echo x > .github/workflows/ci.yml'
run_case "deleted changelog"        true  pull_request 'git rm -q CHANGELOG.md'
run_case "renamed markdown"         true  pull_request 'git mv docs/a.md docs/b.md'
run_case "push is never skipped"             true push              'echo b >> README.md'
run_case "schedule is never skipped"         true schedule          'echo b >> README.md'
run_case "manual run is never skipped"       true workflow_dispatch 'echo b >> README.md'
[ "$fails" -eq 0 ] && echo "ci-scope: all cases pass"
exit "$fails"
