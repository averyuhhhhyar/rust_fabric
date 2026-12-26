package dev.rustfabric.samples;

// Selected benchmark builds use only the concrete methods in the fixture.
public final class Projected {
    public static class MinecraftBase {
        public net.minecraft.client.multiplayer.ClientPacketListener getConnection() {
            throw new AssertionError("unselected connection");
        }
    }
    public static class LocalPlayerBase {}
    public static class ClientLevelBase {}
}
