// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.command.tool.BlockTool;
import com.sk89q.worldedit.command.tool.DoubleActionBlockTool;
import com.sk89q.worldedit.command.tool.DoubleActionTraceTool;
import com.sk89q.worldedit.command.tool.InvalidToolBindException;
import com.sk89q.worldedit.command.tool.NavigationWand;
import com.sk89q.worldedit.command.tool.SelectionWand;
import com.sk89q.worldedit.command.tool.SinglePickaxe;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.platform.BlockInteractEvent;
import com.sk89q.worldedit.event.platform.ConfigurationLoadEvent;
import com.sk89q.worldedit.event.platform.Interaction;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.event.platform.SessionIdleEvent;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.internal.cui.CUIEvent;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.selector.RegionSelectorType;
import com.sk89q.worldedit.regions.selector.SphereRegionSelector;
import com.sk89q.worldedit.session.SessionKey;
import com.sk89q.worldedit.session.request.Request;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.eventbus.EventHandler;
import com.sk89q.worldedit.util.eventbus.Subscribe;
import com.sk89q.worldedit.util.io.ResourceLoader;
import com.sk89q.worldedit.world.NullWorld;
import com.sk89q.worldedit.world.World;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.UUID;

/** Run one stock-compiled caller on isolated release and candidate classpaths with assertions. */
public final class ToolChecks {
    private static final WorldEdit api = WorldEdit.getInstance();
    private static final World world = new NullWorld() {};
    private static final Location clicked = new Location(world, -1.5, 17, 32.8);
    private static final List<String> trace = new ArrayList<>();
    private static final LocalConfiguration config = new LocalConfiguration() {
        @Override public void load() {}
    };
    private static boolean persistent;
    private static final SessionKey key = new SessionKey() {
        public UUID getUniqueId() { return new UUID(23, 45); }
        public String getName() { return "session"; }
        public boolean isPersistent() { return persistent; }
        public boolean isActive() { return true; }
    };
    private static ItemType held;

    private ToolChecks() {}

    @SuppressWarnings("deprecation")
    private static void negotiation(Player player) {
        var session = new LocalSession();
        for (int i = 0; i < 6; i++) {
            session.handleCUIInitializationMessage("p", List.of("1"), player);
            session.handleCUIInitializationMessage("v", List.of(), player);
        }
        session.handleCUIInitializationMessage("v", List.of("1", "2"), player);
        session.handleCUIInitializationMessage("v", List.of("bad"), player);
        session.handleCUIInitializationMessage("v", List.of("2147483648"), player);
        session.handleCUIInitializationMessage("V|+１２||", player);
        assert session.hasCUISupport() && session.getCUIVersion() == 12;
        assert trace.equals(List.of("s:cuboid")) : trace;
        session.handleCUIInitializationMessage("v", List.of("1"), player);
        session.handleCUIInitializationMessage("p", List.of(), player);
        assert session.getCUIVersion() == 12;
        assert trace.equals(List.of("s:cuboid", "s:cuboid", "s:cuboid")) : trace;
        trace.clear();

        session.onIdle();
        for (int i = 0; i < 4; i++) session.handleCUIInitializationMessage("v|2|3", player);
        session.handleCUIInitializationMessage("v|3", player);
        assert !session.hasCUISupport() && session.getCUIVersion() == -1 && trace.isEmpty();
        session.onIdle();
        session.handleCUIInitializationMessage("v", List.of("0"), player);
        assert session.hasCUISupport() && session.getCUIVersion() == 0;
        assert trace.equals(List.of("s:cuboid")) : trace;
        trace.clear();

        session.onIdle();
        try {
            session.handleCUIInitializationMessage("v|-1", player);
            throw new AssertionError("Expected a negative version error");
        } catch (IllegalArgumentException expected) {
            // The public setter order is observable, independently of wire validation.
            assert session.hasCUISupport() && session.getCUIVersion() == -1 && trace.isEmpty();
        }
    }

