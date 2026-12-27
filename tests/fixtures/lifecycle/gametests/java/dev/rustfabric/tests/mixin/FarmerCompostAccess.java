package dev.rustfabric.tests.mixin;

import java.util.List;
import net.minecraft.world.entity.ai.behavior.WorkAtComposter;
import net.minecraft.world.item.Item;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/** Observe the actual vanilla farmer table, never a copy maintained by the test. */
@Mixin(WorkAtComposter.class)
public interface FarmerCompostAccess {
    @Accessor("COMPOSTABLE_ITEMS")
    static List<Item> rustfabric$getCompostables() {
        throw new AssertionError("Missing farmer test accessor");
    }
}
