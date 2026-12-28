# Hardware ray tracing on Vulkan

The [client mod](src/lib.rs) adds ray-traced lighting to Minecraft 26.4.1. Minecraft draws the world and supplies the camera, color and depth. Rust records compute passes into the game's Vulkan command buffer and combines the result with the scene before the HUD. Lighting can run at a lower resolution while the textures and HUD keep their original detail.

## Run the example

From the repository root, launch an isolated client with the managed tools.

```sh
cargo fabric run client -p raytrace
```

If the client starts with OpenGL, choose **Continue**, select **Vulkan** in Video Settings and restart. To build just the development JAR for this host, run `cargo fabric build -p raytrace --debug`. With the default target directory the file is `target/fabric/raytrace-0.1.0-dev.jar`.

At startup the mod checks Minecraft's active device. A worker prepares the world, upsampling and demo pipelines while the screen shows progress. The remaining time estimate uses the previous run on the same GPU and driver when available.

If a feature is missing or the renderer encounters a Vulkan error, choose **Continue** to turn ray tracing off for this session or **Quit** to close the game. The mod leaves the active graphics backend unchanged. There is no software fallback.

## Tune the image

Open **Options → Ray tracing...**. Try a sunlit wall with an overhang, stained glass over a pool, and a nearby lantern after sunset. Toggle effects individually to inspect their contribution. **Done** saves changes to `config/rust-raytrace.properties`. **Defaults** restores the following starting settings.

| Control | Default | Effect |
| --- | --- | --- |
| Ray tracing | On | Turning this off stops the mod's frame callbacks and terrain updates. |
| Resolution | Half | Native, half or third of each dimension for lighting. A depth-aware pass resolves the result to full size. |
| Rays per pixel | 4 | Choose 1, 2, 4, 8 or 16 ambient occlusion samples per lighting pixel per update. The demo uses this count per pixel. Other effects can trace additional rays. |
| Reflection bounces | 2 | Set 0–8 optical steps. Zero keeps the original glass and water appearance apart from lighting. |
| Sun shadows, Ambient occlusion, Sun shafts | On | Trace direct sunlight, nearby occluders and light along the view ray. |
| Glass, Water | On | Follow reflection and refraction through panes, glass and moving water, including absorption under the surface. |
| Local lights | On | Trace colored light and shadows from nearby emitting blocks using their light levels. |
| Demo inset | Off | Show a separate fixed scene with two spheres for checking the GPU path. |

For fewer lighting pixels, try **Third** and **1** sample. For finer edges, try **Native** before increasing the sample count. More samples and bounces add work per pixel.

## Device and scene limits

