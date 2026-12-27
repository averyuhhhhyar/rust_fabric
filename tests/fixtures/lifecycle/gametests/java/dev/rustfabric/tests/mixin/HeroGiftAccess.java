package dev.rustfabric.tests.mixin;

import java.util.Map;
import net.minecraft.resources.ResourceKey;
import net.minecraft.world.entity.ai.behavior.GiveGiftToHero;
import net.minecraft.world.entity.npc.villager.VillagerProfession;
import net.minecraft.world.level.storage.loot.LootTable;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/** Observe the profession mapping the vanilla behavior actually uses. */
@Mixin(GiveGiftToHero.class)
public interface HeroGiftAccess {
    @Accessor("GIFTS")
    static Map<ResourceKey<VillagerProfession>, ResourceKey<LootTable>> rustfabric$getGifts() {
        throw new AssertionError("Missing gift test accessor");
    }
}
