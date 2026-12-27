// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
import com.sk89q.worldedit.regions.selector.RegionSelectorType;
import com.sk89q.worldedit.regions.selector.SphereRegionSelector;
import com.sk89q.worldedit.session.storage.JsonFileSessionStore;
import com.sk89q.worldedit.session.storage.SessionStore;
import com.sk89q.worldedit.session.storage.VoidStore;
import com.sk89q.worldedit.world.NullWorld;
import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.UUID;

public final class SessionStoreChecks {
    private SessionStoreChecks() {}

    @SuppressWarnings("deprecation")
    public static void main(String[] args) throws IOException {
        var home = Files.createTempDirectory(Path.of("."), "session-check-");
        var root = home.resolve("nested").resolve("sessions");
        var id = new UUID(1, 2);
        var other = new UUID(3, 4);
        var file = root.resolve(id + ".json");
        SessionStore discard = new VoidStore();
        var transientSession = discard.load(id);
        transientSession.setLastScript("temporary.js");
        discard.save(id, transientSession);
        var fresh = discard.load(id);
        assert fresh != transientSession && fresh.getLastScript() == null && !fresh.isDirty();
        System.out.println("RF_RESULT void " + fresh.getDefaultRegionSelector());

        SessionStore store = new JsonFileSessionStore(root);
        assert Files.isDirectory(root);
        var session = store.load(id);
        assert !Files.exists(file) && session != store.load(id);
        assert !session.shouldUseServerCUI() && !session.isDirty();
        store.save(id, session);
        System.out.println("RF_RESULT initial " + file.getFileName() + " " + Files.readString(file));

        String script = "../example/\u2603 <tools>&.js";
        session.setLastScript(script);
        assert session.compareAndResetDirty();
        session.setUseServerCUI(true);
        assert session.compareAndResetDirty();
        session.setDefaultRegionSelector(RegionSelectorType.SPHERE);
        session.setCUISupport(true);
        session.setTimeout(42);
        session.setBlockChangeLimit(1234);
        store.save(id, session);
        assert session.isDirty();
        System.out.println("RF_RESULT saved " + Files.readString(file));
        SessionStore reopened = new JsonFileSessionStore(root.toFile());
        var loaded = reopened.load(id);
        assert loaded.getDefaultRegionSelector() == RegionSelectorType.SPHERE;
        assert script.equals(loaded.getLastScript()) && loaded.shouldUseServerCUI();
        assert !loaded.hasCUISupport() && loaded.getTimeout() != 42 && loaded.getBlockChangeLimit() != 1234;
        assert !loaded.isDirty() && !Files.exists(home.resolve("example"));
        var world = NullWorld.getInstance();
        assert loaded.getRegionSelector(world).getClass() == CuboidRegionSelector.class;
        loaded.postLoad();
        assert loaded.getRegionSelector(world) instanceof SphereRegionSelector;
        loaded.setLastScript(null);
        reopened.save(other, loaded);
        assert store.load(other).getLastScript() == null && script.equals(store.load(id).getLastScript());
        System.out.println("RF_RESULT reloaded " + Files.readString(root.resolve(other + ".json")));

        Files.writeString(file, """
            {"wandItem":"minecraft:stick","wandItemDefault":false,"navWandItem":"minecraft:compass",
             "navWandItemDefault":true,"unknown":"ignored","defaultSelector":"FUTURE_MODE"}
            """);
        var legacy = store.load(id);
        assert !legacy.isWandItemDefault() && legacy.isNavWandItemDefault();
        assert legacy.getDefaultRegionSelector() == null && !legacy.isDirty();
        assert "minecraft:stick".equals(legacy.getWandItem()) && "minecraft:compass".equals(legacy.getNavWandItem());
        store.save(id, legacy);
        System.out.println("RF_RESULT legacy " + Files.readString(file));

        Files.writeString(file, "{");
        try {
            reopened.load(id);
            throw new AssertionError("Accepted malformed JSON");
        } catch (IOException expected) {
            assert Files.readString(file).equals("{");
        }
        Files.writeString(file, "null");
        var empty = store.load(id);
        assert !Files.exists(file) && empty.getLastScript() == null && !empty.shouldUseServerCUI();
        Files.delete(root.resolve(other + ".json"));
        Files.delete(root);
        Files.delete(home.resolve("nested"));
        Files.delete(home);
        System.out.println("RF_RESULT malformed rejected and null cleared");
    }
}
