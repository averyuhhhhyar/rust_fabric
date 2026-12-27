// SPDX-License-Identifier: GPL-3.0-or-later
import com.sk89q.worldedit.coremc.internal.CoreMcPropertyAdapter;
import com.sk89q.worldedit.coremc.internal.CoreMcTransmogrifier;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.registry.state.EnumProperty;
import com.sk89q.worldedit.world.block.BlockState;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;
import net.minecraft.world.level.block.state.properties.IntegerProperty;
import net.minecraft.world.level.block.state.properties.RailShape;

public final class RegistryChecks {
    private RegistryChecks() {}

    public static void main(String[] args) throws InterruptedException {
        if (!RegistryChecks.class.desiredAssertionStatus()) throw new AssertionError("Enable -ea");
        AtomicInteger calls = new AtomicInteger();
        var ids = new BlockStateIdAccess.Resolver() {
            @Override public int id(BlockState state) { throw new AssertionError(); }
            @Override public BlockState state(int id) { calls.incrementAndGet(); return null; }
        };
        BlockStateIdAccess.Resolver.bind(ids);
        try {
            BlockStateIdAccess.Resolver.bind(ids);
            throw new AssertionError("Rebound active IDs");
        } catch (IllegalStateException expected) {
            assert expected.getMessage().contains("already");
        }
        assert BlockStateIdAccess.getBlockStateById(-1) == null;
        var other = Thread.ofPlatform().start(() -> BlockStateIdAccess.getBlockStateById(0));
        other.join();
        assert calls.get() == 0;
        assert BlockStateIdAccess.getBlockStateById(0) == null;
        assert calls.get() == 1;
        BlockStateIdAccess.clear();
        assert BlockStateIdAccess.getBlockStateById(0) == null;
        assert calls.get() == 1;
        BlockStateIdAccess.Resolver.bind(ids);
        BlockStateIdAccess.clear();
        System.out.println("RF_STATE resolver confinement, rebind and clear OK");

        var nativeLevel = IntegerProperty.create("moisture", 0, 7);
        var property = new CoreMcPropertyAdapter<>(nativeLevel);
        assert property.name().equals("moisture");
        assert property.values().equals(List.of(0, 1, 2, 3, 4, 5, 6, 7));
        assert property.getValueFor("6") == 6;
        try {
            property.getValueFor("-1");
            throw new AssertionError("Invalid moisture accepted");
        } catch (IllegalArgumentException expected) {
            assert expected.getMessage().contains("moisture");
        }
        var rail = net.minecraft.world.level.block.state.properties.EnumProperty.create(
            "shape", RailShape.class, shape -> shape.ordinal() < 6);
        var converter = new CoreMcTransmogrifier(null);
        var shape = (EnumProperty) converter.transmogToWorldEditProperty(rail);
        assert shape == converter.transmogToWorldEditProperty(rail);
        assert shape.values().equals(rail.getPossibleValues().stream().map(RailShape::getSerializedName).toList());
        System.out.println("RF_STATE property domains, names, rejected values and cache OK");
    }
}
