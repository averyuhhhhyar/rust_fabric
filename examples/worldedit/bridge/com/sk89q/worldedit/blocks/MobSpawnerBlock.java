// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.blocks;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.jnbt.ListTag;
import com.sk89q.jnbt.ShortTag;
import com.sk89q.jnbt.StringTag;
import com.sk89q.jnbt.Tag;
import com.sk89q.worldedit.world.block.BlockState;
import java.util.HashMap;
import java.util.Map;
import org.enginehub.linbus.tree.LinListTag;
import org.enginehub.linbus.tree.LinTagType;

@Deprecated
public class MobSpawnerBlock extends LegacyBaseBlockWrapper {
    private String mobType;
    private short delay = -1;
    private CompoundTag spawnData;
    private ListTag<?, ?> potentials;
    private final Map<String, Short> parameters = new HashMap<>(Map.of(
        "SpawnCount", (short) 4, "SpawnRange", (short) 4, "MinSpawnDelay", (short) 200,
        "MaxSpawnDelay", (short) 800, "MaxNearbyEntities", (short) 6, "RequiredPlayerRange", (short) 16));

    public MobSpawnerBlock(BlockState state) { this(state, null); }

    public MobSpawnerBlock(BlockState state, String type) {
        super(state);
        mobType = type;
    }

    public String getMobType() { return mobType; }
    public void setMobType(String type) { mobType = type; }
    public short getDelay() { return delay; }
    public void setDelay(short value) { delay = value; }
    @Override @Deprecated public boolean hasNbtData() { return true; }
    @Override public String getNbtId() { return "minecraft:mob_spawner"; }

    @Override
    @Deprecated
    public CompoundTag getNbtData() {
        var tags = new HashMap<String, Tag<?, ?>>();
        tags.put("Delay", new ShortTag(delay));
        parameters.forEach((key, value) -> tags.put(key, new ShortTag(value)));
        // New instances write the entity wrapper. The historical setter consumes
        // a direct SpawnData.id and keeps the supplied payload intact.
        if (spawnData == null) {
            var entity = new CompoundTag(Map.of("id", new StringTag(mobType)));
            tags.put("SpawnData", new CompoundTag(Map.of("entity", entity)));
        } else {
            tags.put("SpawnData", spawnData);
        }
        if (potentials != null) tags.put("SpawnPotentials", potentials);
        return new CompoundTag(tags);
    }

    @Override
    @Deprecated
    public void setNbtData(CompoundTag data) {
        if (data == null) return;
        requireType(data);
        var fields = data.getValue();
        if (!(fields.get("SpawnData") instanceof CompoundTag spawn) || spawn.getString("id").isEmpty()) {
            throw new RuntimeException("Invalid mob spawner data: no SpawnData and/or no Delay");
        }
        mobType = spawn.getString("id");
        spawnData = spawn;
        delay = fields.get("Delay") instanceof ShortTag value ? value.getValue() : -1;
        parameters.replaceAll((key, previous) ->
            fields.get(key) instanceof ShortTag parameter ? parameter.getValue() : previous);
        if (fields.get("SpawnPotentials") instanceof ListTag<?, ?> list) {
            var entries = list.getValue().stream().map(CompoundTag.class::cast).map(CompoundTag::toLinTag).toList();
            potentials = new ListTag<>(LinListTag.of(LinTagType.compoundTag(), entries));
        }
    }
}