- A driver for a compatible GPU, such as a GeForce RTX or Radeon RX with hardware ray queries, must expose `VK_KHR_ray_query`, `VK_KHR_acceleration_structure` and `VK_KHR_deferred_host_operations`. The [framework](../../java/bridge/vulkan/RayQuery.java.in) requests the corresponding features, including buffer device addresses, when Minecraft creates its Vulkan device. The [renderer](src/gpu.rs) also checks compute queue and image format support. CPU devices are rejected.
- The [section stream](../../docs/section-light.md) follows the camera through up to 5 × 5 × 5 loaded sections, transferring at most ten nonempty replacements per tick. A worker meshes owned snapshots. Terrain effects fade between 24 and 32 blocks. The renderer reuses unchanged bottom-level acceleration structures and keeps older resources alive until their last submission has completed.
- The [terrain mesh](src/terrain/geometry.rs) approximates solid blocks with cubes, handles connected glass panes, and uses steps for different water heights. Each waterlogged pane keeps its glass shape and the water around its post and arms. Entities, particles and detailed block models have no ray geometry. Hits outside the screen use [material colors](src/terrain/material.rs). Each 8 × 8 × 8 block region selects up to four nearby light sources.
- Minecraft draws the visible leaves. The [leaf mapper](../../docs/section-light.md#trace-light-through-leaf-cutouts) reads supported cutout faces from the active model. Sunlight, shafts and local light rays check the entering face of each leaf block. Primary, ambient occlusion and optical rays skip leaves. Animated, translucent, nonstandard or weighted models cast no leaf shadows. The renderer keeps up to 4,095 distinct masks per palette.
- With a stationary camera and unchanged terrain, [ambient occlusion](src/history.rs) combines four batches of visibility samples. At the default setting this gives 16 directions per lighting pixel. A camera, terrain, quality or resolution change starts a fresh estimate. Color, sun, glass and water are recomputed every frame. At 1080p with Half resolution, the two frame buffers use about 4 MiB total for these counts. If a buffer would exceed 32 MiB or cannot be allocated, the shader keeps the single-frame estimate.
- The [optics shader](src/optics.wgsl) splits reflected and transmitted light at air, glass and water boundaries. The bounce slider caps how many interfaces the primary path follows. Reflected branches take a single sample. At the limit the shader blends the remaining contribution with the game's original color.
- [Rust and WGSL](src/) define the mod. The [build script](build.rs) validates WGSL and embeds SPIR-V. Rust Fabric generates the Java adapters for the selected services. Render callbacks pass Vulkan handles through Panama. No per-pixel or per-block JNI calls are needed.

## Validate on Linux

Run the [test script](../../scripts/test-vulkan.sh) on a real Vulkan GPU with a graphical session, Bash, Python 3 and GNU coreutils. **Run one Minecraft client at a time.** Wait for each run to finish before starting the next, including across worktrees that share the GPU.

The regular run uses one validation JAR for a Vulkan world, a Vulkan run with ray queries deliberately unavailable, and an OpenGL control. The second command requires the Khronos validation layer and enables synchronization checks. It checks the loader log for layer insertion on the Vulkan instance and device. Its [test mixin](../../tests/gametests/raytrace/java/dev/rustfabric/tests/mixin/MarkerControl.java) disables the game's overlapping AMD diagnostic marker writes. The normal Vulkan run keeps the game's feature selection intact.

```sh
bash scripts/test-vulkan.sh
bash scripts/test-vulkan.sh --sync
bash scripts/test-vulkan.sh --cold
```

The optional `--cold` test starts with ray tracing disabled in a new profile. It checks that the world opens without entering the renderer. It then enables ray tracing in Options, waits for shader preparation, and verifies that disabling and re-enabling stops and resumes frame calls without a second compilation.

The script reads Cargo's target directory and the package version from `cargo metadata`. Each invocation prints a fresh directory under `<target>/audit`, or under `RUST_FABRIC_TEST_ROOT` if you set it to an absolute path. The directory contains the validation JAR, `build.log` and one log per mode, such as `vulkan.log`.

When redirecting either directory, choose a private location outside the checkout so game logs, profiles and screenshots stay out of version control.

Each mode gets a fresh [GameTest profile](../../docs/testing.md). After a successful check the script moves screenshots into `<mode>-screenshots` and removes that mode's disposable client and world. Failed and interrupted profiles remain in the printed directory for diagnosis. Add `--keep` to any command to retain successful profiles too. In retained profiles, look under `raytrace/client-<backend>/screenshots`.

The [fixture](../../tests/gametests/raytrace/java/dev/rustfabric/tests/RaytraceTest.java) checks the graphics backend at startup and again inside the world. It also checks Fancy graphics, unlimited FPS and VSync off. It waits for the scene and adjacent chunks, checks the blocks the client received, and waits for lighting and rendering to finish.

The [GameTest cloud control](../../tests/gametests/raytrace/java/dev/rustfabric/tests/mixin/CloudControl.java) freezes cloud motion so the same sky appears before and after a settings change. It leaves the graphics preset, cloud height and world clock unchanged.

| Log markers | What they verify |
| --- | --- |
| `RT_VIDEO` | The game used the requested backend and video settings, including Vulkan for the run with ray queries disabled. |
| `RUST_RAYTRACE_DEVICE`, `RUST_RAYTRACE_MATCH` | The device accepted the hardware features and a GPU readback of the demo matched the analytic reference within tolerance. |
| `RT_EFFECT`, `RT_BOUNCES`, `RT_IMAGE` | Six effect switches, the bounce slider and the main switch each changed visible pixels in the world. |
| `RT_REFLECTED` | A brighter lamp outside the direct view brightened its reflection in glass. The comparison excludes pixels where the original lighting changed. |
| `RT_DISABLED` | **Continue** returned to the title screen with the settings button disabled. |
| `RT_IDLE` | With lighting and the demo disabled, neither frame callback entered Rust during the 12-tick check. |
| `RUST_RAYTRACE_RELEASED` | The mod dropped its device resources after the graphics queue drained. |

Compare the world, lamps removed, waterline and underwater screenshots to inspect block updates, optical boundaries and a window resize. The tests check that **Quit** is present and leave the client running through **Continue**.

Only validation builds include the one-shot CPU comparison and GPU diagnostics. `RUST_RAYTRACE_MEMORY` counts bytes requested for the mod's explicit Vulkan memory allocations across all heaps and checks for zero live bytes after teardown. Physical VRAM usage and driver allocations are outside that counter. GPU timestamp intervals can include overlapping work and cannot be used as whole-game frame times.

### TODO for Windows and macOS

The runner relies on absolute POSIX paths, GNU file identity and filesystem checks, and Vulkan loader diagnostics. Once Linux validation is complete, verify profile isolation, safe cleanup after client shutdown, native loading and device diagnostics on each platform before reporting results there.
