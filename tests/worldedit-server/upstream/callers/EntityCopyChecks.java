// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.function.entity.ExtentEntityCopy;
import com.sk89q.worldedit.function.visitor.EntityVisitor;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.AffineTransform;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.entity.EntityType;
import com.sk89q.worldedit.world.entity.EntityTypes;
import com.sk89q.worldedit.regions.CuboidRegion;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Map;
import org.enginehub.linbus.tree.LinByteTag;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinIntArrayTag;
import org.enginehub.linbus.tree.LinLongTag;
import org.enginehub.linbus.tree.LinNumberTag;
import org.enginehub.linbus.tree.LinShortTag;
import org.enginehub.linbus.tree.LinStringTag;
import org.enginehub.linbus.tree.LinTag;

public final class EntityCopyChecks {
    private EntityCopyChecks() {}

    private static void register() {
        var id = "minecraft:item_frame";
        EntityType.REGISTRY.register(id, new EntityType(id));
        // The stock converter asks the selected platform which hanging format to emit.
        Platform platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (obj, method, args) -> switch (method.getName()) {
                case "hashCode" -> System.identityHashCode(obj);
                case "equals" -> obj == args[0];
                case "getPlatformName", "getVersion", "toString" -> "test";
                case "getCapabilities" -> Map.of(Capability.WORLD_EDITING, Preference.NORMAL);
                case "getDataVersion" -> 4325;
                default -> throw new AssertionError(method);
            });
        var instance = WorldEdit.getInstance();
        instance.getPlatformManager().register(platform);
        instance.getEventBus().post(new PlatformsRegisteredEvent());
    }

    private static BlockArrayClipboard clipboard() {
        return new BlockArrayClipboard(new CuboidRegion(BlockVector3.ZERO, BlockVector3.at(2, 2, 2)));
    }

    private static void copy(boolean legacy, AffineTransform transform) throws Exception {
        var input = clipboard();
        var output = clipboard();
        var data = new java.util.LinkedHashMap<String, LinTag<?>>();
        if (legacy) {
            data.put("TileX", LinLongTag.of(1));
            data.put("TileY", LinShortTag.of((short) 2));
            data.put("TileZ", LinByteTag.of((byte) 1));
        } else {
            data.put("block_pos", LinIntArrayTag.of(new int[]{1, 2, 1}));
            data.put("Item", LinCompoundTag.of(Map.of("id", LinStringTag.of("minecraft:filled_map"))));
        }
        data.put("facing", LinShortTag.of((short) 4));
        data.put("ItemRotation", LinByteTag.of((byte) 1));
        var state = new BaseEntity(EntityTypes.ITEM_FRAME, LazyReference.computed(LinCompoundTag.of(data)));
        var source = input.createEntity(new Location(input, 1, 2, 1, 180, 0), state);
        var copy = new ExtentEntityCopy(Vector3.ZERO, output, Vector3.at(11, -7, 13), transform);
        if (copy.isRemoving() || !copy.apply(source) || input.getEntities().size() != 1) throw new AssertionError();
        var result = output.getEntities().getFirst();
        var p = result.getLocation();
        var fields = result.getState().getNbt().value();
        System.out.println("RF_RESULT anchor " + legacy + " " + p.getX() + " " + p.getY() + " " + p.getZ()
            + " " + p.getYaw() + " " + p.getPitch()
            + " " + Arrays.toString(((LinIntArrayTag) fields.get("block_pos")).value())
            + " " + ((LinNumberTag<?>) fields.get("facing")).value()
            + " " + ((LinNumberTag<?>) fields.get("ItemRotation")).value());
    }

    public static void main(String[] args) throws Exception {
        var turn = new AffineTransform().rotateY(-90);
        register();
        for (boolean legacy : new boolean[]{false, true}) {
            copy(legacy, turn);
            copy(legacy, new AffineTransform().rotateY(-37).rotateX(-12).rotateZ(-13));
            copy(legacy, new AffineTransform().scale(-1, 1, 1));
        }
        var input = clipboard();
        var output = clipboard();
        for (int i = 0; i < 3; i++) {
            input.createEntity(new Location(input, i, 0, 0), new BaseEntity(EntityTypes.ITEM_FRAME));
        }
        var copy = new ExtentEntityCopy(Vector3.ZERO, output, Vector3.ZERO, new AffineTransform());
        copy.setRemoving(true);
        var visit = new EntityVisitor(new ArrayList<>(input.getEntities()).iterator(),
            entity -> entity.getLocation().getX() != 1 && copy.apply(entity));
        visit.cancel();
        if (visit.resume(null) != null || visit.resume(null) != null) throw new AssertionError();
        System.out.println("RF_RESULT visit " + visit.getAffected() + " " + input.getEntities().size()
            + " " + output.getEntities().size() + " " + visit.getStatusMessages().iterator().hasNext());
    }
}
