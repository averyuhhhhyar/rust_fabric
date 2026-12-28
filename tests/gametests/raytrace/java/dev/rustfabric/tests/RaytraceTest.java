package dev.rustfabric.tests;

import com.mojang.blaze3d.systems.RenderSystem;
import java.awt.image.BufferedImage;
import java.io.IOException;
import java.nio.file.Path;
import javax.imageio.ImageIO;
import net.fabricmc.fabric.api.client.gametest.v1.FabricClientGameTest;
import net.fabricmc.fabric.api.client.gametest.v1.context.ClientGameTestContext;
import net.fabricmc.fabric.api.client.gametest.v1.context.TestServerConnection;
import net.minecraft.client.GraphicsPreset;
import net.minecraft.client.Minecraft;
import net.minecraft.client.Options;
import net.minecraft.client.gui.components.AbstractSliderButton;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.gui.screens.options.OptionsScreen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.input.MouseButtonInfo;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.network.chat.Component;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.CrossCollisionBlock;
import net.minecraft.world.level.chunk.status.ChunkStatus;

public final class RaytraceTest implements FabricClientGameTest {
    private static final MouseButtonInfo LEFT = new MouseButtonInfo(0, 0);

    private static void configureVideo(Minecraft client) {
        // Fabric's GameTest defaults override options.txt, including the
        // render distance. Reapply the normal preset even if already selected.
        var settings = client.options;
        if (settings.graphicsPreset().get() == GraphicsPreset.FANCY)
            settings.applyGraphicsPreset(GraphicsPreset.FANCY);
        else
            settings.graphicsPreset().set(GraphicsPreset.FANCY);
        settings.enableVsync().set(false);
        settings.framerateLimit().set(Options.UNLIMITED_FRAMERATE_CUTOFF);
    }

    private static void verifyVideo(Minecraft client, String backend) {
        String current = RenderSystem.getDevice().getDeviceInfo().backendName();
        if (!backend.equalsIgnoreCase(current))
            throw new AssertionError("Backend changed from " + backend + " to " + current);
        var settings = client.options;
        if (settings.enableVsync().get()
            || settings.framerateLimit().get() != Options.UNLIMITED_FRAMERATE_CUTOFF
            || settings.graphicsPreset().get() != GraphicsPreset.FANCY
            || settings.renderDistance().get() != 16 || settings.simulationDistance().get() != 12)
            throw new AssertionError("GameTest changed video settings");
        System.out.println("RT_VIDEO preset=fancy vsync=false fps=unlimited render=16 simulation=12 backend=" + current);
    }

    private static boolean playerLoaded(Minecraft client) {
        if (client.level == null || client.player == null) return false;
        var pos = client.player.chunkPosition();
        return client.level.getChunkSource().getChunk(pos.x(), pos.z(), ChunkStatus.FULL, false) != null;
    }

    private static boolean sceneLoaded(Minecraft client) {
        if (client.level == null || client.player == null || !client.player.isSpectator()
            || !client.player.blockPosition().equals(new BlockPos(0, 67, -10))) return false;
        // At distance 16 the server's tracked radius excludes the corners of
        // Fabric's download square. Require the whole floor (x=-18..18,
        // z=-14..27) plus one chunk of neighbors on every side.
        var chunks = client.level.getChunkSource();
        for (int x = -3; x <= 2; x++) {
            for (int z = -2; z <= 2; z++) {
                if (chunks.getChunk(x, z, ChunkStatus.FULL, false) == null) return false;
            }
        }
        return true;
    }

    private static boolean sceneBuilt(Minecraft client) {
        return sceneLoaded(client)
            && client.level.getBlockState(new BlockPos(-18, 61, -14)).getBlock() == Blocks.SMOOTH_QUARTZ
            && client.level.getBlockState(new BlockPos(18, 61, 27)).getBlock() == Blocks.SMOOTH_QUARTZ
            && client.level.getBlockState(new BlockPos(1, 65, -1)).getBlock() == Blocks.GLASS
            && client.level.getBlockState(new BlockPos(-1, 61, 0)).getBlock() == Blocks.WATER
            && client.level.getBlockState(new BlockPos(9, 62, 0)).getBlock() == Blocks.LANTERN;
    }

