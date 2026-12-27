# Dependency defects

**Open follow-up, 27 December 2026.** Keep the Linux implementation moving with the current dependency set. LinBus is the one exclusion. Revisit the other findings together after the production work.

The project asks for actively maintained dependencies with at least 20 GitHub stars across the full resolved tree. The counts below are dated observations. A push within the last year is a triage signal only. Check releases, maintenance notices and upstream activity before closing an item. Record forks and repository moves separately.

## Completed exclusion

- [x] Remove the four external LinBus 0.2.0 modules (common, tree, stream and the SNBT formatter), packaging metadata and download path. WorldEdit uses Minecraft tags and the existing Rust formatter. Only the compatibility types required by JVM callers remain under the original package names. Keep the unmodified reference JAR confined to comparison processes.
- [x] Check the Linux artifact separately from the reference. The candidate passed 300 supplemental observations with class-origin checks and 12 blocked-native controls at `b1f8f06`. The item formatter also matched all 32 reference cases including escaped quotes, typed arrays and nested values.

## Rust

- [ ] Resolve the 17 flagged entries below. This snapshot covers 213 external Cargo packages including build, test and target-specific dependencies. Paths show direct workspace dependencies that reach each package. A path in the lockfile does not imply that code runs on Linux.

| Locked package | Repository | Finding | Reached through |
| --- | --- | --- | --- |
| `adler2 2.0.1` | [oyvindln/adler2](https://github.com/oyvindln/adler2) | 15 stars | `flate2`, `ureq`, `zip` |
| `android_system_properties 0.1.7` | [nical/android_system_properties](https://github.com/nical/android_system_properties) | 9 stars | `jni` |
| `cesu8 1.1.0` | [emk/cesu8-rs](https://github.com/emk/cesu8-rs) | 13 stars | `cafebabe`, `fastnbt` |
| `cfg-if 1.0.5` | [rust-lang/cfg-if](https://github.com/rust-lang/cfg-if) | 647 stars · archived | `jni`, `loom`, `naga`, `sha2`, `flate2`, `zip`, `tar`, `tempfile`, `lzma-rust2`, `ureq`, `tree-sitter`, `tree-sitter-java` |
| `directories 6.0.0` | [dirs-dev/directories-rs](https://github.com/dirs-dev/directories-rs) | 836 stars · archived | `directories` |
| `dirs-sys 0.5.0` | [dirs-dev/dirs-sys-rs](https://github.com/dirs-dev/dirs-sys-rs) | 45 stars · archived | `directories` |
| `fs-set-times 0.20.4` | [sunfishcode/fs-set-times](https://github.com/sunfishcode/fs-set-times) | 12 stars | `cap-std` |
| `is_terminal_polyfill 1.70.2` | [polyfill-rs/is_terminal_polyfill](https://github.com/polyfill-rs/is_terminal_polyfill) | 6 stars | `clap` |
| `lazy_static 1.5.1` | [rust-lang-nursery/lazy-static.rs](https://github.com/rust-lang-nursery/lazy-static.rs) | 2035 stars · archived | `loom` |
| `matchers 0.2.0` | [hawkw/matchers](https://github.com/hawkw/matchers) | 17 stars | `loom` |
| `once_cell_polyfill 1.70.2` | [polyfill-rs/once_cell_polyfill](https://github.com/polyfill-rs/once_cell_polyfill) | 5 stars | `clap` |
| `option-ext 0.2.0` | [soc/option-ext](https://github.com/soc/option-ext) | 7 stars · archived | `directories` |
| `rustix-linux-procfs 0.1.1` | [sunfishcode/rustix-linux-procfs](https://github.com/sunfishcode/rustix-linux-procfs) | 10 stars | `cap-std` |
| `simd_cesu8 1.2.1` | [seancroach/simd_cesu8](https://github.com/seancroach/simd_cesu8) | 8 stars | `jni` |
| `ureq-proto 0.7.3` | [algesten/ureq-proto](https://github.com/algesten/ureq-proto) | 18 stars | `ureq` |
| `utf8-zero 0.8.1` | [algesten/utf8-zero](https://github.com/algesten/utf8-zero) | 4 stars | `ureq` |
| `winx 0.36.5` | [sunfishcode/winx](https://github.com/sunfishcode/winx) | 4 stars | `cap-std` |

The archived directories repositories moved to [directories-rs](https://codeberg.org/dirs/directories-rs) and [dirs-sys-rs](https://codeberg.org/dirs/dirs-sys-rs) on Codeberg. Check the current upstream separately from the old GitHub star counts.

- [ ] Check maintenance of these packages whose last observed push was over a year old. A stable, infrequently changing project may still be maintained.

| Package | Repository | Last push seen (UTC) |
| --- | --- | --- |
| `ambient-authority 0.0.2` | [sunfishcode/ambient-authority](https://github.com/sunfishcode/ambient-authority) | 2023-06-30 |
| `crunchy 0.2.4` | [eira-fransham/crunchy](https://github.com/eira-fransham/crunchy) | 2025-06-25 |
| `maybe-owned 0.3.4` | [rustonaut/maybe-owned](https://github.com/rustonaut/maybe-owned) | 2023-03-05 |
| `nu-ansi-term 0.50.3` | [nushell/nu-ansi-term](https://github.com/nushell/nu-ansi-term) | 2025-11-16 |
| `pathdiff 0.2.3` | [Manishearth/pathdiff](https://github.com/Manishearth/pathdiff) | 2025-02-25 |
| `scoped-tls 1.0.1` | [alexcrichton/scoped-tls](https://github.com/alexcrichton/scoped-tls) | 2023-07-19 |
| `streaming-iterator 0.1.9` | [sfackler/streaming-iterator](https://github.com/sfackler/streaming-iterator) | 2023-01-06 |
| `subtle 2.6.1` | [dalek-cryptography/subtle](https://github.com/dalek-cryptography/subtle) | 2024-08-03 |
| `untrusted 0.9.0` | [briansmith/untrusted](https://github.com/briansmith/untrusted) | 2023-09-04 |

- [ ] Verify the following packages whose recorded sources did not provide a canonical GitHub count.

- [constant_time_eq 0.6.2](https://codeberg.org/cesarb/constant_time_eq)
- [dunce 1.0.5](https://gitlab.com/kornelski/dunce)
- [libredox 0.1.25](https://gitlab.redox-os.org/redox-os/libredox)
- [redox_users 0.5.3](https://gitlab.redox-os.org/redox-os/users)

## Java and Minecraft

- [x] Verify [J2ObjC](https://github.com/google/j2objc) for the Guava task
  adapter. On 27 December 2026, the repository had 6,034 stars and a push
  on 22 December. The Apache-2.0 `j2objc-annotations:3.1` artifact has
  no transitive dependencies. It resolves `ReflectionSupport.Level` for
  javac only. Neither the game nor the mod needs it at runtime.

- [ ] Check the eight entries in the upstream Gradle plugin resolution below. These belong to the Fabric test toolchain. A change needs a successful rerun against the pinned upstream project.

| Resolved artifact | Repository | Finding |
| --- | --- | --- |
| `net.fabricmc:class-tweaker:0.3.0` | [FabricMC/class-tweaker](https://github.com/FabricMC/class-tweaker) | 7 stars · archived |
| `net.fabricmc:lorenz-tiny:4.0.2` | [FabricMC/lorenz-tiny](https://github.com/FabricMC/lorenz-tiny) | 8 stars |
| `net.fabricmc:mercury:0.4.3` | [FabricMC/Mercury](https://github.com/FabricMC/Mercury) | 6 stars |
| `net.fabricmc:mercurymixin:0.2.2` | [FabricMC/MercuryMixin](https://github.com/FabricMC/MercuryMixin) | 0 stars |
| `net.fabricmc:stitch:0.6.2` | [FabricMC/stitch](https://github.com/FabricMC/stitch) | 26 stars · archived |
| `net.fabricmc:tiny-mappings-parser:0.3.0+build.17` | [FabricMC/tiny-mappings-parser](https://github.com/FabricMC/tiny-mappings-parser) | 13 stars · archived |
| `org.cadixdev:at:0.1.0-rc1` | [CadixDev/at](https://github.com/CadixDev/at) | 5 stars |
| `org.cadixdev:bombe:0.3.4` | [CadixDev/Bombe](https://github.com/CadixDev/Bombe) | 6 stars |

- [ ] Confirm ongoing maintenance of `net.sf.jopt-simple:jopt-simple:5.0.4` ([jopt-simple/jopt-simple](https://github.com/jopt-simple/jopt-simple), last push 2025-04-26) and `org.cadixdev:lorenz:0.5.7` ([CadixDev/Lorenz](https://github.com/CadixDev/Lorenz), last push 2021-10-23).

- [ ] Establish provenance and maintenance evidence for 19 coordinates without verified GitHub counts. Vendor components and classifiers are included. Keep Minecraft and Fabric versions aligned when resolving them.

- `com.mojang:authlib:13.0.85` (selected)
- `com.mojang:blocklist:1.0.10` (game runtime)
- `com.mojang:jtracy:1.14.42` (game runtime)
- `com.mojang:jtracy:1.14.42:natives-linux` (game runtime)
- `com.mojang:jtracy:1.14.42:natives-macos` (game runtime)
- `com.mojang:jtracy:1.14.42:natives-macos-arm64` (game runtime)
- `com.mojang:jtracy:1.14.42:natives-windows` (game runtime)
- `com.mojang:logging:1.7.12` (game runtime)
- `com.mojang:minecraft:26.4.1:client` (vendor)
- `com.mojang:minecraft:26.4.1:server` (vendor)
- `com.mojang:patchy:2.2.10` (game runtime)
- `com.mojang:text2speech:1.19.12` (game runtime)
- `org.jcraft:jorbis:0.0.17` (game runtime)
- `org.ow2.asm:asm-analysis:9.10.1` (selected)
- `org.ow2.asm:asm-commons:9.10.1` (selected)
- `org.ow2.asm:asm-tree:9.10.1` (selected)
- `org.ow2.asm:asm-tree:9.11` (selected)
- `org.ow2.asm:asm-util:9.10.1` (selected)
- `org.ow2.asm:asm:9.10.1` (selected)

For WorldEdit text components, the current pins are `net.kyori:adventure-api:5.2.0` and `net.kyori:adventure-key:5.2.0` from [PaperMC Adventure](https://github.com/PaperMC/adventure). The prior inventory used the same upstream project for the legacy text API. Verify the exact artifacts in the relocation manifest on each refresh.

## Host tools and evidence

- [ ] Record distribution or vendor evidence for these host tools and sysroot packages that had no canonical GitHub star observation. They are tracked separately from mod dependencies.

- `Bash`
- `libc6-dev_2.31-13+deb11u11_amd64.deb`
- `libc6_2.31-13+deb11u11_amd64.deb`
- `libgcc-s1_10.2.1-6_amd64.deb`
- `libgl1-mesa-dri`
- `mesa-vulkan-drivers`
- `xauth`
- `xvfb`

## Refresh procedure

1. Compare the locked registry packages and their checksums with [Cargo.lock](Cargo.lock). The observed SHA-256 was `a3b5283fb6894f2ee1ffc228d47471bd3150b1fe5c1078acb25dd43a3947b00b`. Use `cargo tree --workspace --locked -e normal,build,dev --target all --invert PACKAGE` to trace a suspect edge without compiling other targets.
2. Include [managed tools](versions/26.4.1-tools.json), launcher metadata, verified server libraries, Fabric nested JARs, [relocated artifacts](crates/cargo-fabric/src/bridge/relocated.rs), development benchmarks and resolved Gradle plugins. Inspect the actual release JAR separately. Keep the reference classpath isolated.
3. Check the canonical repository, archived status, stars and recent releases for every new or changed record. Keep unsupported provenance open. Refresh these counts when a dependency, owner or lockfile changes.
4. For any eventual replacement, verify the relevant Linux tests and compare class origins, generated ABI, notices, offline rebuilds and ordinary JAR contents. Preserve the original behavior and keep digest verification in place.
