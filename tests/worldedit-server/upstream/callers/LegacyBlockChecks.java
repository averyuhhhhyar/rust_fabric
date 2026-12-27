// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.jnbt.IntTag;
import com.sk89q.jnbt.ListTag;
import com.sk89q.jnbt.ShortTag;
import com.sk89q.jnbt.StringTag;
import com.sk89q.worldedit.blocks.MobSpawnerBlock;
import com.sk89q.worldedit.blocks.SignBlock;
import com.sk89q.worldedit.blocks.SkullBlock;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import org.enginehub.linbus.tree.LinListTag;
import org.enginehub.linbus.tree.LinTagType;

/** Legacy payload operations do not dereference the block state or require a game world. */
@SuppressWarnings("deprecation")
public final class LegacyBlockChecks {
    private LegacyBlockChecks() {}

    public static void main(String[] args) {
        if (!LegacyBlockChecks.class.desiredAssertionStatus()) throw new AssertionError("Enable -ea");
        signs();
        owners();
        spawners();
    }

    private static void signs() {
        String[] input = {"a\"b\n", "", "<&'", "😀"};
        var sign = new SignBlock(null, input);
        assert sign.hasNbtData() && sign.getNbtId().equals("minecraft:sign");
        assert sign.getText() == input;
        assert input[0].equals("{\"text\":\"a\\\"b\\n\"}");
        assert input[1].equals("{\"text\":\"\"}");
        assert input[2].equals("{\"text\":\"\\u003c\\u0026\\u0027\"}");
        System.out.println("RF_RESULT sign " + Arrays.toString(input));
        String[] raw = {"raw"};
        sign.setText(raw);
        assert sign.getText() == raw && raw[0].equals("raw");
        rejected(() -> sign.setText(null), "Can't set null text for a sign");
        sign.setNbtData(null);
        assert sign.getText() == raw;
        rejected(() -> sign.setNbtData(new CompoundTag(Map.of())), "'minecraft:sign' tile entity expected");
        assert sign.getText().length == 4;
        assert Arrays.equals(sign.getText(), new SignBlock(null, null).getText());
        System.out.println("RF_RESULT sign reset " + Arrays.toString(sign.getText()));
    }

    private static void owners() {
        var skull = new SkullBlock(null);
        assert skull.hasNbtData() && skull.getNbtId().equals("skull") && skull.getOwner().isEmpty();
        for (String name : new String[] {null, "", "abc", "x".repeat(16), "x".repeat(17),
                                         "😀".repeat(8), "😀".repeat(8) + "x"}) {
            skull.setOwner(name);
            assert skull.getOwner().equals(name == null || name.length() > 16 ? "" : name);
            assert skull.getOwner().equals(new SkullBlock(null, name).getOwner());
            System.out.println("RF_RESULT skull " + name + "=" + skull.getOwner());
        }
        skull.setOwner("abc");
        skull.setNbtData(null);
        rejected(() -> skull.setNbtData(new CompoundTag(Map.of("id", new IntTag(0)))), "'skull' tile entity expected");
        assert skull.getOwner().equals("abc");
    }

    private static void spawners() {
        var spawner = new MobSpawnerBlock(null, "minecraft:pig");
        assert spawner.hasNbtData() && spawner.getNbtId().equals("minecraft:mob_spawner");
        assert new MobSpawnerBlock(null).getMobType() == null;
        var initial = spawner.getNbtData();
        assert initial.getShort("Delay") == -1 && initial.getShort("SpawnCount") == 4;
        assert initial.getShort("SpawnRange") == 4 && initial.getShort("MaxNearbyEntities") == 6;
        assert initial.getShort("MinSpawnDelay") == 200 && initial.getShort("MaxSpawnDelay") == 800;
        assert initial.getShort("RequiredPlayerRange") == 16 && !initial.containsKey("SpawnPotentials");
        var nested = (CompoundTag) initial.getValue().get("SpawnData");
        var entity = (CompoundTag) nested.getValue().get("entity");
        assert entity.getString("id").equals("minecraft:pig");
        var snapshot = spawner.getNbtReference();
        spawner.setDelay(Short.MIN_VALUE);
        assert new CompoundTag(snapshot.getValue()).getShort("Delay") == -1;
        assert spawner.getNbtData().getShort("Delay") == Short.MIN_VALUE;
        System.out.println("RF_RESULT spawner defaults " + entity.getString("id") + "/" + spawner.getDelay());

        var id = new StringTag(spawner.getNbtId());
        rejected(() -> spawner.setNbtData(initial), "'minecraft:mob_spawner' tile entity expected");
        rejected(() -> spawner.setNbtData(new CompoundTag(Map.of("id", id, "SpawnData", nested))),
            "Invalid mob spawner data: no SpawnData and/or no Delay");
        assert spawner.getDelay() == Short.MIN_VALUE;
        var payload = new CompoundTag(Map.of("id", new StringTag("other:entity"), "value", new IntTag(4)));
        var supplied = new CompoundTag(Map.of(
            "id", id, "SpawnData", payload, "Delay", new ShortTag(Short.MAX_VALUE),
            "SpawnCount", new ShortTag((short) 7), "SpawnRange", new IntTag(99),
            "SpawnPotentials", new ListTag<>(LinListTag.of(LinTagType.compoundTag(), List.of(payload.toLinTag())))));
        spawner.setNbtData(supplied);
        assert spawner.getMobType().equals("other:entity") && spawner.getDelay() == Short.MAX_VALUE;
        spawner.setMobType("new");
        var saved = spawner.getNbtData();
        assert ((CompoundTag) saved.getValue().get("SpawnData")).getString("id").equals("other:entity");
        assert saved.getShort("SpawnCount") == 7 && saved.getShort("SpawnRange") == 4;
        System.out.println("RF_RESULT spawner override " + spawner.getMobType() + "/" + spawner.getDelay());
        spawner.setNbtData(new CompoundTag(Map.of("id", id, "SpawnData", entity, "Delay", new IntTag(1))));
        spawner.setNbtReference(null);
        assert spawner.getMobType().equals("minecraft:pig") && spawner.getDelay() == -1;
        var sparse = spawner.getNbtData();
        assert sparse.getShort("SpawnCount") == 7 && sparse.getListTag("SpawnPotentials").getValue().size() == 1;
        System.out.println("RF_RESULT spawner sparse " + spawner.getMobType() + "/" + spawner.getDelay());
    }

    private static void rejected(Runnable action, String message) {
        try {
            action.run();
            throw new AssertionError("Expected " + message);
        } catch (RuntimeException failure) {
            assert message.equals(failure.getMessage()) : failure;
            System.out.println("RF_RESULT " + failure.getClass().getSimpleName() + " " + failure.getMessage());
        }
    }
}