    private static boolean poolUpdated(Minecraft client) {
        if (client.level == null) return false;
        var lamp = client.level.getBlockState(new BlockPos(-7, 60, 6));
        if (lamp.getBlock() != Blocks.SOUL_LANTERN || lamp.getFluidState().isEmpty()
            || lamp.getLightEmission() <= 0) return false;
        for (int y = 60; y <= 62; y++) {
            var pane = client.level.getBlockState(new BlockPos(-6, y, 5));
            var key = BuiltInRegistries.BLOCK.getKey(pane.getBlock());
            boolean submerged = !pane.getFluidState().isEmpty();
            if (!key.toString().equals("minecraft:light_blue_stained_glass_pane")
                || !pane.getValue(CrossCollisionBlock.EAST) || !pane.getValue(CrossCollisionBlock.WEST)
                || submerged != (y < 62)) return false;
        }
        return true;
    }

    // The validation-only export packs world entries in the high word
    // and demo entries in the low word. Regular release JARs omit the export.
    private static long calls() {
        try {
            return (long) Class.forName("dev.rustfabric.raytrace.Native")
                .getMethod("renderCalls").invoke(null);
        } catch (ClassNotFoundException e) {
            return -1;
        } catch (ReflectiveOperationException e) {
            throw new AssertionError(e);
        }
    }

    private static void verifyIdle(ClientGameTestContext context) {
        long before = calls();
        context.waitTicks(12);
        if (before == -1) return;
        if (calls() != before) throw new AssertionError("Disabled frame entered Rust");
        System.out.println("RT_IDLE transitions=0");
    }

    private static Button find(Minecraft client, String prefix) {
        return client.gui.screen().children().stream().filter(Button.class::isInstance)
            .map(Button.class::cast).filter(b -> b.getMessage().getString().startsWith(prefix))
            .findFirst().orElseThrow(() -> new AssertionError("Missing " + prefix));
    }

    private static void press(ClientGameTestContext context, String prefix) {
        context.runOnClient(client -> {
            var button = find(client, prefix);
            if (!button.active) throw new AssertionError("Inactive " + prefix);
            button.onPress(LEFT);
        });
    }

    private static void options(ClientGameTestContext context) {
        context.runOnClient(client ->
            client.gui.setScreen(new OptionsScreen(client.gui.screen(), client.options)));
        press(context, "Ray tracing...");
    }

    private static void closeOptions(ClientGameTestContext context) {
        context.clickScreenButton("gui.done");
        context.waitForScreen(OptionsScreen.class);
        context.clickScreenButton("gui.done");
    }

    private static void bounces(ClientGameTestContext context, int value) {
        context.runOnClient(client -> {
            var slider = client.gui.screen().children().stream()
                .filter(AbstractSliderButton.class::isInstance).map(AbstractSliderButton.class::cast)
                .findFirst().orElseThrow();
            int x = slider.getX() + 4 + (slider.getWidth() - 8) * value / 8;
            slider.onClick(new MouseButtonEvent(x, slider.getY() + 5, LEFT), false);
            if (!slider.getMessage().getString().endsWith(Integer.toString(value)))
                throw new AssertionError("bounce control");
        });
    }

    private static void exerciseSettings(ClientGameTestContext context) {
        options(context);
        press(context, "Defaults");
        context.waitTicks(2);
        context.takeScreenshot("rt-settings");
        press(context, "Rays per pixel");
        bounces(context, 0);
        closeOptions(context);
        options(context);
        context.runOnClient(client -> {
            if (!find(client, "Rays per pixel").getMessage().getString().endsWith("8"))
                throw new AssertionError("ray count was lost");
        });
        press(context, "Defaults");
        press(context, "Demo inset");
        closeOptions(context);
    }

    private static int changed(Path a, Path b, int threshold, int fromPercent, int toPercent) {
        try {
            BufferedImage before = ImageIO.read(a.toFile());
            BufferedImage after = ImageIO.read(b.toFile());
            if (after.getWidth() != before.getWidth() || after.getHeight() != before.getHeight())
                throw new AssertionError("Comparison requires the same window dimensions");
            int first = before.getWidth() * fromPercent / 100;
            int end = before.getWidth() * toPercent / 100;
            int count = 0;
            for (int y = 0; y < before.getHeight(); y++) {
                for (int x = first; x < end; x++) {
                    int p = before.getRGB(x,y), q = after.getRGB(x,y);
                    int delta = 0;
                    for (int c = 0; c < 24; c += 8)
                        delta += Math.abs((p >> c & 255) - (q >> c & 255));
                    if (delta > threshold) count++;
                }
            }
            return count;
        } catch (IOException e) {
            throw new AssertionError(e);
        }
    }

