#!/usr/bin/env bash
# Exercise the actual installer and Git invocation. A recording Cargo shim
# keeps these tests isolated from real workspace builds.
set -euo pipefail
root=$(mktemp -d)
root=$(cd "$root" && pwd -P)
trap 'rm -rf -- "$root"' EXIT
# These fixtures must not write to an inherited index or object store.
local_vars=$(git rev-parse --local-env-vars)
while IFS= read -r name; do
    unset "$name"
done <<< "$local_vars"
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
export PATH="$root/bin:$PATH" LOG="$root/cargo.log"
mkdir "$root/bin"
cat > "$root/bin/cargo" <<'SH'
#!/usr/bin/env bash
set -eu
test -z "${GIT_DIR:-}${GIT_COMMON_DIR:-}${GIT_WORK_TREE:-}"
echo "$*" >> "$LOG"
if [[ $1 = test && -n ${STAGE_DURING_CHECK:-} ]]; then
    git add -- other
fi
SH
chmod +x "$root/bin/cargo"
repo="$root/fixture git"
linked="$root/linked project"
git init -q "$repo"
mkdir "$repo/scripts"
cp "$(dirname "$0")/check.sh" "$repo/scripts/check.sh"
cd "$repo"
git config user.name 'Fixture'
git config user.email 'fixture@example.invalid'
touch first other
git add -- .
git commit -qm seed
git worktree add -qb linked "$linked"
hook="$repo/.git/hooks/pre-commit"
rejected() {
    if "$@"; then
        echo 'Command unexpectedly succeeded' >&2
        exit 1
    fi
}

# Respect existing installs, including broken symlinks and shared hook paths.
ln -s "$root/missing" "$hook"
rejected bash scripts/check.sh --install
[[ -L $hook && ! -e "$root/missing" ]]
unlink "$hook"
git config core.hooksPath "$root/shared"
rejected bash scripts/check.sh --install
[[ ! -e "$root/shared" ]]
git config --unset core.hooksPath
cd "$linked"
bash scripts/check.sh --install
[[ -x "$hook" ]]
cp "$hook" "$root/original"
rejected bash scripts/check.sh --install
cmp "$root/original" "$hook"

# A partial commit uses its own temporary index and leaves other staged files.
echo 1 > first
printf 'other with trailing space \n' > other
git add -- other
git commit -qm partial -- first
[[ $(git diff --cached --name-only) == other ]]
[[ $(git status --porcelain --untracked-files=no) == "M  other" ]]
cat > "$root/expected" <<'CARGO'
fmt --all -- --check
check --workspace --all-targets --locked
clippy --workspace --all-targets --locked -- -D warnings
test --workspace --locked
CARGO
cmp "$LOG" "$root/expected"
rejected git commit -qm whitespace
cmp "$LOG" "$root/expected"
echo valid > other
git add -- other
mkdir -p nested/.codex
touch nested/.codex/config.toml
git add -f -- nested/.codex/config.toml
rejected git commit -qm local
cmp "$LOG" "$root/expected"
git restore --staged -- nested/.codex/config.toml
echo modified > other
STAGE_DURING_CHECK=1 rejected git commit -qm concurrent
[[ $(git log -1 --format=%s) == partial ]]
git commit -qm recovered
echo 'Hook installation and linked-worktree checks passed.'
