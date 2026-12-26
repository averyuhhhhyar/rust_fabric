#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" == --install ]]; then
    # A configured hooksPath can be shared by unrelated projects.
    if git config --get core.hooksPath >/dev/null; then
        echo 'Keeping core.hooksPath. Call bash scripts/check.sh from your existing pre-commit hook.' >&2
        exit 1
    fi
    hook=$(git rev-parse --git-path hooks/pre-commit)
    if [[ -e "$hook" || -L "$hook" ]]; then
        echo "Keeping existing $hook" >&2
        exit 1
    fi
    mkdir -p "$(dirname "$hook")"
    pending=$(mktemp "$hook.XXXXXXXX")
    trap 'rm -f -- "$pending"' EXIT
    cat > "$pending" <<'HOOK'
#!/usr/bin/env bash
set -euo pipefail
# A linked worktree can run tools in sibling checkouts. Keep Git's temporary
# index for partial commits but let each checkout resolve its own Git directory.
unset GIT_DIR GIT_WORK_TREE GIT_COMMON_DIR
exec bash scripts/check.sh
HOOK
    chmod +x "$pending"
    # Atomic publication also prevents two installers from clobbering a hook.
    ln "$pending" "$hook"
    echo "Installed $hook"
    exit 0
fi

# Reject whitespace and local config before starting the compiler. Check the
# same index again at the end in case staging continued during a long build.
git diff --cached --check
local_config=$(git ls-files --cached -- ':(glob,icase)**/.codex' ':(glob,icase)**/.codex/**')
if [[ -n "$local_config" ]]; then
    echo 'Local .codex paths must stay out of the Git index.' >&2
    exit 1
fi
staged=$(git write-tree)
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
git diff --cached --check
if [[ $(git write-tree) != "$staged" ]]; then
    echo 'The staged tree changed during verification. Review the index and try again.' >&2
    exit 1
fi
