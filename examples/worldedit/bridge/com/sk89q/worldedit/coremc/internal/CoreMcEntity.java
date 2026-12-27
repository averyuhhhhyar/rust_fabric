// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.coremc.internal;

import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.entity.Entity;
import com.sk89q.worldedit.entity.metadata.EntityProperties;
import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.entity.EntityTypes;
import dev.rustfabric.worldedit.NativeNbt;
import java.lang.ref.WeakReference;
import java.util.Objects;
import net.minecraft.core.registries.Registries;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.world.level.storage.TagValueOutput;

/** Look up the current world on each access without extending the entity's lifetime. */
public final class CoreMcEntity implements Entity {
    private final CoreMcPlatform platform;
    private final WeakReference<net.minecraft.world.entity.Entity> reference;

    public CoreMcEntity(CoreMcPlatform platform, net.minecraft.world.entity.Entity entity) {
        this.platform = platform;
        this.reference = new WeakReference<>(Objects.requireNonNull(entity));
    }

    @Override
    public BaseEntity getState() {
        var entity = reference.get();
        if (entity == null) return null;

        // Save on the game thread. Only the detached compound escapes into lazy conversion.
        CompoundTag snapshot = CoreMcLoggingProblemReporter.with(
            () -> "serializing entity " + entity.getStringUUID(),
            reporter -> {
                var output = TagValueOutput.createWithContext(reporter, entity.registryAccess());
                return entity.save(output) ? output.buildResult() : null;
            });
        if (snapshot == null) return null;

        var id = entity.registryAccess().lookupOrThrow(Registries.ENTITY_TYPE).getKey(entity.getType());
        if (id == null) return null;
        return new BaseEntity(EntityTypes.get(id.toString()),
            LazyReference.from(() -> NativeNbt.fromMinecraft(snapshot)));
    }

    @Override
    public Location getLocation() {
        var entity = reference.get();
        if (entity == null) return new Location(NullWorld.getInstance());
        return new Location(platform.getAdapter().fromNativeWorld(entity.level()),
            entity.getX(), entity.getY(), entity.getZ(), entity.getYRot(), entity.getXRot());
    }

    @Override
    public boolean setLocation(Location location) {
        // CoreMcEntity does not expose teleportation through Locatable.
        return false;
    }

    @Override
    public Extent getExtent() {
        var entity = reference.get();
        return entity == null ? NullWorld.getInstance() : platform.getAdapter().fromNativeWorld(entity.level());
    }

    @Override
    public boolean remove() {
        var entity = reference.get();
        if (entity != null) entity.remove(net.minecraft.world.entity.Entity.RemovalReason.KILLED);
        return true;
    }

    @Override
    @SuppressWarnings("unchecked")
    public <T> T getFacet(Class<? extends T> type) {
        var entity = reference.get();
        if (entity == null || !EntityProperties.class.isAssignableFrom(type)) return null;
        return (T) new CoreMcEntityProperties(entity);
    }
}
