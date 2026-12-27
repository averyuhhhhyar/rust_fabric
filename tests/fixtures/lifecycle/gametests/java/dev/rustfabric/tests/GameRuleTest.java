package dev.rustfabric.tests;

import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.nbt.NbtOps;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.world.level.gamerules.GameRule;
import net.minecraft.world.level.gamerules.GameRuleCategory;
import net.minecraft.world.level.gamerules.GameRules;

public final class GameRuleTest {
    private static final String BUDGET = "rustfabric_lifecycle:spawn_budget";
    private static final String ENABLED = "rustfabric_lifecycle:enable_bonus";
    private static final String OBSERVED = "rustfabric_lifecycle:observed_budget";

    private static GameRule<?> key(String id) {
        return BuiltInRegistries.GAME_RULE.getOptional(Identifier.parse(id)).orElseThrow();
    }

    private static void expect(GameRules rules, String id, Object expected) {
        Object value = rules.get(key(id));
        if (!expected.equals(value)) throw new AssertionError(id + " expected " + expected + " got " + value);
    }

    private static void command(MinecraftServer server, String id, String value) {
        server.getCommands().performPrefixedCommand(server.createCommandSourceStack().withSuppressedOutput(),
            "gamerule " + id + " " + value);
    }

    private static void defaults(GameRules rules) {
        expect(rules, BUDGET, 3);
        expect(rules, ENABLED, false);
        expect(rules, OBSERVED, 0);
    }

    static void request(MinecraftServer server) {
        var rules = server.getGameRules();
        defaults(rules);
        if (key(BUDGET).category() != GameRuleCategory.SPAWNING) throw new AssertionError("Wrong rule category");
        command(server, BUDGET, "-5");
        command(server, BUDGET, "11");
        command(server, ENABLED, "1");
        defaults(rules);
        command(server, ENABLED, "true");
        command(server, BUDGET, "-4");
        expect(rules, ENABLED, true);
        expect(rules, BUDGET, -4);
        expect(rules, OBSERVED, 0);
    }

    private static void response(GameRules rules) {
        expect(rules, BUDGET, 10);
        expect(rules, ENABLED, false);
        expect(rules, OBSERVED, -4);
    }

    static void saved(MinecraftServer server) {
        var rules = server.getGameRules();
        response(rules);
        var features = server.overworld().enabledFeatures();
        var codec = GameRules.codec(features);
        var encoded = codec.encodeStart(NbtOps.INSTANCE, rules).getOrThrow();
        var restored = codec.parse(NbtOps.INSTANCE, encoded).getOrThrow();
        response(restored);
        defaults(new GameRules(features));
        response(rules);
    }

    @GameTest(maxTicks = 60)
    public void commandChanges(GameTestHelper test) {
        RegistrySyncChecks.verify();
        CreativeChecks.verify(test.getLevel());
        ContentRegistryChecks.verify(test);
        var server = test.getLevel().getServer();
        request(server);
        test.runAtTickTime(3, () -> {
            saved(server);
            test.succeed();
        });
    }
}
