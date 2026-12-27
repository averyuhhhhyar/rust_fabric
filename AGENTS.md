# Working on Rust Fabric

This repository develops the framework and the Cargo subcommand. The mod a user creates lives in a separate crate. Keep the mod-author skill in `crates/cargo-fabric/templates/` and test its installation in a temporary mod. Do not install it in this workspace.

## Start here

- Use Rust 2024 and stable Rust with rustfmt and Clippy. Workspace warnings are errors. The Cargo alias `cargo fabric` and `cargo run --` run the local CLI.
- Run `bash scripts/check.sh` before handing off changes. Install a local untracked pre-commit hook with `bash scripts/check.sh --install` in a fresh checkout. Preserve an existing hook.
- Keep direct dependencies on current stable versions, including current majors. Check the registry and the lockfile together. Run `cargo update --dry-run --locked` and `cargo audit` when reviewing upgrades.
- If a local `graphify-out/graph.json` exists, use Graphify for source navigation first. After source changes run `graphify update .` when available. Keep its output local.
- Keep user settings, local skills, caches, temporary tools and game data out of the source tree. Never commit downloaded game sources, game JARs, native libraries or local absolute paths.

## Ownership

| Area | Source |
| --- | --- |
| Author-facing API, event dispatch and Tokio support | `crates/fabric` |
| Trait detection, subscriptions and panic boundary | `crates/fabric-runtime` |
| Attribute validation, native metadata and per-mod exports | `crates/fabric-macros` |
| Tree-sitter Java parsing, JVM descriptor checks and emission | `crates/fabric-codegen` |
| Generated views, event-scoped Java access and owned snapshots | `crates/fabric-bindings` |
| Project setup, tool caching, packaging and game launches | `crates/cargo-fabric` |
| Native loading, event adapters and bulk Java transfers | `java/bridge/*.java.in` |
| Version pins, selected API and tool hashes | `versions/` |
| Example and integration fixtures | `examples/hello-world`, `tests/` |

## Invariants

- Infer the three Fabric entrypoints from actual trait implementations. Preserve the `#[fabric::init]` syntax and cross-module implementations. Keep the proc macro free of downloads and external build commands.
- Keep one Java adapter per subscribed event per mod. Each invocation enters Rust once. Make single-listener dispatch direct. Snapshot listener lists before invoking user code and release registry locks first.
- Keep synchronous decisions in Fabric registration order and preserve each invoker's continuation rule. Only notification events support asynchronous work and parallel fan-out. A nested event must never wait on its own listener.
- Live JNI objects, local references and environments stay on the originating game thread. Rayon workers get Rust data or a scoped reader. Mark every Java mutation in the version manifest so it runs exclusively and invalidates event reads. Never cache mutable stack data across events as live data.
- Keep local callbacks ordered. A parallel callback must not wait on a game-thread task. Tokio futures own their input and can never capture a borrowed Java view. Bound outstanding work per listener.
- Keep the ordinary build and packaging path independent of system Java and Gradle. Verify all managed downloads by digest. Keep development CPU flags out of portable release artifacts. Validate the binary architecture, mod metadata, exported symbols, and JAR contents.
- Keep the Java bridge and native signatures in sync. Never unwind through an FFI boundary. Keep unsafe code limited to audited ABI declarations and isolated interop fixtures.
- Keep generated files reproducible. Edit the version projection and the generator, then use `cargo fabric generate` and `cargo fabric generate --check`. Inspect `target/fabric/bindings/inputs.report.json` for unsupported declarations. Treat `catalog.json`, `generated.rs`, `signatures.rs` and `event_api.rs` in `fabric-bindings/src` as generated outputs.
- Focus the manifest on Fabric callbacks and the game types useful to mod authors. Use `cargo fabric --offline api <query>` to find existing signatures. Avoid expanding unrelated Java APIs.
- Keep discovery and final builds on the same features and target. Verify that final libraries contain no unresolved markers. Add typed dependency edges and selection tests for each new helper, and keep registry-derived data lazy. Review both the generated Rust and Java listed by the JAR's `.bindings.json` report.

## Verification

Follow [the current platform plan](TODO.md#platform-verification). Keep development checks on Linux x86-64. Use `cargo fabric build --target linux-x86_64` for a release JAR and test that JAR with `--jar`. Unqualified release builds and `test --production` select all four targets. Run ignored tests by name.

Use the shared scheduler when the workspace provides one. Reserve a single client slot across all worktrees for every client launch, including GameTests, multiplayer and visual comparisons. Keep the slot until the client exits. A separate test directory does not reserve a slot. Run comparative benchmarks in an exclusive window.

Run the relevant checks in [the test matrix](docs/testing.md). Use the managed JDK. Exercise `cargo test -p cargo-fabric checked_jni -- --ignored --nocapture` after changing the bridge. Run `cargo test -p cargo-fabric checked_usage -- --ignored --nocapture` after changing binding selection or data initialization. Run the inventory, lifecycle and all-events GameTests after API or dispatcher changes. Keep the snapshot field order in sync across the encoder and decoder and update the wire fingerprint after a format change. A Linux cross-build verifies file formats and symbols. Report actual native loading separately for each OS and architecture. Mark platform tests you could not run. Consult [TODO.md](TODO.md) before extending the generator.