    private static Path capture(ClientGameTestContext context, String image, int ticks, String... controls) {
        options(context);
        press(context, "Defaults");
        for (var control : controls) press(context, control);
        closeOptions(context);
        context.waitTicks(ticks);
        return context.takeScreenshot("rt-" + image);
    }

    private static void checkEffect(ClientGameTestContext context, Path lit, String effect,
                                    int threshold, int start, int end) {
        // Keep water animation outside the comparison region of unrelated effects.
        var without = capture(context, "no-" + effect.replace(' ', '-'), 8, effect);
        int pixels = changed(lit, without, threshold, start, end);
        System.out.println("RT_EFFECT " + effect + " changed=" + pixels);
        if (pixels < 64) throw new AssertionError("No visible " + effect + " response");
    }

    private static void checkBounces(ClientGameTestContext context, Path lit) {
        options(context);
        press(context, "Defaults");
        bounces(context, 0);
        closeOptions(context);
        context.waitTicks(8);
        var zero = context.takeScreenshot("rt-no-bounces");
        // The left side contains the glass wall, away from animated water.
        int pixels = changed(lit, zero, 8, 0, 48);
        System.out.println("RT_BOUNCES changed=" + pixels);
        if (pixels < 64) throw new AssertionError("Bounce slider had no visible effect");
    }

    private static int anchorLevel(Minecraft client) {
        if (client.level == null) return 0;
        var state = client.level.getBlockState(new BlockPos(6, 62, -10));
        if (state.getBlock() != Blocks.RESPAWN_ANCHOR || !state.isSolidRender()) return 0;
        return state.getLightEmission();
    }

    private static Path mirror(ClientGameTestContext context, int level, int steps) {
        options(context);
        press(context, "Defaults");
        for (var name : new String[] {"Sun shadows", "Ambient occlusion", "Water", "Sun shafts", "Local lights"})
            press(context, name);
        bounces(context, steps);
        closeOptions(context);
        if (steps == 0) {
            // Glass is the only selected effect. Zero bounces must pause both passes.
            verifyIdle(context);
        } else {
            // Stream at most 125 sections at ten per tick, then allow 12 ticks for rendering.
            long before = calls();
            context.waitTicks(13 + 12);
            long after = calls();
            if (before != -1 && ((after >>> 32) <= (before >>> 32) || (int)after != (int)before))
                throw new AssertionError("Expected only world lighting to resume");
        }
        return context.takeScreenshot("rt-lamp-" + level + "-" + steps);
    }

    private static void checkReflection(int level, Path dimBase, Path dim, Path fullBase, Path full) {
        if (level <= 0 || level >= 15) throw new AssertionError("Expected a dim anchor");
        try {
            var low = ImageIO.read(dim.toFile());
            var high = ImageIO.read(full.toFile());
            var a = ImageIO.read(dimBase.toFile());
            var b = ImageIO.read(fullBase.toFile());
            int w = low.getWidth(), h = low.getHeight();
            for (var other : new BufferedImage[] {high, a, b})
                if (other.getWidth() != w || other.getHeight() != h)
                    throw new AssertionError("Mirror window dimensions changed");
            // The anchor is outside the direct view. Its virtual image in
            // the glass at z=-1 is centered near (6.5, 62.5, 7.5).
            int brighter = 0, longest = 0;
            for (int y = h * 43 / 100; y < h * 62 / 100; y++) {
                int run = 0;
                for (int x = w / 4; x < w * 46 / 100; x++) {
                    // Exclude changes to the game's own block lighting.
                    if (a.getRGB(x, y) != b.getRGB(x, y)) {
                        run = 0;
                        continue;
                    }
                    int p = low.getRGB(x, y), q = high.getRGB(x, y);
                    int red = (q >> 16 & 255) - (p >> 16 & 255);
                    int green = (q >> 8 & 255) - (p >> 8 & 255);
                    int blue = (q & 255) - (p & 255);
                    // A warm reflected patch must include adjacent pixels.
                    if (red >= 3 && green >= 2 && blue >= 1 && red >= green && green >= blue) {
                        brighter++;
                        longest = Math.max(longest, ++run);
                    } else {
                        run = 0;
                    }
                }
            }
            System.out.println("RT_REFLECTED levels=" + level + "/15 brighter=" + brighter + " run=" + longest);
            if (brighter < 64 || longest < 6)
                throw new AssertionError("No reflected lamp intensity response");
        } catch (IOException e) {
            throw new AssertionError(e);
        }
    }

