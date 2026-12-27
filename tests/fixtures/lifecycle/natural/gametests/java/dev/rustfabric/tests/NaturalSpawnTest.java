package dev.rustfabric.tests;

import com.mojang.authlib.GameProfile;
import io.netty.channel.embedded.EmbeddedChannel;
import java.util.ArrayList;
import java.util.UUID;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.network.Connection;
import net.minecraft.network.protocol.PacketFlow;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.server.network.CommonListenerCookie;
import net.minecraft.util.ProblemReporter;
import net.minecraft.util.RandomSource;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.MobCategory;
import net.minecraft.world.level.NaturalSpawner;
import net.minecraft.world.level.biome.Biomes;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.storage.TagValueOutput;

/** Dedicated, disposable GameTest batch. The vanilla spawner consumes the
 * level RNG directly. Seed that stream only in this isolated fixture. */
public final class NaturalSpawnTest {
    private record Draw(long seed, BlockPos origin) {}

    private static Draw draw(ServerLevel level, EntityType<?> type, BlockPos site) {
        var entries = level.getChunkSource().getGenerator().getMobsAt(
            level, level.structureManager(), MobCategory.CREATURE, site);
        // Replay the first herd attempt of 26.4.1. Compensate for its X/Z
        // offsets so the real weighted draw targets the single prepared tile.
        for (long seed = 0; seed < 1024; seed++) {
            var random = RandomSource.create(seed);
            if (random.nextFloat() == 0) continue;
            int dx = random.nextInt(6) - random.nextInt(6);
            int dz = random.nextInt(6) - random.nextInt(6);
            if (entries.getRandom(random).orElseThrow().type() == type) {
                return new Draw(seed, site.offset(-dx, 0, -dz));
            }
        }
        throw new AssertionError("Missing glider in the loaded plains spawn pool");
    }

    private static void attempt(ServerLevel level, EntityType<?> type, BlockPos site,
            Draw trial, ArrayList<Mob> spawned) {
        var chunk = level.getChunkAt(site);
        level.getRandom().setSeed(trial.seed());
        NaturalSpawner.spawnCategoryForPosition(MobCategory.CREATURE, level, chunk, trial.origin(),
            (candidate, world, pos, source) -> candidate == type && pos.equals(site),
            (mob, source) -> spawned.add(mob));
    }

    @GameTest
    public void weightedGlider(GameTestHelper test) {
        var type = BuiltInRegistries.ENTITY_TYPE.getOptional(Identifier.parse("rustfabric_lifecycle:glider"))
            .orElseThrow();
        var level = test.getLevel();
        var anchor = test.absolutePos(BlockPos.ZERO);
        // Remain in the loaded test chunk, above terrain and other fixtures.
        // The selected X is even as required by the Rust placement predicate.
        var site = new BlockPos((anchor.getX() & ~15) + 8, 223, (anchor.getZ() & ~15) + 8);
        var ground = site.below();
        var before = level.getBlockState(ground);
        test.assertTrue(level.getBiome(site).is(Biomes.PLAINS), "Natural spawn needs a plains test world");
        test.assertTrue(before.isAir() && level.isEmptyBlock(site) && level.isEmptyBlock(site.above()),
            "Disposable spawn column must be empty");
        var trial = draw(level, type, site);
        var cookie = CommonListenerCookie.createInitial(new GameProfile(UUID.randomUUID(), "SpawnTest"), false);
        var observer = new ServerPlayer(level.getServer(), level, cookie.gameProfile(), cookie.clientInformation());
        var wire = new Connection(PacketFlow.SERVERBOUND);
        var channel = new EmbeddedChannel(wire);
        var players = level.getServer().getPlayerList();
        var spawned = new ArrayList<Mob>();
        try {
            players.placeNewPlayer(wire, observer, cookie);
            RecipeBookChecks.check(test, observer);
            observer.snapTo(site.getX() + 0.5, site.getY() - 32, site.getZ() + 0.5, 0, 0);
            level.setBlockAndUpdate(ground, Blocks.STONE.defaultBlockState());
            attempt(level, type, site, trial, spawned);
            test.assertTrue(spawned.isEmpty(), "Rust ground rules must reject stone");
            level.setBlockAndUpdate(ground, Blocks.DIRT.defaultBlockState());
            attempt(level, type, site, trial, spawned);
            test.assertTrue(spawned.size() == 1, "Expected a single naturally spawned glider");
            var glider = spawned.getFirst();
            test.assertTrue(glider.getType() == type && glider.blockPosition().equals(site)
                && level.getEntity(glider.getId()) == glider, "NaturalSpawner must insert the registered mob");
            var output = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, level.registryAccess());
            test.assertTrue(glider.save(output)
                && output.buildResult().getInt("RustFabricData").orElseThrow() == ~glider.getId(),
                "Natural spawn uses the Rust factory");
            DropChecks.check(test, observer, site.west(3));
        } finally {
            try {
                spawned.forEach(Mob::discard);
                level.setBlockAndUpdate(ground, before);
                players.remove(observer);
            } finally {
                channel.finishAndReleaseAll();
            }
        }
        test.succeed();
    }
}
