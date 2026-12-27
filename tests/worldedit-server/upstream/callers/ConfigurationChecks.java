// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.coremc.internal.CoreMcConfiguration;
import com.sk89q.worldedit.util.PropertiesConfiguration;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.Properties;
import java.util.TreeMap;
import java.util.TreeSet;

/** Use only explicit files under this caller's isolated working directory. */
public final class ConfigurationChecks {
    private static void record(String key, Object value) {
        System.out.println("RF_RESULT " + key + " " + value);
    }

    private static final class Options extends PropertiesConfiguration {
        int loads;

        Options(Path source) { super(source); }
        @Override protected String[] getDefaultDisallowedBlocks() {
            return new String[]{"minecraft:dirt", "minecraft:stone"};
        }
        @Override protected void loadExtra() {
            loads++;
            properties.setProperty("custom", "loaded");
        }
        void getters() {
            properties.setProperty("enabled", "TrUe");
            properties.setProperty("integer", "2147483648");
            properties.setProperty("decimal", "2.75");
            properties.setProperty("numbers", "1, +2,2,x, 4,0,2147483648,");
            properties.setProperty("words", "one, two,one, ,three,");
            record("getters", List.of(getBool("enabled", false), getBool("absent", true),
                getInt("integer", 37), getDouble("decimal", 1), getString("empty", null)));
            record("sets", List.of(new TreeSet<>(getIntSet("numbers", new int[]{})),
                new TreeSet<>(getStringSet("words", new String[]{}))));
            assert getIntSet("default-ints", new int[]{7, -1, 7}).size() == 2;
            assert getStringSet("default-text", new String[]{"t", "t", "v"}).size() == 2;
            record("defaults", List.of(properties.getProperty("integer"), properties.getProperty("default-ints"),
                properties.getProperty("default-text"), getDouble("ratio", -0.5), properties.getProperty("ratio")));
        }
    }

    private static Properties persisted(Path file) throws IOException {
        var data = new Properties();
        try (var input = Files.newInputStream(file)) {
            data.load(input);
        }
        return data;
    }

    public static void main(String[] args) throws Exception {
        Path home = Files.createDirectory(Path.of("local configuration")).toAbsolutePath();
        Path file = home.resolve("nested/values.properties");
        var config = new Options(file);
        record("initial", List.of(config.profile, config.traceUnflushedSessions, config.showHelpInfo,
            config.registerHelp, config.allowedDataCycleBlocks.size(), config.maxSuperPickaxeSize));
        config.getters();
        config.load();
        record("fresh", new TreeMap<>(persisted(file)));
        record("overrides", List.of(config.loads, new TreeSet<>(config.disallowedBlocks),
            config.defaultLocaleName, LocalSession.MAX_HISTORY_SIZE));
        Files.writeString(file, """
            profile=1
            trace-unflushed-sessions=no
            use-inventory=on
            use-inventory-override=true
            use-inventory-creative-override=1
            history-size=4
            max-changed-blocks=10
            max-changed-blocks=not-an-integer
            butcher-default-radius=-7
            butcher-max-radius=2147483647
            default-max-changed-blocks=-2147483648
            log-commands=TRUE
            log-format=\\\\%test
            log-file=server\\u0020events
            schematic-save-dir=maps\\
                /rooms
            command-block-support=true
            extended-y-limit=TRUE
            scripting-timeout=500
            allow-symbolic-links=1
            nav-use-glass=0
            super-pickaxe-many-drop-items=FALSE
            wand-item=MOD:WAND
            nav-wand-item=MINECRAFT:Compass
            disallowed-blocks=a, b,a, ,d
            default-locale=fr_ca
            """, StandardCharsets.ISO_8859_1);
        config.load();
        record("flags", List.of(config.profile, config.traceUnflushedSessions, config.useInventory,
            config.useInventoryOverride, config.useInventoryCreativeOverride, config.allowSymlinks));
        record("limits", List.of(LocalSession.MAX_HISTORY_SIZE, config.defaultChangeLimit, config.maxChangeLimit,
            config.butcherDefaultRadius, config.butcherMaxRadius, config.scriptTimeout));
        record("logging", List.of(config.logFile, config.logFormat, config.logCommands, config.saveDir));
        record("platform", List.of(config.commandBlockSupport, config.extendedYLimit,
            config.navigationUseGlass, config.superPickaxeManyDrop));
        record("items", List.of(config.wandItem, config.navigationWand, new TreeSet<>(config.disallowedBlocks)));
        record("legacy", List.of(config.convertLegacyItem("minecraft:apple"),
            config.convertLegacyItem("1:300"), config.convertLegacyItem("unknown")));
        record("locale", List.of(config.defaultLocaleName, config.defaultLocale.toLanguageTag()));
        var stored = persisted(file);
        record("repaired", List.of(stored.getProperty("max-changed-blocks"), stored.getProperty("custom")));
        Files.writeString(file, "history-size=55\nmax-changed-blocks=12\n");
        config.load();
        record("reload", List.of(config.loads, config.maxChangeLimit, LocalSession.MAX_HISTORY_SIZE,
                config.logFile, config.defaultLocale.toLanguageTag()));
        var core = new CoreMcConfiguration(home);
        record("core", List.of(core.getWorkingDirectoryPath().equals(home), core.creativeEnable,
            core.cheatMode, core.maxSuperPickaxeSize));
        Files.writeString(file, "profile=false\nbad=\\uQQQQ\n");
        try {
            config.load();
            throw new AssertionError("Malformed escape accepted");
        } catch (IllegalArgumentException expected) {
            record("failure", List.of(config.loads, config.profile, config.maxChangeLimit));
        }
        record("paths", List.of(Files.exists(file), config.getWorkingDirectoryPath().toString()));
    }
}
