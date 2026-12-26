package dev.rustfabric.samples;

// JNI resolves every projected member on first use of a full-API root.
// Inherit unavailable members solely for that lookup. Calling even one of
// them instead of a fixture method must fail the test immediately.
public final class Projected {
    public static class MinecraftBase {
        public net.minecraft.client.gui.Gui gui;
        public int getFps() { throw new AssertionError("getFps"); }
        public long getFrameTimeNs() { throw new AssertionError("getFrameTimeNs"); }
        public net.minecraft.client.multiplayer.ClientPacketListener getConnection() { throw new AssertionError("getConnection"); }
        public boolean hasSingleplayerServer() { throw new AssertionError("hasSingleplayerServer"); }
        public net.minecraft.client.server.IntegratedServer getSingleplayerServer() { throw new AssertionError("getSingleplayerServer"); }
        public boolean isPaused() { throw new AssertionError("isPaused"); }
    }

    public static class LocalPlayerBase {
        public boolean isUsingItem() { throw new AssertionError("isUsingItem"); }
        public boolean isCrouching() { throw new AssertionError("isCrouching"); }
        public int experienceLevel;
        public int totalExperience;
        public float experienceProgress;
        public int getScore() { throw new AssertionError("getScore"); }
        public net.minecraft.world.food.FoodData getFoodData() { throw new AssertionError("getFoodData"); }
        public net.minecraft.network.chat.Component getName() { throw new AssertionError("getName"); }
        public boolean isSpectator() { throw new AssertionError("isSpectator"); }
        public float getAbsorptionAmount() { throw new AssertionError("getAbsorptionAmount"); }
        public float getAttackStrengthScale(float value0) { throw new AssertionError("getAttackStrengthScale"); }
        public void setHealth(float value0) { throw new AssertionError("setHealth"); }
        public boolean isDeadOrDying() { throw new AssertionError("isDeadOrDying"); }
        public boolean isAlive() { throw new AssertionError("isAlive"); }
        public int getArmorValue() { throw new AssertionError("getArmorValue"); }
        public float getMaxHealth() { throw new AssertionError("getMaxHealth"); }
        public net.minecraft.world.item.ItemStack getMainHandItem() { throw new AssertionError("getMainHandItem"); }
        public net.minecraft.world.item.ItemStack getOffhandItem() { throw new AssertionError("getOffhandItem"); }
        public net.minecraft.world.item.ItemStack getItemInHand(net.minecraft.world.InteractionHand value0) { throw new AssertionError("getItemInHand"); }
        public net.minecraft.world.item.ItemStack getItemBySlot(net.minecraft.world.entity.EquipmentSlot value0) { throw new AssertionError("getItemBySlot"); }
        public net.minecraft.world.item.ItemStack getUseItem() { throw new AssertionError("getUseItem"); }
        public boolean isSleeping() { throw new AssertionError("isSleeping"); }
        public boolean isInWater() { throw new AssertionError("isInWater"); }
        public float getXRot(float value0) { throw new AssertionError("getXRot"); }
        public float getYRot(float value0) { throw new AssertionError("getYRot"); }
        public boolean isOnFire() { throw new AssertionError("isOnFire"); }
        public boolean isPassenger() { throw new AssertionError("isPassenger"); }
        public boolean isVehicle() { throw new AssertionError("isVehicle"); }
        public boolean isInvisible() { throw new AssertionError("isInvisible"); }
        public int getMaxAirSupply() { throw new AssertionError("getMaxAirSupply"); }
        public int getAirSupply() { throw new AssertionError("getAirSupply"); }
        public net.minecraft.network.chat.Component getCustomName() { throw new AssertionError("getCustomName"); }
        public boolean hasCustomName() { throw new AssertionError("hasCustomName"); }
        public float getEyeHeight(net.minecraft.world.entity.Pose value0) { throw new AssertionError("getEyeHeight"); }
        public float getEyeHeight() { throw new AssertionError("getEyeHeight"); }
        public net.minecraft.world.entity.Entity getVehicle() { throw new AssertionError("getVehicle"); }
        public float getBbWidth() { throw new AssertionError("getBbWidth"); }
        public float getBbHeight() { throw new AssertionError("getBbHeight"); }
        public net.minecraft.core.BlockPos blockPosition() { throw new AssertionError("blockPosition"); }
        public int getBlockX() { throw new AssertionError("getBlockX"); }
        public double getX() { throw new AssertionError("getX"); }
        public double getX(double value0) { throw new AssertionError("getX"); }
        public int getBlockY() { throw new AssertionError("getBlockY"); }
        public double getY() { throw new AssertionError("getY"); }
        public double getY(double value0) { throw new AssertionError("getY"); }
        public int getBlockZ() { throw new AssertionError("getBlockZ"); }
        public double getZ() { throw new AssertionError("getZ"); }
        public double getZ(double value0) { throw new AssertionError("getZ"); }
        public float getYRot() { throw new AssertionError("getYRot"); }
        public float getXRot() { throw new AssertionError("getXRot"); }
        public boolean isRemoved() { throw new AssertionError("isRemoved"); }
    }

    public static class ClientLevelBase {
        public int getEntityCount() { throw new AssertionError("getEntityCount"); }
        public net.minecraft.client.multiplayer.ClientLevel.ClientLevelData getLevelData() { throw new AssertionError("getLevelData"); }
        public int getServerSimulationDistance() { throw new AssertionError("getServerSimulationDistance"); }
        public int getSeaLevel() { throw new AssertionError("getSeaLevel"); }
        public boolean isClientSide() { throw new AssertionError("isClientSide"); }
        public net.minecraft.world.level.block.state.BlockState getBlockState(net.minecraft.core.BlockPos value0) { throw new AssertionError("getBlockState"); }
        public boolean isBrightOutside() { throw new AssertionError("isBrightOutside"); }
        public boolean isDarkOutside() { throw new AssertionError("isDarkOutside"); }
        public net.minecraft.world.level.block.entity.BlockEntity getBlockEntity(net.minecraft.core.BlockPos value0) { throw new AssertionError("getBlockEntity"); }
        public boolean isThundering() { throw new AssertionError("isThundering"); }
        public boolean isRaining() { throw new AssertionError("isRaining"); }
        public int getSkyDarken() { throw new AssertionError("getSkyDarken"); }
        public boolean isEmptyBlock(net.minecraft.core.BlockPos value0) { throw new AssertionError("isEmptyBlock"); }
    }
}
