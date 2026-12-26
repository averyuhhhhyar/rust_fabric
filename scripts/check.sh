#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" == --install ]]; then
    hook=$(git rev-parse --git-path hooks/pre-commit)
    if [[ -e "$hook" ]]; then
        echo "Keeping existing $hook" >&2
        exit 1
    fi
    mkdir -p "$(dirname "$hook")"
    printf '%s\n' '#!/usr/bin/env bash' 'exec bash scripts/check.sh' > "$hook"
    chmod +x "$hook"
    echo "Installed $hook"
    exit 0
fi

cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
git diff --cached --check