    private static void idle(Player base, LocalSession session) {
        session.setLastScript("kept.js");
        session.setUseServerCUI(true);
        session.compareAndResetDirty();
        session.setCUISupport(true);
        session.setCUIVersion(7);
        var idle = new SessionIdleEvent(key);
        assert idle.getKey() == key;
        api.getEventBus().post(idle);
        assert !session.hasCUISupport() && session.getCUIVersion() == -1;
        assert session.shouldUseServerCUI() && "kept.js".equals(session.getLastScript()) && !session.isDirty();
        session.setCUISupport(true);
        session.setCUIVersion(9);
        api.getEventBus().post(idle);
        assert session.getCUIVersion() == 9;
        System.out.println("RF_RESULT repeated-idle " + session.getCUIVersion() + " " + session.getLastScript());
        assert api.getSessionManager().getIfPresent(base) == session;
        api.getEventBus().post(idle);
        assert !session.hasCUISupport() && session.getCUIVersion() == -1;
        System.out.println("RF_RESULT active-idle " + session.getCUIVersion() + " " + session.shouldUseServerCUI());
    }

    private static void restore(Player base) throws Exception {
        Path home = Files.createTempDirectory("session-profile-");
        Path directory = Files.createDirectory(home.resolve("sessions"));
        Path file = directory.resolve(key.getUniqueId() + ".json");
        var manager = api.getSessionManager();
        manager.remove(base);
        try {
            Files.writeString(file, """
                {"defaultSelector":"SPHERE","lastScript":"stored.js","useServerCUI":true,
                "wandItem":"test:wand","wandItemDefault":false}
                """);
            persistent = true;
            api.getEventBus().post(new ConfigurationLoadEvent(new LocalConfiguration() {
                @Override public void load() {}
                @Override public Path getWorkingDirectoryPath() { return home; }
            }));
            var session = manager.get(base);
            assert session.getDefaultRegionSelector() == RegionSelectorType.SPHERE;
            assert session.getRegionSelector(world) instanceof SphereRegionSelector;
            assert "stored.js".equals(session.getLastScript()) && session.shouldUseServerCUI();
            assert "test:wand".equals(session.getWandItem()) && !session.isDirty();
            System.out.println("RF_RESULT restored " + session.getDefaultRegionSelector() + " "
                + session.getLastScript() + " " + session.getWandItem());
        } finally {
            manager.remove(base);
            persistent = false;
            Files.deleteIfExists(file);
            Files.delete(directory);
            Files.deleteIfExists(home.resolve("schematics"));
            Files.delete(home);
        }
    }

    private static ItemType item(String id) {
        var result = new ItemType(id);
        ItemType.REGISTRY.register(id, result);
        return result;
    }

    private static Player player() {
        return (Player) Proxy.newProxyInstance(Player.class.getClassLoader(), new Class<?>[]{Player.class},
            (self, method, args) -> switch (method.getName()) {
                case "getSessionKey" -> key;
                case "getUniqueId" -> key.getUniqueId();
                case "getName" -> key.getName();
                case "getWorld" -> world;
                case "getItemInHand" -> {
                    assert args[0] == HandSide.MAIN_HAND;
                    yield new BaseItemStack(held);
                }
                case "print" -> { trace.add("print"); yield null; }
                case "dispatchCUIEvent" -> {
                    CUIEvent message = (CUIEvent) args[0];
                    trace.add(message.getTypeId() + ":" + String.join("|", message.getParameters()));
                    yield null;
                }
                case "hasPermission" -> true;
                default -> throw new AssertionError(method);
            });
    }

    private static class Both implements DoubleActionBlockTool, DoubleActionTraceTool {
        private final String label;
        boolean permitted = true;
        boolean consume = true;
        boolean nested;
        Request captured;

        Both(String label) { this.label = label; }

        @Override public boolean canUse(Actor actor) {
            trace.add(label + ".check");
            return permitted;
        }