    private static long worldFrames() {
        long current = calls();
        if (current == -1L || (int)current != 0)
            throw new AssertionError("Expected the world renderer only, saw " + current);
        return current >>> 32;
    }

    private static final class CompetingScreen extends Screen {
        CompetingScreen() { super(Component.literal("Other screen")); }
    }

    private static boolean startupVisible(Minecraft client) {
        var screen = client.gui.screen();
        return screen != null && screen.getClass().getSimpleName().equals("Startup");
    }

    private static void interruptStartup(ClientGameTestContext context) {
        context.waitFor(RaytraceTest::startupVisible);
        context.runOnClient(client -> {
            if (!startupVisible(client)) throw new AssertionError("Missed the first startup");
            client.gui.setScreen(new CompetingScreen());
        });
        // Remain visible longer than startup's minimum display time.
        context.waitTicks(16);
        context.runOnClient(client -> {
            if (!(client.gui.screen() instanceof CompetingScreen) || worldFrames() != 0)
                throw new AssertionError("Startup took over another screen or enabled rendering early");
            client.gui.setScreen(new OptionsScreen(null, client.options));
        });
        context.waitFor(RaytraceTest::startupVisible);
        System.out.println("RT_COLD interrupted startup resumed");
    }

    // With persisted settings off the title appears without a Startup screen.
    // Exercise the first compilation from a live level, then a warm restart.
    private static void coldDisabled(ClientGameTestContext context, String backend) {
        context.waitForScreen(TitleScreen.class);
        context.runOnClient(RaytraceTest::configureVideo);
        context.waitTicks(15);
        if (calls() != 0) throw new AssertionError("Cold-disabled title entered Rust");
        System.out.println("RT_COLD title calls=0");
        try (var world = context.worldBuilder().create()) {
            context.waitFor(RaytraceTest::playerLoaded, TestServerConnection.DEFAULT_CHUNK_LOAD_TIMEOUT);
            world.getConnection().waitForChunksRender(false);
            context.runOnClient(c -> {
                verifyVideo(c, backend);
                if (Boolean.getBoolean("rustfabric.tests.fullHd")) c.getWindow().setWindowed(1920, 1080);
            });
            context.waitTicks(15);
            verifyIdle(context);
            if (calls() != 0) throw new AssertionError("Cold-disabled world entered Rust");
            System.out.println("RT_COLD world calls=0");
            context.takeScreenshot("rt-cold-disabled");

            options(context);
            press(context, "Ray tracing  ");
            System.out.println("RT_COLD enable");
            context.clickScreenButton("gui.done");
            interruptStartup(context);
            context.waitTicks(2);
            context.takeScreenshot("rt-cold-startup");
            context.waitForScreen(OptionsScreen.class);
            context.clickScreenButton("gui.done");
            context.waitFor(c -> worldFrames() > 0);
            context.waitTicks(24);
            long active = worldFrames();
            System.out.println("RT_COLD active world=" + active);
            context.takeScreenshot("rt-cold-active");

            options(context);
            press(context, "Ray tracing  ");
            closeOptions(context);
            context.waitTicks(5);
            verifyIdle(context);
            long stopped = worldFrames();
            if (stopped < active || active == 0) throw new AssertionError("Lost rendering state");
            System.out.println("RT_COLD disabled world=" + stopped);

            options(context);
            press(context, "Ray tracing  ");
            closeOptions(context);
            context.waitFor(c -> worldFrames() > stopped);
            context.waitTicks(10);
            System.out.println("RT_COLD resumed world=" + worldFrames());
        }
        System.out.println("RF_RAYTRACE_TEST_COMPLETE");
    }

