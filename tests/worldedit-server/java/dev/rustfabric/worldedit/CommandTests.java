package dev.rustfabric.worldedit;

import net.fabricmc.api.ModInitializer;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.server.dedicated.DedicatedServer;

public final class CommandTests implements ModInitializer {
    private static final String HOST = System.getProperty("rustfabric.tests.host", "");
    private Transcript tests;
    private boolean stopped;

    @Override
    public void onInitialize() {
        if (!HOST.equals("dedicated")) return;
        ServerTickEvents.END_SERVER_TICK.register(server -> {
            if (stopped || server.getTickCount() < 5) return;
            if (!(server instanceof DedicatedServer dedicated)
                || !"127.0.0.1".equals(dedicated.getServerIp())) {
                throw new IllegalStateException("Expected an isolated loopback dedicated server");
            }
            if (tests == null) tests = new Transcript(server.overworld(), HOST);
            if (tests.tick()) {
                stopped = true;
                tests.close();
                System.out.println("RUST_FABRIC_WORLDEDIT_DONE");
                server.halt(false);
            }
        });
    }

    @GameTest(maxTicks = 1200)
    public void commands(GameTestHelper context) {
        if (!HOST.equals("gametest")) throw new IllegalStateException("No GameTest plan");
        if (Boolean.getBoolean("rustfabric.tests.catalog")) {
            try {
                Class.forName("dev.rustfabric.worldedit.StockCatalog").getMethod("write").invoke(null);
            } catch (ReflectiveOperationException failure) {
                throw new IllegalStateException("Reading WorldEdit's command catalog", failure);
            }
        }
        Transcript suite = new Transcript(context.getLevel(), HOST);
        context.onEachTick(() -> {
            if (suite.tick()) {
                suite.close();
                System.out.println("RUST_FABRIC_WORLDEDIT_DONE");
                context.succeed();
            }
        });
    }
}