        private boolean route(Player player, LocalSession session, String action) {
            var request = Request.request();
            assert request.isValid() && request.getWorld() == world && request.getSession() == session;
            assert api.getSessionManager().get(player) == session;
            trace.add(label + "." + action);
            if (nested) {
                nested = false;
                assert api.handleArmSwing(player);
                assert Request.request() == request && request != captured && !captured.isValid();
            }
            captured = request;
            return consume;
        }

        @Override public boolean actPrimary(Platform server, LocalConfiguration cfg, Player player,
                LocalSession session, Location point, Direction face) {
            assert point == clicked && cfg == config && BlockTool.requireWorld(point) == world;
            return route(player, session, "use-" + face);
        }
        @Override public boolean actSecondary(Platform server, LocalConfiguration cfg, Player player,
                LocalSession session, Location point, Direction face) {
            return route(player, session, "hit-" + face);
        }
        @Override public boolean actPrimary(Platform server, LocalConfiguration cfg, Player player, LocalSession session) {
            return route(player, session, "item");
        }
        @Override public boolean actSecondary(Platform server, LocalConfiguration cfg, Player player, LocalSession session) {
            return route(player, session, "swing");
        }
    }

    public static final class Listener {
        @Subscribe(priority = EventHandler.Priority.LATE)
        public void block(BlockInteractEvent event) {
            trace.add(event.getType() + ":" + event.isCancelled());
        }
    }

    private static void record(String label) {
        System.out.println("RF_RESULT " + label + " " + trace);
        trace.clear();
    }

    @SuppressWarnings("deprecation")
    private static void inputs(Player player, LocalSession session) throws Exception {
        held = item("test:wand");
        var both = new Both("tool");
        session.setTool(held, both);
        both.nested = true;
        assert api.handleBlockRightClick(player, clicked, Direction.UP);
        assert !both.captured.isValid();
        assert api.handleBlockLeftClick(player, clicked, Direction.NORTH);
        assert api.handleRightClick(player);
        both.permitted = false;
        assert !api.handleBlockLeftClick(player, clicked);
        both.permitted = true;
        both.consume = false;
        assert !api.handleArmSwing(player);
        var cancelled = new BlockInteractEvent(player, clicked, Direction.EAST, Interaction.OPEN);
        cancelled.setCancelled(true);
        api.getPlatformManager().handleBlockInteract(cancelled);
        assert cancelled.isCancelled();
        record("input");

        var legacy = new BlockTool() {
            @Override public boolean canUse(Actor actor) { return true; }
            @Override public boolean actPrimary(Platform server, LocalConfiguration cfg, Player actor,
                    LocalSession current, Location point) {
                trace.add("old");
                return point == clicked;
            }
        };
        session.setTool(held, legacy);
        assert api.handleBlockRightClick(player, clicked, Direction.SOUTH);
        assert !api.handleBlockLeftClick(player, clicked, Direction.DOWN);
        session.setTool(held, null);
        assert !api.handleRightClick(player);
        var invalid = new ItemType("test:solid") {
            @Override public boolean hasBlockType() { return true; }
        };
        try {
            session.setTool(invalid, both);
            throw new AssertionError("bound a block");
        } catch (InvalidToolBindException expected) {
            assert expected.getItemType() == invalid;
            trace.add("block");
        }
        record("compatibility");
    }

