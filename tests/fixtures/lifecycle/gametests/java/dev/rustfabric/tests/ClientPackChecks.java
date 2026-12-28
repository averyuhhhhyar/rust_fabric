package dev.rustfabric.tests;

import net.minecraft.client.Minecraft;
import net.minecraft.resources.Identifier;

/** Exercise resource packs without linking client classes from a common test. */
final class ClientPackChecks {
    private ClientPackChecks() {}

    static void verify(Minecraft client) {
        var repository = client.getResourcePackRepository();
        for (String name : new String[]{"visual_extra", "visual_starter", "required"}) {
            var key = "rustfabric_lifecycle:" + name;
            var pack = repository.getPack(key);
            if (pack == null || pack.isRequired() != name.equals("required")) {
                throw new AssertionError("Incorrect built-in resource pack " + key);
            }
            boolean enabled = !name.equals("visual_extra");
            var file = Identifier.parse("rustfabric_lifecycle:builtin_probe/" + name + ".txt");
            if (repository.getSelectedIds().contains(key) != enabled
                    || client.getResourceManager().getResource(file).isPresent() != enabled) {
                throw new AssertionError("Incorrect client resource activation for " + key);
            }
        }
        if (repository.getPack("rustfabric_lifecycle:optional") != null
                || repository.getPack("rustfabric_lifecycle:starter") != null) {
            throw new AssertionError("Server-only packs leaked into the resource-pack chooser");
        }
    }
}
