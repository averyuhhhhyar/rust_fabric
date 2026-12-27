// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.EditSession;
import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.command.tool.BlockReplacer;
import com.sk89q.worldedit.command.tool.AreaPickaxe;
import com.sk89q.worldedit.command.tool.BlockTool;
import com.sk89q.worldedit.command.tool.BlockDataCyler;
import com.sk89q.worldedit.command.tool.QueryTool;
import com.sk89q.worldedit.registry.state.BooleanProperty;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.command.tool.FloodFillTool;
import com.sk89q.worldedit.command.tool.FloatingTreeRemover;
import com.sk89q.worldedit.command.tool.RecursivePickaxe;
import com.sk89q.worldedit.command.tool.StackTool;
import com.sk89q.worldedit.command.tool.DistanceWand;
import com.sk89q.worldedit.command.tool.LongRangeBuildTool;
import com.sk89q.worldedit.extent.inventory.BlockBag;
import com.sk89q.worldedit.function.mask.Mask;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.world.block.BlockState;
import com.sk89q.worldedit.world.block.BlockStateHolder;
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
import com.sk89q.worldedit.internal.cui.SelectionShapeEvent;
import com.sk89q.worldedit.internal.cui.ServerCUIHandler;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.regions.selector.CuboidRegionSelector;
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
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.registry.BlockMaterial;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import com.sk89q.worldedit.world.registry.PassthroughBlockMaterial;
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

    private static Location pose = new Location(world, -1.5, 10, 12, 0f, 0f);

    private static void fake(BlockVector3 at, BaseBlock block) {
        if (block == null) {
            trace.add("clear " + at.x());
            return;
        }
        var tag = block.getNbt().value();
        assert tag.get("author").value().equals(key.getName());
        assert tag.get("name").value().equals("worldedit:" + key.getName());
        assert tag.get("id").value().equals("minecraft:structure_block");
        assert tag.get("x").value().equals(at.x()) && tag.get("y").value().equals(at.y())
            && tag.get("z").value().equals(at.z());
        assert tag.get("posZ").value().equals(0);
        assert tag.get("showboundingbox").value().equals((byte) 1);
        trace.add("box " + at.x() + " " + at.y() + " " + tag.get("sizeX").value());
    }

    private static void overlay(Player player, LocalSession session) {
        assert ServerCUIHandler.getMaxServerCuiSize() == 48;
        var selector = new CuboidRegionSelector(world);
        session.setRegionSelector(world, selector);
        session.setCUISupport(false);
        session.setUseServerCUI(true);
        selector.selectPrimary(BlockVector3.at(-2, 254, 0), null);
        session.describeCUI(player);
        config.serverSideCUI = false;
        session.dispatchCUISetup(player);
        assert trace.isEmpty() : trace;
        config.serverSideCUI = true;
        session.dispatchCUISetup(player);
        selector.selectSecondary(BlockVector3.at(45, 255, 1), null);
        session.dispatchCUIEvent(player, new SelectionShapeEvent("cuboid"));
        pose = new Location(world, 1.5, 10, 12, 0f, 0f);
        session.updateServerCUI(player);
        assert trace.equals(List.of("box -1 255 1", "box -1 255 48", "clear -1", "box 1 255 48")) : trace;
        trace.clear();
        selector.selectSecondary(BlockVector3.at(46, 255, 1), null);
        session.dispatchCUISelection(player);
        assert ServerCUIHandler.createStructureBlock(player) == null;
        assert trace.equals(List.of("clear 1")) : trace;
        trace.clear();
        selector.selectSecondary(BlockVector3.at(2, 255, 1), null);
        pose = new Location(world, 31, 10, 12, 0f, 0f);
        assert ServerCUIHandler.createStructureBlock(player) == null;
        pose = new Location(world, 30, 10, 12, 0f, 0f);
        session.updateServerCUI(player);
        session.setCUISupport(true);
        session.updateServerCUI(player);
        session.setCUISupport(false);
        assert trace.equals(List.of("box 30 255 5", "clear 30")) : trace;
        trace.clear();

        World another = new NullWorld() {};
        session.setRegionSelector(another, selector);
        assert ServerCUIHandler.createStructureBlock(player) == null;
        assert session.getSelectionWorld() == another && session.getRegionSelector(another) == selector;
        assert selector.isDefined();
        session.setRegionSelector(world, new SphereRegionSelector(world));
        assert ServerCUIHandler.createStructureBlock(player) == null;
        session.setUseServerCUI(false);
    }

    private static final Mask stop = p -> true;
    private static Location hit;

    private static void aim(Platform platform, Player player, LocalSession session) throws Exception {
        var wand = new DistanceWand();
        wand.setTraceMask(stop);
        held = item("test:distance");
        session.setTool(held, wand);
        assert api.handleArmSwing(player);
        assert wand.actSecondary(platform, config, player, session);
        assert trace.subList(trace.size() - 2, trace.size()).equals(List.of("trace 500 false", "miss")) : trace;
        record("wand-miss");

        session.setRegionSelector(world, new CuboidRegionSelector(world));
        hit = new Location(world, -3.2, 11, 2.7);
        wand.setRange(900);
        assert wand.actSecondary(platform, config, player, session);
        assert session.getRegionSelector(world).getPrimaryPosition().equals(BlockVector3.at(-4, 11, 2));
        hit = new Location(world, 1, 12, 4);
        wand.setRange(0);
        assert wand.actPrimary(platform, config, player, session);
        assert session.getSelection(world).getVolume() == 36;
        record("wand-range");
        session.setTool(held, null);

        var stone = BlockType.REGISTRY.get("stone").getDefaultState();
        var air = BlockType.REGISTRY.get("air").getDefaultState();
        var bag = new BlockBag() {
            @Override public void fetchBlock(BlockState state) { throw new AssertionError(); }
            @Override public void storeBlock(BlockState state, int amount) { throw new AssertionError(); }
            @Override public void flushChanges() { trace.add("flush"); }
            @Override public void addSourcePosition(Location p) { throw new AssertionError(); }
            @Override public void addSingleSourcePosition(Location p) { throw new AssertionError(); }
        };
        var branches = new java.util.HashMap<BlockVector3, BlockState>();
        var level = new NullWorld() {
            @Override public int getMaxY() { return 320; }
            @Override public BlockState getBlock(BlockVector3 p) {
                if (p.y() >= 40) return branches.getOrDefault(p, air);
                if (p.y() == 22) return BlockType.REGISTRY.get("oak_log").getDefaultState();
                if (p.y() == 18) return BlockType.REGISTRY.get("bedrock").getDefaultState();
                return p.y() == 11 ? stone : air;
            }
            @Override public int getBlockLightLevel(BlockVector3 p) { return p.y() == 11 ? 7 : 11; }
            @Override public void simulateBlockMine(BlockVector3 point) { trace.add("mine " + point); }
            @SuppressWarnings("deprecation")
            @Override public boolean queueBlockBreakEffect(Platform server, BlockVector3 point,
                    BlockType type, double priority) {
                assert server == platform && type == stone.getBlockType();
                trace.add("effect " + point + " " + priority);
                return true;
            }
            @Override public BaseBlock getFullBlock(BlockVector3 p) { return getBlock(p).toBaseBlock(); }
            @Override public <T extends BlockStateHolder<T>> boolean setBlock(BlockVector3 p, T b, SideEffectSet s) {
                trace.add("set " + p + " " + (inspect ? b.toImmutableState() : b.getBlockType().id()));
                return true;
            }
        };
        var editor = new LocalSession() {
            @Override public BlockBag getBlockBag(Player actor) { return bag; }
            @Override public EditSession createEditSession(Actor actor) {
                trace.add(getWorldOverride() == level ? "clicked" : "local");
                var edit = api.newEditSessionBuilder().world(level).maxBlocks(getBlockChangeLimit()).build();
                edit.setMask(getMask());
                return edit;
            }
            @Override public void remember(EditSession edit) { trace.add("remember " + edit.size()); }
        };
        editor.setWorldOverride(world);
        var primary = new Pattern() {
            @Override public BaseBlock applyBlock(BlockVector3 p) {
                trace.add("sample " + p);
                return stone.toBaseBlock();
            }
        };
        var range = new LongRangeBuildTool(primary, air);
        range.setTraceMask(stop);
        assert range.canUse(player);
        hit = null;
        assert !range.actPrimary(platform, config, player, editor);
        hit = new Location(level, 2, 11, 0, 0, 90);
        assert range.actPrimary(platform, config, player, editor);
        assert range.actSecondary(platform, config, player, editor);
        assert trace.contains("set (2, 12, -1) minecraft:stone") : trace;
        assert trace.contains("set (2, 11, 0) minecraft:air") : trace;
        record("build");

        var replace = new BlockReplacer(air);
        assert replace.canUse(player);
        assert replace.actSecondary(platform, config, player, editor, hit, Direction.DOWN);
        var other = new Location(level, -0.25, 12, 0);
        assert replace.actPrimary(platform, config, player, editor, other, Direction.NORTH);
        assert editor.getWorldOverride() == world;
        record("replace");

        editor.setMask(p -> false);
        assert replace.actPrimary(platform, config, player, editor, other, Direction.NORTH);
        editor.setMask(null);
        editor.setBlockChangeLimit(0);
        assert range.actPrimary(platform, config, player, editor);
        assert trace.stream().noneMatch(step -> step.startsWith("set ")) : trace;
        record("tool-policy");

        var failure = new IllegalStateException("pattern");
        var failing = new BlockReplacer(new Pattern() {
            @Override public BaseBlock applyBlock(BlockVector3 p) { throw failure; }
        });
        try {
            failing.actPrimary(platform, config, player, editor, other, Direction.EAST);
            throw new AssertionError("Missing pattern exception");
        } catch (IllegalStateException expected) {
            assert expected == failure && editor.getWorldOverride() == world;
        }
        record("tool-failure");

        editor.setBlockChangeLimit(100);
        var area = new AreaPickaxe(1);
        var recursive = new RecursivePickaxe(-1.5);
        var fill = new FloodFillTool(1, primary);
        var bedrock = new Location(level, -5, 18, 3);
        for (var tool : List.<BlockTool>of(area, recursive, fill)) {
            assert tool.canUse(player);
            assert tool.actPrimary(platform, config, player, editor, other, null) == (tool == fill);
            assert tool.actPrimary(platform, config, player, editor, bedrock, null) == (tool == fill);
        }
        assert trace.equals(List.of("bedrock", "bedrock", "bedrock")) : trace;
        record("mine-denied");

        config.superPickaxeManyDrop = false;
        assert area.actPrimary(platform, config, player, editor, hit, null);
        assert trace.stream().filter(x -> x.startsWith("effect ")).count() == 9 : trace;
        record("mine-area");

        config.superPickaxeManyDrop = true;
        assert recursive.actPrimary(platform, config, player, editor, hit, null);
        assert trace.stream().filter(x -> x.startsWith("mine ")).count() == 9 : trace;
        assert trace.contains("effect (3, 11, 1) 2.0") : trace;
        record("mine-recursive");

        assert fill.actPrimary(platform, config, player, editor, hit, null);
        assert trace.stream().filter(x -> x.startsWith("sample ")).toList().equals(List.of(
            "sample (2, 11, 0)", "sample (3, 11, 0)", "sample (1, 11, 0)",
            "sample (2, 11, 1)", "sample (2, 11, -1)")) : trace;
        record("mine-fill");

        editor.setMask(p -> false);
        assert fill.actPrimary(platform, config, player, editor, hit, null);
        assert trace.stream().filter(x -> x.startsWith("sample ")).count() == 5 : trace;
        assert trace.stream().noneMatch(x -> x.startsWith("set ")) : trace;
        editor.setMask(null);
        record("mine-mask");

        editor.setBlockChangeLimit(2);
        assert recursive.actPrimary(platform, config, player, editor, hit, null);
        assert trace.contains("miss") && trace.contains("remember 2") : trace;
        record("mine-limit");

        editor.setBlockChangeLimit(100);
        var stack = new StackTool(5, p -> p.y() < 14);
        assert stack.canUse(player);
        assert !stack.actPrimary(platform, config, player, editor, hit, null);
        assert trace.isEmpty();
        assert stack.actPrimary(platform, config, player, editor, hit, Direction.UP);
        assert trace.contains("set (2, 13, 0) minecraft:stone") && trace.getLast().equals("flush") : trace;
        record("mine-stack");

        editor.setBlockChangeLimit(1);
        assert stack.actPrimary(platform, config, player, editor, hit, Direction.UP);
        assert !trace.contains("miss") && trace.contains("remember 1") && trace.getLast().equals("flush") : trace;
        record("mine-stack-limit");

        var query = new QueryTool();
        assert query.canUse(player);
        inspect = true;
        assert query.actPrimary(platform, config, player, editor, hit, Direction.NORTH);
        assert trace.contains("copy minecraft:stone") && trace.contains("light  (7/11)") : trace;
        record("query-click");

        var cycle = new BlockDataCyler();
        var target = new Location(level, -0.5, 22, -2);
        assert cycle.canUse(player);
        assert cycle.actPrimary(platform, config, player, editor, hit, null);
        assert trace.equals(List.of("worldedit.tool.data-cycler.cant-cycle")) : trace;
        record("cycle-empty");

        config.allowedDataCycleBlocks.add("minecraft:stone");
        assert cycle.actPrimary(platform, config, player, editor, target, Direction.NORTH);
        assert cycle.actSecondary(platform, config, player, editor, target, Direction.DOWN);
        assert trace.equals(List.of("worldedit.tool.data-cycler.block-not-permitted",
            "worldedit.tool.data-cycler.block-not-permitted")) : trace;
        record("cycle-denied");

        config.allowedDataCycleBlocks.add("minecraft:oak_log");
        assert cycle.actSecondary(platform, config, player, editor, target, null);
        assert cycle.actPrimary(platform, config, player, editor, target, null);
        assert trace.contains("worldedit.tool.data-cycler.cycling")
            && trace.contains("worldedit.tool.data-cycler.new-value") && trace.contains("remember 1") : trace;
        record("cycle-allowed");

        config.allowedDataCycleBlocks.remove("minecraft:oak_log");
        overrideCycle = true;
        assert cycle.actSecondary(platform, config, player, editor, target, null);
        assert cycle.actPrimary(platform, config, player, editor, target, null);
        assert trace.contains("remember 1") : trace;
        record("cycle-override");

        editor.setBlockChangeLimit(0);
        assert cycle.actPrimary(platform, config, player, editor, target, null);
        assert trace.contains("worldedit.tool.max-block-changes") && trace.contains("remember 0") : trace;
        record("cycle-limit");
        var remover = new FloatingTreeRemover();
        var stem = BlockType.REGISTRY.get("mushroom_stem").getDefaultState();
        var vine = BlockType.REGISTRY.get("vine").getDefaultState();
        var origin = BlockVector3.at(-5, 48, 9);
        var tree = new Location(level, -5, 48, 9);
        editor.setBlockChangeLimit(100);
        assert remover.canUse(player);
        assert remover.actPrimary(platform, config, player, editor, tree, null);
        assert trace.equals(List.of("worldedit.tool.deltree.not-tree")) : trace;
        record("tree-empty");

        branches.put(origin, stem);
        branches.put(origin.add(0, -1, 0), stone);
        assert remover.actPrimary(platform, config, player, editor, tree, null);
        assert trace.contains("worldedit.tool.deltree.not-floating") && trace.contains("remember 0") : trace;
        record("tree-rooted");

        branches.remove(origin.add(0, -1, 0));
        branches.put(origin.add(-1, 0, 0), BlockType.REGISTRY.get("snow").getDefaultState());
        branches.put(origin.add(1, 0, 0), vine);
        branches.put(origin.add(2, 0, 0), stone);
        branches.put(origin.add(0, 1, 0), stem);
        assert remover.actPrimary(platform, config, player, editor, tree, null);
        assert trace.contains("remember 3") : trace;
        record("tree-floating");

        editor.setBlockChangeLimit(1);
        assert remover.actPrimary(platform, config, player, editor, tree, null);
        assert trace.contains("worldedit.tool.max-block-changes") && trace.contains("remember 1") : trace;
        record("tree-limit");
        inspect = false;
        overrideCycle = false;
        config.allowedDataCycleBlocks.clear();
    }

    private static boolean inspect;
    private static boolean overrideCycle;

    private static void inspectQuery(Component message) {
        for (var piece : message.children()) {
            var click = piece.clickEvent();
            if (click != null) {
                assert click.action() == ClickEvent.Action.COPY_TO_CLIPBOARD;
                assert ((TextComponent) piece).content().equals(" (" + click.value() + ") ");
                trace.add("copy " + click.value());
            }
            if (piece.hoverEvent() != null) {
                var key = ((TranslatableComponent) piece.hoverEvent().value()).key();
                trace.add(key);
                if (key.equals("worldedit.tool.info.light.hover")) trace.add("light " + ((TextComponent) piece).content());
            }
        }
    }

    private static Player player() {
        return (Player) Proxy.newProxyInstance(Player.class.getClassLoader(), new Class<?>[]{Player.class},
            (self, method, args) -> switch (method.getName()) {
                case "getSessionKey" -> key;
                case "getUniqueId" -> key.getUniqueId();
                case "getName" -> key.getName();
                case "getWorld" -> world;
                case "canDestroyBedrock" -> { trace.add("bedrock"); yield false; }
                case "getBlockTrace" -> {
                    assert args.length == 3 && args[2] == stop;
                    trace.add("trace " + args[0] + " " + args[1]);
                    yield hit;
                }
                case "printError" -> { trace.add(inspect ? ((TranslatableComponent) args[0]).key() : "miss"); yield null; }
                case "printInfo" -> { trace.add(inspect ? ((TranslatableComponent) args[0]).key() : "info"); yield null; }
                case "getLocation" -> pose;
                case "isPlayer" -> true;
                case "sendFakeBlock" -> { fake((BlockVector3) args[0], (BaseBlock) args[1]); yield null; }
                case "getItemInHand" -> {
                    assert args[0] == HandSide.MAIN_HAND;
                    yield new BaseItemStack(held);
                }
                case "print" -> {
                    if (inspect) inspectQuery((Component) args[0]);
                    else trace.add("print");
                    yield null;
                }
                case "dispatchCUIEvent" -> {
                    CUIEvent message = (CUIEvent) args[0];
                    trace.add(message.getTypeId() + ":" + String.join("|", message.getParameters()));
                    yield null;
                }
                case "hasPermission" -> !args[0].equals("worldedit.override.data-cycler") || overrideCycle;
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
    private static Object translations;
    private static synchronized Object translations(Class<?> type) throws Exception {
        if (translations != null) return type.cast(translations);
        Path root = Files.createTempDirectory("tool-lang-");
        Class<?> archives = Class.forName("com.sk89q.worldedit.util.io.file.ArchiveUnpacker");
        Object unpacker = archives.getConstructor(Path.class).newInstance(root);
        ResourceLoader loader = root::resolve;
        translations = type.getConstructor(archives, ResourceLoader.class).newInstance(unpacker, loader);
        return translations;
    }

    public static void main(String[] args) throws Exception {
        // The test registry contains only a few blocks. Supplying a single
        // valid legacy row keeps its public reverse lookup deterministic.
        var legacy = Files.createTempFile("tool-legacy-", ".json");
        Files.writeString(legacy, """
            {"blocks":{"1:0":"minecraft:stone"},"items":{}}
            """);
        ResourceLoader resources = new ResourceLoader() {
            @Override public Path getLocalResource(String name) { return Path.of("registry").resolve(name); }
            @Override public java.net.URL getResource(Class<?> type, String name) throws java.io.IOException {
                return name.equals("legacy.json") ? legacy.toUri().toURL() : ResourceLoader.super.getResource(type, name);
            }
        };
        var provider = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:tool";
                case "getConfiguration" -> config;
                case "getTranslationManager" -> translations(method.getReturnType());
                case "getResourceLoader" -> resources;
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.GAME_HOOKS, Preference.NORMAL, Capability.WORLDEDIT_CUI, Preference.NORMAL,
                    Capability.PERMISSIONS, Preference.NORMAL, Capability.WORLD_EDITING, Preference.NORMAL);
                case "getRegistries" -> BundledRegistries.getInstance();
                case "matchPlayer", "matchWorld" -> params[0];
                case "getWatchdog", "getDataFixer", "setGameHooksEnabled" -> null;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        var listener = new Listener();
        api.getPlatformManager().register(provider);
        api.getEventBus().register(listener);
        try {
            BlockType.REGISTRY.register("minecraft:structure_block", new BlockType("minecraft:structure_block"));
            // Standalone bundled metadata does not mark air like a live game registry.
            BlockType.REGISTRY.register("minecraft:air", new BlockType("minecraft:air") {
                @Override public BlockMaterial getMaterial() {
                    return new PassthroughBlockMaterial(super.getMaterial()) {
                        @Override public boolean isAir() { return true; }
                    };
                }
            });
            BlockType.REGISTRY.register("minecraft:stone", new BlockType("minecraft:stone"));
            BlockType.REGISTRY.register("minecraft:bedrock", new BlockType("minecraft:bedrock"));
            BlockType.REGISTRY.register("minecraft:oak_log", new BlockType("minecraft:oak_log") {
                @Override public Map<String, ? extends Property<?>> getPropertyMap() {
                    var fields = new java.util.TreeMap<String, Property<?>>();
                    fields.put("open", new BooleanProperty("open", List.of(false, true)));
                    fields.put("lit", new BooleanProperty("lit", List.of(false, true)));
                    return fields;
                }
            });
            for (String name : List.of("mushroom_stem", "vine", "snow")) {
                var id = "minecraft:" + name;
                BlockType.REGISTRY.register(id, new BlockType(id));
            }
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
            aim(provider, base, session);
            overlay(base, session);
            idle(base, session);
            restore(base);
        } finally {
            api.getEventBus().unregister(listener);
            api.getPlatformManager().unregister(provider);
            Files.deleteIfExists(legacy);
        }
    }
}