    private static void tools(Player player, LocalSession session, ItemType pick) throws Exception {
        held = pick;
        var both = new Both("ordinary");
        var superTool = new Both("super");
        assert session.getSuperPickaxe() instanceof SinglePickaxe;
        session.setSuperPickaxe(superTool);
        session.setTool(held, both);
        session.enableSuperPickAxe();
        superTool.consume = false;
        assert !api.handleBlockLeftClick(player, clicked, Direction.NORTH);
        superTool.permitted = false;
        assert api.handleBlockLeftClick(player, clicked, Direction.WEST);
        assert api.handleBlockRightClick(player, clicked, Direction.SOUTH);
        assert !session.toggleSuperPickAxe();
        record("pickaxe");

        var fault = new IllegalStateException("tool");
        var owner = new LocalSession(config) {
            @Override public EditSession createEditSession(Actor actor) {
                assert getWorldOverride() == world;
                throw fault;
            }
        };
        var original = new NullWorld() {};
        owner.setWorldOverride(original);
        try {
            BlockTool.createEditSession(player, owner, clicked);
            throw new AssertionError("lost failure");
        } catch (IllegalStateException expected) {
            assert expected == fault && owner.getWorldOverride() == original;
            trace.add("restored");
        }
        session.setTool(held, new Both("failure") {
            @Override public boolean canUse(Actor actor) {
                captured = Request.request();
                throw fault;
            }
        });
        var outer = new BlockInteractEvent(player, clicked, Direction.SOUTH, Interaction.OPEN);
        try {
            api.getPlatformManager().handleBlockInteract(outer);
            throw new AssertionError("lost callback failure");
        } catch (IllegalStateException expected) {
            assert expected == fault && !((Both) session.getTool(pick)).captured.isValid();
            trace.add("closed");
        }
        record("fault");
    }

    private static void selection(Player player, LocalSession session, ItemType wand, ItemType nav) throws Exception {
        assert session.getTool(wand) instanceof SelectionWand;
        assert session.getTool(nav) instanceof NavigationWand;
        assert session.isWandItemDefault() && session.isNavWandItemDefault() && !session.isDirty();
        held = item("test:axe");
        session.setTool(held, new SelectionWand());
        assert session.getTool(wand) == null && !session.isWandItemDefault() && session.compareAndResetDirty();
        session.setCUISupport(true);
        session.setCUIVersion(3);
        assert api.handleBlockLeftClick(player, clicked, Direction.NORTH);
        assert api.handleBlockLeftClick(player, clicked, Direction.NORTH);
        assert api.handleBlockRightClick(player, new Location(world, 2, 18, 30), Direction.EAST);
        assert session.getSelection(world).getVolume() == 30;
        assert session.getRegionSelector(world).getSelectionInfoLines().size() == 2;
        assert session.getRegionSelector(world).getPrimaryPosition().equals(BlockVector3.at(-2, 17, 32));
        session.dispatchCUISelection(player);
        session.setTool(held, null);
        assert session.getWandItem() == null && session.getTool(held) == null;
        record("selection");
    }

    // A platform that asks for the translation service needs its own bundled
    // strings. Resolve the optional constructor only on that classpath.
    private static Object translations(Class<?> type) throws Exception {
        Path root = Files.createTempDirectory("tool-lang-");
        Class<?> archives = Class.forName("com.sk89q.worldedit.util.io.file.ArchiveUnpacker");
        Object unpacker = archives.getConstructor(Path.class).newInstance(root);
        ResourceLoader loader = root::resolve;
        return type.getConstructor(archives, ResourceLoader.class).newInstance(unpacker, loader);
    }

    public static void main(String[] args) throws Exception {
        var provider = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:tool";
                case "getConfiguration" -> config;
                case "getTranslationManager" -> translations(method.getReturnType());
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.GAME_HOOKS, Preference.NORMAL, Capability.WORLDEDIT_CUI, Preference.NORMAL,
                    Capability.PERMISSIONS, Preference.NORMAL, Capability.WORLD_EDITING, Preference.NORMAL);
                case "getRegistries" -> BundledRegistries.getInstance();
                case "matchPlayer", "matchWorld" -> params[0];
                case "setGameHooksEnabled" -> null;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        var listener = new Listener();
        api.getPlatformManager().register(provider);
        api.getEventBus().register(listener);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            var pick = item("minecraft:iron_pickaxe");
            var wand = item(config.wandItem);
            var nav = item(config.navigationWand);
            var base = player();
            var session = api.getSessionManager().get(base);
            negotiation(base);
            inputs(base, session);
            tools(base, session, pick);
            selection(base, session, wand, nav);
            idle(base, session);
            restore(base);
        } finally {
            api.getEventBus().unregister(listener);
            api.getPlatformManager().unregister(provider);
        }
    }
}
