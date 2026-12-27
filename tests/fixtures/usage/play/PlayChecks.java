package dev.rustfabric.usage;

import java.util.ArrayList;
import java.util.List;
import net.fabricmc.loader.api.FabricLoader;

/** Keep the packaged NativeBridge and Rust library, replacing the game-facing endpoint only. */
public final class PlayChecks {
    public static void main(String[] args) {
        NativeBridge.initialize(1);
        NativeBridge.initialize(1);
        assert ServerCommands.routes.equals(List.of("usage:echo", "usage:last"));
        var source = new ServerCommands();
        for (int i = 0; i < 10; i++) {
            NativeBridge.playDispatch(source, 0, 7, new byte[] {0});
            NativeBridge.playDispatch(source, 1, 7, new byte[] {1});
        }
        assert FabricLoader.lookups.equals(List.of("fabricloader", "absent_owner"));
        assert source.connections == 10 && source.sends == 20;
    }
}

final class ServerCommands {
    static final List<String> routes = new ArrayList<>();
    int connections;
    int sends;

    static void registerPlay(int slot, String name, int incoming, int outgoing) {
        assert slot == routes.size() && incoming == 256 && outgoing == 256;
        routes.add(name);
    }

    private long playConnection() {
        connections++;
        return 7;
    }

    private boolean sendPlay(int slot, long token, byte[] bytes, boolean unannounced) {
        assert bytes.length == 1 && bytes[0] == slot && token == 7 && !unannounced;
        sends++;
        return true;
    }
}
