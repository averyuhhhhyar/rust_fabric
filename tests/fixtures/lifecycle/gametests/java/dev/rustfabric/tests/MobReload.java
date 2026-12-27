package dev.rustfabric.tests;

import java.util.concurrent.CompletableFuture;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.gametest.framework.GameTestServer;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.server.level.TicketType;
import net.minecraft.util.ProblemReporter;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.storage.TagValueOutput;

/** Drive the game's chunk tickets, entity store and reload without injecting a tag. */
final class MobReload {
    private final GameTestHelper test;
    private final ServerLevel level;
    private final ChunkPos chunk;
    private CompletableFuture<?> loading;
    private Mob original;

    MobReload(GameTestHelper test) {
        this.test = test;
        level = test.getLevel();
        ChunkPos center = ChunkPos.containing(test.absolutePos(BlockPos.ZERO));
        // Stay outside the test structures' held chunks and inside the world border.
        chunk = new ChunkPos(center.x() + (center.x() < 0 ? 24 : -24), center.z());
    }

    void start() {
        test.assertTrue(level.getServer() instanceof GameTestServer, "Requires a disposable GameTest world");
        test.assertTrue(!active() && level.getWorldBorder().isWithinBounds(chunk.getMiddleBlockPosition(128)),
            "Expected an unused test chunk inside the border");
        acquire();
        test.onEachTick(this::tick);
    }

    private boolean active() {
        return level.getChunkSource().hasChunk(chunk.x(), chunk.z()) || level.areEntitiesLoaded(chunk.pack());
    }

    private void acquire() {
        // Radius zero requests one full chunk without simulation. This vanilla
        // loading ticket is finite and never saved, even on an aborted run.
        loading = level.getChunkSource().addTicketAndLoadWithRadius(TicketType.PORTAL, chunk, 0);
    }

    private void release() {
        level.getChunkSource().removeTicketWithRadius(TicketType.PORTAL, chunk, 0);
        loading = null;
    }

    private void tick() {
        if (test.getTick() >= 238) {
            if (loading != null) release();
            test.fail("Timed out waiting for mob chunk unload or reload");
            return;
        }
        if (loading == null) {
            if (active() || level.getEntityManager().isLoaded(original.getUUID())) return;
            test.assertTrue(original.getRemovalReason() == Entity.RemovalReason.UNLOADED_TO_CHUNK,
                "Original instance was stored on chunk unload");
            acquire();
            return;
        }
        if (!loading.isDone()) return;
        try {
            loading.join(); // Already complete, propagate any loading exception.
            if (!level.areEntitiesLoaded(chunk.pack())) return;
            if (original == null) {
                store();
            } else {
                verifyReload();
            }
        } finally {
            if (level.areEntitiesLoaded(chunk.pack()) || loading.isCompletedExceptionally()) release();
        }
    }

    private void store() {
        var type = BuiltInRegistries.ENTITY_TYPE.getOptional(Identifier.parse("rustfabric_lifecycle:glider")).orElseThrow();
        var tool = BuiltInRegistries.ITEM.getOptional(Identifier.parse("rustfabric_lifecycle:tool")).orElseThrow();
        original = (Mob)type.create(level, EntitySpawnReason.COMMAND);
        test.assertTrue(original != null, "Create a mob in the remote chunk");
        original.snapTo(chunk.getMiddleBlockPosition(128), 0, 0);
        original.setNoGravity(true);
        var stack = tool.getDefaultInstance();
        stack.setDamageValue(113);
        original.setItemSlot(EquipmentSlot.MAINHAND, stack);
        test.assertTrue(level.addFreshEntity(original) && level.getEntityManager().isLoaded(original.getUUID()),
            "Track the equipped mob before releasing the chunk");
    }

    private void verifyReload() {
        Entity loaded = level.getEntityInAnyDimension(original.getUUID());
        test.assertTrue(loaded != null && loaded != original && loaded.getType() == original.getType()
            && loaded.level() == level && loaded.chunkPosition().equals(chunk), "New instance with saved identity");
        try {
            Mob mob = (Mob)loaded;
            test.assertTrue(mob.isPersistenceRequired(), "Restored persistence flag");
            var held = mob.getItemBySlot(EquipmentSlot.MAINHAND);
            test.assertTrue(held.is(original.getItemBySlot(EquipmentSlot.MAINHAND).getItem())
                && held.getDamageValue() == 113 && held.getMaxDamage() == 300, "Restored custom equipment");
            var output = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, level.registryAccess());
            test.assertTrue(mob.save(output) && output.buildResult().getInt("RustFabricData").orElseThrow()
                == ~original.getId(), "Restored Rust state from the previous instance");
        } finally {
            loaded.discard();
        }
        test.succeed();
    }
}
