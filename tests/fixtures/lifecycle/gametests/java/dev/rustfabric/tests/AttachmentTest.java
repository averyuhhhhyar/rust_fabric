package dev.rustfabric.tests;

import dev.tests.rustfabric_1lifecycle.AttachmentProbe;
import dev.tests.rustfabric_1lifecycle.ContentAttachments;
import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import net.fabricmc.fabric.api.attachment.v1.AttachmentTarget;
import net.fabricmc.fabric.api.attachment.v1.AttachmentType;
import net.fabricmc.fabric.api.entity.event.v1.ServerPlayerEvents;
import net.fabricmc.fabric.api.event.player.PlayerPickItemEvents;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.resources.Identifier;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.util.ProblemReporter;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntitySpawnRequest;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.storage.TagValueOutput;

public final class AttachmentTest {
    private static AttachmentType<?> type(String key) {
        return ContentAttachments.type(Identifier.fromNamespaceAndPath("rustfabric_lifecycle", key));
    }

    static void verify(Entity entity, Integer visits, Boolean flag, Boolean session) {
        if (entity instanceof ServerPlayer && (Integer.valueOf(1).equals(visits)
                || Integer.valueOf(2).equals(visits))) AttachmentProbe.session(visits);
        var target = (AttachmentTarget) entity;
        if (!Objects.equals(target.getAttached(type("visits")), visits)
                || !Objects.equals(target.getAttached(type("flag")), flag)
                || !Objects.equals(target.getAttached(type("session")), session)) {
            throw new AssertionError("Wrong entity attachment values for " + entity.getUUID());
        }
    }

    @GameTest
    public void copyAndRemove(GameTestHelper test) {
        test.assertTrue(type("visits").isPersistent() && type("visits").copyOnDeath()
            && type("flag").isPersistent() && !type("flag").copyOnDeath()
            && !type("session").isPersistent() && !type("session").isSynced(), "Selected lifecycle policies");
        for (boolean alive : new boolean[] {false, true}) {
            var old = (ServerPlayer) test.makeMockServerPlayer(GameType.SURVIVAL);
            var replacement = (ServerPlayer) test.makeMockServerPlayer(GameType.SURVIVAL);
            verify(old, null, null, null);
            var changes = new ArrayList<String>();
            ((AttachmentTarget) old).onAttachedSet(type("visits")).register(
                (before, after) -> changes.add(before + ">" + after));
            ServerPlayerEvents.COPY_FROM.invoker().copyFromPlayer(old, replacement, alive);
            test.assertTrue(changes.equals(List.of("null>0", "0>-2147483648")), "Ordered Fabric change notification");
            verify(old, Integer.MIN_VALUE, false, true);
            verify(replacement, null, null, null);
            AttachmentProbe.changes(old, replacement);
            ServerPlayerEvents.COPY_FROM.invoker().copyFromPlayer(old, replacement, alive);
            for (var player : List.of(old, replacement)) {
                Object receipt = ((AttachmentTarget) player).getAttached(type("observer"));
                test.assertTrue(Integer.valueOf((int) player.getUUID().getLeastSignificantBits()).equals(receipt),
                    "Primitive callback identity for each instance");
            }
            verify(old, Integer.MIN_VALUE, false, true);
            verify(replacement, null, null, null);
            // Exercise Fabric's real transfer listener for both death and live replacement.
            ServerPlayerEvents.AFTER_RESPAWN.invoker().afterRespawn(old, replacement, alive);
            verify(replacement, Integer.MIN_VALUE, alive ? false : null, alive ? true : null);
            if (alive) roundTrip(test, old);
        }
        test.succeed();
    }

    private static void roundTrip(GameTestHelper test, ServerPlayer player) {
        var cow = BuiltInRegistries.ENTITY_TYPE.getOptional(Identifier.parse("minecraft:cow")).orElseThrow();
        var entity = test.spawn(cow, new BlockPos(1, 1, 1));
        PlayerPickItemEvents.ENTITY.invoker().onPickItemFromEntity(player, entity, true);
        verify(entity, Integer.MAX_VALUE, false, true);
        var level = test.getLevel();
        var output = TagValueOutput.createWithContext(ProblemReporter.DISCARDING, level.registryAccess());
        test.assertTrue(entity.save(output), "Save attached entity");
        var copy = EntityType.loadEntityRecursive(output.buildResult(), level,
            new EntitySpawnRequest(EntitySpawnReason.LOAD, false), e -> e);
        test.assertTrue(copy != null && copy != entity && copy.getUUID().equals(entity.getUUID()), "Restore entity");
        verify(copy, Integer.MAX_VALUE, false, null);
        entity.discard();
    }
}
