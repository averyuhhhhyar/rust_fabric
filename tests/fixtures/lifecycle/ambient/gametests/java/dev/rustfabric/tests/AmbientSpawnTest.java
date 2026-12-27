package dev.rustfabric.tests;

import com.mojang.authlib.GameProfile;
import io.netty.channel.embedded.EmbeddedChannel;
import io.netty.util.ReferenceCountUtil;
import java.util.ArrayList;
import java.util.UUID;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerEntityEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.gametest.framework.GameTestServer;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.network.protocol.game.ClientboundPlayerPositionPacket;
import net.minecraft.network.protocol.game.ServerboundAcceptTeleportationPacket;
import net.minecraft.network.protocol.game.ServerboundPlayerLoadedPacket;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerChunkCache;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.tags.BlockTags;
import net.minecraft.util.ProblemReporter;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.MobCategory;
import net.minecraft.world.level.NaturalSpawner;
import net.minecraft.world.level.biome.Biomes;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.gamerules.GameRules;
import net.minecraft.world.level.storage.TagValueOutput;

/** Only the dedicated ambient fixture installs these observers and its plains preset. */
public final class AmbientSpawnTest {
    private static final int MAX_TICKS = 24_000;
    private static final int INTERVAL = 400;
    private static final MobCategory CREATURE = MobCategory.CREATURE;
    private static final StackWalker WALKER = StackWalker.getInstance(StackWalker.Option.RETAIN_CLASS_REFERENCE);
    private static Trial active;

    static {
        ServerEntityEvents.ENTITY_LOAD.register((entity, level) -> {
            var trial = active;
            if (trial != null && trial.level == level && entity instanceof Mob mob
                    && mob.getType().getCategory() == CREATURE) {
                trial.capture(mob);
            }
        });
        ServerTickEvents.END_LEVEL_TICK.register(level -> {
            var trial = active;
            if (trial != null && trial.level == level) trial.capSample();
        });
    }

    @GameTest(maxTicks = MAX_TICKS)
    public void ambientGlider(GameTestHelper test) {
        var level = test.getLevel();
        test.assertTrue(active == null && level.getServer() instanceof GameTestServer && level.players().isEmpty(),
            "Requires an isolated disposable GameTest server");
        var anchor = test.absolutePos(BlockPos.ZERO);
        var site = new BlockPos(anchor.getX() + 8, level.getMinY() + 2, anchor.getZ() + 8);
        test.assertTrue(level.getBiome(site).is(Biomes.PLAINS) && level.isEmptyBlock(site)
            && level.getBlockState(site.below()).is(Blocks.GRASS_BLOCK), "Expected the isolated flat plains preset");
        var trial = new Trial(test, site);
        active = trial;
        level.getGameRules().set(GameRules.SPAWN_MOBS, true, level.getServer());
        for (int tick = 10; tick < MAX_TICKS; tick += 10) test.runAtTickTime(tick, trial::advance);
        test.runBeforeTestEnd(trial::timeout);
    }

    private static final class Trial {
        final GameTestHelper test;
        final ServerLevel level;
        final BlockPos site;
        final EntityType<?> glider;
        final boolean originalRule;
        final ArrayList<Mob> observed = new ArrayList<>();
        final long started = System.nanoTime();
        long since;
        int turf;
        ServerPlayer viewer;
        EmbeddedChannel channel;
        String failure;
        int vanilla;
        int rust;
        int birthsBeforeCap = -1;
        long blockedAt = -1;
        long releasedAt = -1;
        long lastWave = -1;
        long cleared = -1;
        boolean enabled;

        Trial(GameTestHelper test, BlockPos site) {
            this.test = test;
            level = test.getLevel();
            this.site = site;
            glider = BuiltInRegistries.ENTITY_TYPE.getOptional(Identifier.parse("rustfabric_lifecycle:glider"))
                .orElseThrow();
            originalRule = level.getGameRules().get(GameRules.SPAWN_MOBS);
            since = level.getGameTime();
        }

