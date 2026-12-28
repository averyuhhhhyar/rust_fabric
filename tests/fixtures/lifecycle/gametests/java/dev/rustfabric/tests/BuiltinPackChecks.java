package dev.rustfabric.tests;

import java.util.List;
import net.minecraft.gametest.framework.GameTestServer;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;

final class BuiltinPackChecks {
    private BuiltinPackChecks() {}

    static void verify(MinecraftServer server) {
        var repository = server.getPackRepository();
        var selected = repository.getSelectedIds();
        if (repository.getPack("rustfabric_lifecycle:visual_extra") != null
                || repository.getPack("rustfabric_lifecycle:visual_starter") != null) {
            throw new AssertionError("Client-only packs leaked into the server repository");
        }
        // GameTestServer.create explicitly enables every available pack.
        // Normal worlds exercise the defaults, including after reconnect.
        boolean all = server instanceof GameTestServer;
        for (String name : List.of("optional", "starter", "required")) {
            String key = "rustfabric_lifecycle:" + name;
            var pack = repository.getPack(key);
            if (pack == null || pack.isRequired() != name.equals("required")) {
                throw new AssertionError("Missing or incorrectly required built-in pack " + key);
            }
            boolean enabled = all || !name.equals("optional");
            var file = Identifier.parse("rustfabric_lifecycle:builtin_probe/" + name + ".txt");
            if (selected.contains(key) != enabled
                    || server.getResourceManager().getResource(file).isPresent() != enabled) {
                throw new AssertionError("Expected " + key + " enabled=" + enabled + ", selected=" + selected);
            }
        }
    }
}
