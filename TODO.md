# Binding selection checklist

## Generate and precompute only what the mod uses

- [x] Discover calls in the linked mod under the selected Cargo features and target. The [usage fixture](tests/fixtures/usage/src/lib.rs) covers dependency calls, generic code, a macro, a trait object and conditional compilation.
- [x] Emit the [selected Rust bindings](crates/fabric-codegen/src/usage.rs), Java adapters and JNI helpers with their required types. Editors retain the full signatures. Event-free builds omit dispatch and adapter classes.
- [x] Load [item and block keys](crates/fabric-bindings/src/registry.rs) independently at first use. A stack's count or name requires neither table.
- [x] Gate derived data on actual consumers. Only observed snapshot fields cross JNI. The item identity map is specific to ID-bearing snapshots. [Contributor instructions](AGENTS.md) cover new datasets.
- [x] Retain reachable dynamic calls, provide explicit full retention for reflection and retry unresolved calls with all bindings. Record reasons and paths in the JAR's `.bindings.json` report. Reject inconsistent native target sets.
- [x] Exercise the five minimal fixtures, full-API controls and snapshot variants in the [JVM tests](crates/cargo-fabric/src/usage_tests.rs). Check generated code, JAR contents, JNI calls and registry reads. Compare the same inventory output in Fabric and record build, startup, memory and size measurements in [the test matrix](docs/testing.md#binding-selection-and-first-use).

## Framework expansion

Check items only after running their acceptance tests. The first checklist above
remains the regression suite for selection and lazy data.

- [x] Revalidate selection, Java transfers, the linked feature matrix and GameTests.
- [x] Audit dependencies, decoding costs, error handling and concurrency.
- [x] Run upstream Fabric checks, client and server suites with an explicit outcome for each.
- [x] Share Clap build settings and verify four-target releases and host-only debug builds.
- [x] Inventory all public static methods. Verify pure translations against the JVM.
- [x] Exercise generated mixins, early entrypoints and bidirectional Java interop.
- [x] Verify frame-scoped Vulkan hooks on a real device and the inactive path on OpenGL.
- [x] Compare the compute raytracer with a deterministic reference and test resource lifetime.
- [x] Run [the standalone test](scripts/test-consumer.sh) on Linux. Verify skill installation, offline Rust-only rebuilds, all four release binaries and host loading.

## Java bridge and templates

- [ ] Audit `java/` and its generated output. Document which code needs JVM
  access or game-thread affinity and which logic should move to Rust. Check
  that moving work preserves Java compatibility and avoids extra JNI or
  Panama calls in hot paths.
- [ ] Check how templates are organized, shared and rendered. Remove duplicate
  logic, give each template a clear owner and verify that generated Java
  compiles, matches the Rust ABI and includes only what each mod uses.

## Example commit cleanup

- [ ] Squash all Vulkan raytracing example work into one commit, including
  its dedicated tests, shaders and documentation.
- [ ] Squash all Rust WorldEdit example work into one separate commit,
  including its dedicated tests, compatibility adapters and documentation.

Keep reusable framework changes separate when splitting mixed commits.
Preserve the original history locally, verify the final tree is unchanged
and refresh any test or benchmark references to rewritten commits.

## Platform verification

Development, builds, integration tests and benchmarks currently target Linux
x86-64. Use `--target linux-x86_64` for a release package or `--debug` for a
host-only development build. Keep the four-library release default intact.
Previous packaging checks describe the revisions tested. They do not establish
that current code runs on another OS.

The following work is deferred until Linux is production-ready. It does not
gate Linux milestones or renderer development.

- [ ] Rebuild and inspect portable releases for Windows x86-64, Intel macOS
  and Apple Silicon. Verify library selection, exports, architecture and ABI
  on each host with the [compatibility workflow](.github/workflows/compatibility.yml).
- [ ] Run managed-tool bootstrap, offline rebuilds, native extraction, JNI and
  Panama checks, client and dedicated-server tests on each of those hosts.
- [ ] Verify file identity, change times and backdated edits for
  discovery, selected builds and mod unit tests on Windows and macOS.
  Confirm unchanged builds stay fresh and retries cannot reuse stale mod code.
- [ ] Revisit Linux-specific TODOs. Exercise file locking, atomic replacement,
  native resource cleanup and concurrent builds on each platform.
- [ ] Check renderer capabilities and graceful disablement on actual hardware.
  Record driver and hardware limitations separately from packaging results.