        // The entity load event also fires when a chunk is read. Count only
        // insertions from the game's own spawner inside its normal chunk tick.
        void capture(Mob mob) {
            var frames = WALKER.walk(s -> s.map(StackWalker.StackFrame::getDeclaringClass).toList());
            if (!frames.contains(NaturalSpawner.class) || !frames.contains(ServerChunkCache.class)) return;
            var pos = mob.blockPosition();
            long tick = level.getGameTime();
            if (!enabled || tick % INTERVAL != 0 || viewer == null || viewer.isSpectator()
                    || viewer.distanceToSqr(mob) <= 24 * 24 || !level.getBiome(pos).is(Biomes.PLAINS)
                    || !level.anyPlayerCloseEnoughForSpawning(pos)) {
                failure = "Invalid passive spawn window, biome or player distance at " + pos + " tick " + tick;
                return;
            }
            observed.add(mob);
            lastWave = tick;
            if (mob.getType() == glider) {
                var output = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, level.registryAccess());
                if (pos.getX() % 2 != 0 || !level.getBlockState(pos.below()).is(BlockTags.DIRT)
                        || !mob.save(output)
                        || output.buildResult().getInt("RustFabricData").orElse(mob.getId()) != ~mob.getId()) {
                    failure = "Rust predicate or initialization mismatch at " + pos;
                    return;
                }
                if (rust++ == 0) {
                    System.out.println("[ambient] glider tick=" + tick + " pos=" + pos
                        + " distanceSquared=" + viewer.distanceToSqr(mob));
                }
            } else if (BuiltInRegistries.ENTITY_TYPE.getKey(mob.getType()).getNamespace().equals("minecraft")) {
                if (vanilla++ == 0) System.out.println("[ambient] vanilla " + mob.getType() + " tick=" + tick);
            }
        }

        // 26.4.1 scales the global creature cap by eligible chunks / 17².
        // A herd can overshoot it. Check the next full spawning opportunity,
        // never impose a stricter count on a partially completed herd.
        void capSample() {
            if (!enabled || blockedAt >= 0) return;
            long tick = level.getGameTime();
            if (tick % INTERVAL < INTERVAL - 1 && tick % INTERVAL != 0) return;
            var state = level.getChunkSource().getLastSpawnState();
            if (state == null) return;
            int limit = CREATURE.getMaxInstancesPerChunk() * state.getSpawnableChunkCount() / (17 * 17);
            int population = state.getMobCategoryCounts().getInt(CREATURE);
            if (tick % INTERVAL == INTERVAL - 1) {
                birthsBeforeCap = limit > 0 && population >= limit ? vanilla + rust : -1;
            } else if (birthsBeforeCap >= 0 && limit > 0 && population >= limit
                    && vanilla + rust == birthsBeforeCap) {
                blockedAt = tick;
                System.out.println("[ambient] cap held tick=" + tick + " count=" + population + " limit=" + limit);
            }
        }

        void advance() {
            if (active != this) return;
            try {
                if (failure != null) test.fail(failure);
                if (System.nanoTime() - started > 60_000_000_000L) {
                    timeout();
                    return;
                }
                long now = level.getGameTime();
                if (viewer == null) {
                    if (now - since > INTERVAL) {
                        level.getGameRules().set(GameRules.SPAWN_MOBS, false, level.getServer());
                        connect();
                        since = now;
                    }
                    return;
                }
                drain();
                test.assertTrue(level.players().contains(viewer) && viewer.isAlive() && !viewer.isSpectator(),
                    "Observer must remain active");
                if (!enabled) {
                    var state = level.getChunkSource().getLastSpawnState();
                    if (now - since > INTERVAL && state != null && state.getSpawnableChunkCount() > 0) {
                        prepareGround();
                        enabled = true;
                        level.getGameRules().set(GameRules.SPAWN_MOBS, true, level.getServer());
                        System.out.println("[ambient] enabled tick=" + now + " chunks=" + state.getSpawnableChunkCount());
                    }
                    return;
                }
                if (blockedAt < 0) return;
                if (releasedAt >= 0 && lastWave > releasedAt && vanilla > 0 && rust > 0) {
                    String report = status();
                    close();
                    System.out.println("[ambient] pass " + report);
                    test.succeed();
                    return;
                }
                // Only remove witnessed births, and only after proving a
                // saturated cycle. Let the game rebuild counts on the next tick.
                if (cleared != lastWave) {
                    if (releasedAt < 0) releasedAt = now;
                    clearBirths();
                }
            } catch (RuntimeException | Error e) {
                close();
                throw e;
            }
        }

