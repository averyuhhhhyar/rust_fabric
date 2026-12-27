package dev.rustfabric.ticks;

import java.util.function.Predicate;
import net.minecraft.server.MinecraftServer;

/** The same packaged class is called by the checked and ordinary adapters. */
public final class ServerGuard {
    static int calls;
    static Predicate<MinecraftServer> check;

    private ServerGuard() {}

    public static boolean due(MinecraftServer server) {
        ++calls;
        return check.test(server);
    }
}