    @Override
    public void runTest(ClientGameTestContext context) {
        String backend = context.computeOnClient(c -> RenderSystem.getDevice().getDeviceInfo().backendName());
        boolean available = backend.equalsIgnoreCase("Vulkan")
            && !Boolean.getBoolean("rustfabric.vulkan.disableRayQuery");
        if (Boolean.getBoolean("rustfabric.tests.coldDisabled")) {
            if (!available) throw new AssertionError("Cold startup requires Vulkan ray queries");
            coldDisabled(context, backend);
            return;
        }
        context.waitFor(RaytraceTest::startupVisible);
        context.waitTicks(2);
        context.takeScreenshot(available ? "rt-startup" : "rt-unavailable");
        if (!available) {
            context.runOnClient(c -> find(c,"Quit"));
            press(context,"Continue");
        }
        context.waitForScreen(TitleScreen.class);
        context.runOnClient(RaytraceTest::configureVideo);
        if (available) {
            exerciseSettings(context);
        } else {
            context.runOnClient(c -> {
                var title = c.gui.screen();
                c.gui.setScreen(new OptionsScreen(title, c.options));
                if (find(c, "Ray tracing...").active) throw new AssertionError("Continue left RT enabled");
                c.gui.setScreen(title);
            });
            System.out.println("RT_DISABLED");
        }

        try (var world = context.worldBuilder().create()) {
            context.waitFor(RaytraceTest::playerLoaded, TestServerConnection.DEFAULT_CHUNK_LOAD_TIMEOUT);
            // Still drain Fabric's lighting and render queues after each check.
            world.getConnection().waitForChunksRender(false);
            context.runOnClient(c -> verifyVideo(c, backend));
            if (available) {
                var server = world.getServer();
                server.runCommand("gamemode spectator @a");
                server.runCommand("tp @a 0.5 67 -9.5 0 18");
                context.waitFor(RaytraceTest::sceneLoaded, TestServerConnection.DEFAULT_CHUNK_LOAD_TIMEOUT);
                for (String cmd : new String[] {
                    "gamerule advance_time false", "time set 8300", "weather clear",
                    "fill -18 57 -14 18 61 27 smooth_quartz",
                    "fill -15 62 13 15 69 13 dark_prismarine",
                    "fill -8 62 9 -6 67 11 copper_block",
                    "fill 5 62 9 7 68 11 red_concrete",
                    "fill 1 62 -1 8 65 -1 glass",
                    "fill 3 62 4 6 66 4 orange_stained_glass",
                    "fill -10 60 -4 -1 61 8 water",
                    "fill -10 59 -4 -1 59 -3 dark_prismarine",
                    "fill -10 59 1 -1 59 2 dark_prismarine",
                    "fill -10 59 5 -1 59 6 dark_prismarine",
                    "fill -4 60 0 -3 60 4 cut_copper",
                    "fill -8 62 0 -6 64 1 sea_lantern",
                    "fill -2 62 7 2 68 8 quartz_pillar",
                    "fill -12 69 8 12 69 12 stone_bricks",
                    "fill 0 69 0 7 69 4 light_blue_stained_glass",
                    "setblock 3 63 3 glowstone",
                    "setblock -4 62 10 soul_lantern",
                    "setblock 9 62 0 lantern"
                }) server.runCommand(cmd);
                context.waitFor(RaytraceTest::sceneBuilt, TestServerConnection.DEFAULT_CHUNK_LOAD_TIMEOUT);
                world.getConnection().waitForChunksRender(false);
                context.runOnClient(c -> {
                    if (!c.gui.hud.isHidden()) c.gui.hud.toggle();
                    if (Boolean.getBoolean("rustfabric.tests.fullHd")) {
                        c.getWindow().setWindowed(1920, 1080);
                    }
                });
                context.waitTicks(35);
                context.takeScreenshot("rt-preview");
                long preview = calls();
                Path lit = capture(context, "world", 40);
                long start = calls();
                context.waitTicks(8);
                long end = calls();
                if (start != -1 && ((int)preview == 0 || (int)end != (int)start || (end >>> 32) <= (start >>> 32)))
                    throw new AssertionError("Unexpected demo/world transition counts");
                checkEffect(context, lit, "Sun shadows", 8, 0, 48);
                checkEffect(context, lit, "Ambient occlusion", 5, 0, 48);
                checkEffect(context, lit, "Glass", 8, 0, 48);
                checkEffect(context, lit, "Water", 12, 54, 100);
                checkEffect(context, lit, "Sun shafts", 0, 0, 48);
                checkBounces(context, lit);
                capture(context, "native", 36, "Resolution", "Resolution");
                capture(context, "economy", 36, "Resolution", "Rays per pixel", "Rays per pixel", "Rays per pixel");
                Path off = capture(context, "off", 10, "Ray tracing  ");
                verifyIdle(context);
                int pixels = changed(lit, off, 12, 0, 100);
                System.out.println("RT_IMAGE changed=" + pixels);
                if (pixels < 1000) throw new AssertionError("Missing visible world illumination");
                Path restored = capture(context, "restored", 32);
                if (changed(lit, restored, 10, 0, 48) > 300)
                    throw new AssertionError("Re-enabled lighting differed on static terrain");
                server.runCommand("time set 10900");
                context.waitTicks(16);
                context.takeScreenshot("rt-sunset");
                server.runCommand("time set 15000");
                context.waitTicks(16);
                var night = context.takeScreenshot("rt-night");
                checkEffect(context, night, "Local lights", 4, 0, 48);
                capture(context, "night-restored", 8);
                server.runCommand("setblock 3 63 3 air");
                server.runCommand("setblock 9 62 0 air");
                context.waitTicks(24);
                var dark = context.takeScreenshot("rt-lamps-removed");
                if (changed(night, dark, 10, 0, 48) < 80) throw new AssertionError("Lamp edits were invisible");
                server.runCommand("setblock 6 62 -10 respawn_anchor[charges=1]");
                context.waitFor(c -> anchorLevel(c) > 0 && anchorLevel(c) < 15);
                world.getConnection().waitForChunksRender(false);
                int level = context.computeOnClient(RaytraceTest::anchorLevel);
                Path dimBase = mirror(context, level, 0);
                Path dim = mirror(context, level, 1);
                server.runCommand("setblock 6 62 -10 respawn_anchor[charges=4]");
                context.waitFor(c -> anchorLevel(c) == 15);
                world.getConnection().waitForChunksRender(false);
                Path fullBase = mirror(context, 15, 0);
                checkReflection(level, dimBase, dim, fullBase, mirror(context, 15, 1));
                server.runCommand("setblock 6 62 -10 air");
                options(context);
                press(context, "Defaults");
                closeOptions(context);
                server.runCommand("time set 12000");
                // A glass pool divider touches water on both sides. The pane
                // behind it crosses the vertical section boundary at y=64.
                server.runCommand("fill -8 60 3 -3 62 3 glass");
                server.runCommand("fill -7 62 5 -4 64 5 light_blue_stained_glass_pane");
                server.runCommand("tp @a 2.5 62.15 -3.5 63 4");
                context.waitTicks(18);
                context.takeScreenshot("rt-waterline");
                // Dirty a section, cross the water surface, and resize on
                // consecutive frames. The renderer has two frames in flight.
                server.runCommand("fill -4 60 0 -3 60 2 sea_lantern");
                server.runCommand("tp @a -4.5 59.95 -2.5 8 -17");
                context.runOnClient(c -> c.getWindow().setWindowed(1003, 593));
                context.waitTicks(24);
                context.takeScreenshot("rt-underwater");
                // Keep the previous camera, divider and dry upper panes. Extend
                // the row into the pool and place a light behind it.
                server.runCommand("fill -7 60 5 -4 61 5 light_blue_stained_glass_pane[waterlogged=true]");
                server.runCommand("setblock -7 60 6 soul_lantern[waterlogged=true]");
                context.waitFor(RaytraceTest::poolUpdated, TestServerConnection.DEFAULT_CHUNK_LOAD_TIMEOUT);
                world.getConnection().waitForChunksRender(false);
                context.waitTicks(24);
                context.takeScreenshot("rt-waterlogged");
                context.runOnClient(c -> { if (c.gui.hud.isHidden()) c.gui.hud.toggle(); });
            } else {
                context.waitTicks(8);
                verifyIdle(context);
                context.takeScreenshot("rt-continued");
            }
        }
        System.out.println("RF_RAYTRACE_TEST_COMPLETE");
    }
}