        // 26.4.1 permits vanilla passive animals on grass. The glider
        // requires the dirt tag, which excludes grass. Keep both surfaces
        // within the simulated area, even on short-distance servers.
        // Coarse dirt remains stable even with normal random ticks enabled.
        void prepareGround() {
            var ground = Blocks.COARSE_DIRT.defaultBlockState();
            test.assertTrue(ground.is(BlockTags.DIRT), "Expected coarse dirt in the glider placement tag");
            for (int x = -64; x < 64; x++) {
                for (int z = -64; z < 64; z++) {
                    if (((x >> 3) & 1) == ((z >> 3) & 1)) continue;
                    var pos = site.offset(x, -1, z);
                    if (level.getChunkSource().getChunkNow(pos.getX() >> 4, pos.getZ() >> 4) != null
                            && level.getBlockState(pos).is(Blocks.GRASS_BLOCK)
                            && level.setBlock(pos, ground, Block.UPDATE_CLIENTS)) turf++;
                }
            }
            test.assertTrue(turf >= 4096, "Expected a loaded mix of coarse dirt and grass");
            System.out.println("[ambient] coarse dirt blocks=" + turf);
        }

        void connect() {
            var profile = new GameProfile(UUID.randomUUID(), "AmbientTest");
            var cookie = CommonListenerCookie.createInitial(profile, false);
            viewer = new ServerPlayer(level.getServer(), level, profile, cookie.clientInformation());
            var wire = new Connection(PacketFlow.SERVERBOUND);
            channel = new EmbeddedChannel(wire);
            level.getServer().getPlayerList().placeNewPlayer(wire, viewer, cookie);
            viewer.setNoGravity(true);
            drain();
            viewer.connection.handleAcceptPlayerLoad(new ServerboundPlayerLoadedPacket());
            viewer.teleportTo(site.getX() + 0.5, site.getY() + 1, site.getZ() + 0.5);
            drain();
        }

        void drain() {
            channel.runPendingTasks();
            channel.flush();
            int count = channel.outboundMessages().size();
            int position = -1;
            for (int i = 0; i < count; i++) {
                Object packet = channel.readOutbound();
                if (packet instanceof ClientboundPlayerPositionPacket move) position = move.id();
                ReferenceCountUtil.release(packet);
            }
            if (position >= 0) {
                viewer.connection.resetPosition();
                viewer.connection.handleAcceptTeleportPacket(new ServerboundAcceptTeleportationPacket(
                    position, viewer.getX(), viewer.getY(), viewer.getZ(), viewer.getYRot(), viewer.getXRot()));
            }
        }

        String status() {
            return "tick=" + level.getGameTime() + " vanilla=" + vanilla + " gliders=" + rust
                + " enabled=" + enabled + " capped=" + blockedAt + " released=" + releasedAt + " last=" + lastWave;
        }

        void clearBirths() {
            observed.forEach(Mob::discard);
            observed.clear();
            cleared = lastWave;
        }

        void close() {
            if (active != this) return;
            active = null;
            level.getGameRules().set(GameRules.SPAWN_MOBS, originalRule, level.getServer());
            try {
                clearBirths();
                var players = level.getServer().getPlayerList();
                if (viewer != null && players.getPlayer(viewer.getUUID()) == viewer) players.remove(viewer);
            } finally {
                if (channel != null) channel.finishAndReleaseAll();
            }
        }

        void timeout() {
            if (active != this) return;
            close();
            test.fail("Ambient spawning timed out " + status());
        }
    }
}
