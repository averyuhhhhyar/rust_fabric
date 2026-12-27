// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.LocalSession;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformReadyEvent;
import com.sk89q.worldedit.event.platform.PlatformUnreadyEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.factory.PatternFactory;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.extent.buffer.ExtentBuffer;
import com.sk89q.worldedit.extent.clipboard.Clipboard;
import com.sk89q.worldedit.function.pattern.ClipboardPattern;
import com.sk89q.worldedit.function.pattern.ExtentBufferedCompositePattern;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.function.pattern.RandomPattern;
import com.sk89q.worldedit.function.pattern.RandomStatePattern;
import com.sk89q.worldedit.function.pattern.RepeatingExtentPattern;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.registry.state.BooleanProperty;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.session.ClipboardHolder;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockCategory;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;

/** Use plugin-owned states, a recording extent and the same bytecode for both products. */
public final class PatternChecks {
    private static final BlockVector3 ZERO = BlockVector3.ZERO;
    private static final BooleanProperty LIT = new BooleanProperty("lit", List.of(false, true));
    private final PatternFactory factory;
    private final ParserContext context = new ParserContext();
    private final List<BlockVector3> reads = new ArrayList<>();
    private final BlockType lamp;
    private final BlockType bulb;
    private final BaseBlock current;
    private final Clipboard clipboard;

    private static void record(String label, Object value) {
        System.out.println("RF_RESULT " + label + " " + value);
    }

    private static BlockType register(String name) {
        var block = new BlockType("minecraft:" + name) {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() {
                return Map.of(LIT.name(), LIT);
            }
        };
        BlockType.REGISTRY.register(block.id(), block);
        return block;
    }

    private PatternChecks(WorldEdit api) {
        factory = api.getPatternFactory();
        assert factory == api.getPatternFactory();
        lamp = register("lamp");
        bulb = register("bulb");
        var category = new BlockCategory("minecraft:lights") {
            @SuppressWarnings("deprecation")
            @Override protected Set<BlockType> load() { return Set.of(lamp); }
        };
        BlockCategory.REGISTRY.register(category.id(), category);
        context.setTryLegacy(false);
        context.setRestricted(false);
        current = lamp.getDefaultState().with(LIT, true).toBaseBlock();
        clipboard = (Clipboard) Proxy.newProxyInstance(Clipboard.class.getClassLoader(),
            new Class<?>[]{Clipboard.class}, (self, method, args) -> switch (method.getName()) {
                case "getMinimumPoint" -> BlockVector3.at(-7, 10, 50);
                case "getMaximumPoint" -> BlockVector3.at(-5, 11, 53);
                case "getBlock" -> current.toImmutableState();
                case "getFullBlock" -> {
                    reads.add((BlockVector3) args[0]);
                    yield current;
                }
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == args[0];
                default -> throw new AssertionError(method);
            });
    }

    private Pattern parse(String input) throws InputParseException {
        return factory.parseFromInput(input, context);
    }

    private String invalid(String input) {
        try {
            parse(input);
            throw new AssertionError(input);
        } catch (InputParseException e) {
            var message = (TranslatableComponent) e.getRichMessage();
            return e.getClass().getSimpleName() + ":" + message.key()
                + message.args().stream().map(arg -> ((TextComponent) arg).content()).toList();
        } catch (NumberFormatException e) {
            return "NumberFormat:" + e.getMessage();
        }
    }

    private static void noChoice(RandomPattern pattern) {
        try {
            pattern.applyBlock(ZERO);
            throw new AssertionError("no positive weight");
        } catch (RuntimeException expected) {
            assert expected.getClass() == RuntimeException.class;
            assert "ProportionalFillPattern".equals(expected.getMessage());
        }
    }

    private void random() throws Exception {
        var random = new RandomPattern();
        random.add(lamp.getDefaultState(), 0);
        noChoice(random);
        random = new RandomPattern();
        random.add(lamp.getDefaultState(), -1);
        random.add(bulb.getDefaultState(), 2);
        assert random.applyBlock(ZERO).getBlockType() == bulb;
        random.add(lamp.getDefaultState(), Double.NaN);
        noChoice(random);
        var weighted = parse("25.%lamp[lit=true]%ignored,1.5%lamp[lit=true]");
        assert weighted instanceof RandomPattern;
        assert weighted.applyBlock(ZERO).equals(current);
        noChoice((RandomPattern) parse("0%lamp,0%bulb"));
        record("weights", List.of(weighted.applyBlock(ZERO).getAsString(),
            invalid("lamp,1%"), invalid("1%%lamp,bulb")));
        var state = parse("*lamp");
        assert state instanceof RandomStatePattern;
        assert !context.isPreferringWildcard();
        assert parse("*lamp[lit=true]") instanceof BaseBlock;
        var states = lamp.getAllStates();
        for (String input : List.of("##lights", "##*LIGHTS", "*lamp")) {
            Pattern choice = parse(input);
            for (int i = 0; i < 20; i++) {
                var block = choice.applyBlock(ZERO).toImmutableState();
                assert states.contains(block);
                if (input.equals("##lights")) assert block == lamp.getDefaultState();
            }
        }
        record("choices", List.of(states.size(), invalid("##UNKNOWN"), state.getClass().getSimpleName()));
        record("wildcard", List.of(invalid("*does_not_exist"), context.isPreferringWildcard()));
        context.setPreferringWildcard(false);
    }

    private void applying() throws Exception {
        record("extent", invalid("^bulb"));
        context.setExtent(clipboard);
        reads.clear();
        assert parse("^bulb").applyBlock(ZERO).getState(LIT);
        assert !parse("^[lit=false]").applyBlock(ZERO).getState(LIT);
        assert !parse("^[lit=wrong,unused=false]").applyBlock(ZERO).getState(LIT);
        assert parse("^[unused=false]").applyBlock(ZERO).equals(current);
        Pattern composed = parse("^bulb[lit=false]");
        assert composed instanceof ExtentBufferedCompositePattern;
        var result = composed.applyBlock(ZERO);
        assert result.getBlockType() == bulb && !result.getState(LIT);
        assert composed.applyBlock(ZERO).equals(result);
        assert reads.equals(List.of(ZERO));
        record("applying", List.of(result.getAsString(), reads));
        record("states", List.of(invalid("^[lit"), invalid("^[]"), invalid("^[lit]"),
            invalid("^[=x]"), invalid("^[lit=]"), invalid("^[😺=a,😺=b]")));
        assert !parse("^[lit=false,,]").applyBlock(ZERO).getState(LIT);
        var buffer = new ExtentBuffer(clipboard, point -> point.y() > 0);
        var above = BlockVector3.at(0, 1, 0);
        assert !buffer.setBlock(ZERO, result) && buffer.setBlock(above, result);
        assert buffer.getFullBlock(above).equals(result);
        assert buffer.getFullBlock(ZERO) == current;
        record("mask", List.of(buffer.getBlock(above).getAsString(), buffer.getBlock(ZERO).getAsString()));
    }

    private void copying() throws Exception {
        record("session", invalid("#copy@bad"));
        context.setSession(new LocalSession());
        record("offsets", List.of(invalid("#copy"), invalid("#clipboard@[1,2]"),
            invalid("#copy@[1,2,3,4]"), invalid("#copy@[1,😺,0]")));
        context.getSession().setClipboard(new ClipboardHolder(clipboard));
        reads.clear();
        var nested = (ClipboardPattern) parse("#CoPy@[-1,０,+3,]");
        assert nested.getExtent() == clipboard;
        assert nested.applyBlock(BlockVector3.at(-4, -1, 0)) == current;
        nested.setOffset(BlockVector3.at(1, 1, -2));
        nested.setOrigin(BlockVector3.at(10, 20, 30));
        assert nested.applyBlock(BlockVector3.at(Integer.MAX_VALUE, 0, -1)) == current;
        var repeated = new RepeatingExtentPattern(clipboard, ZERO, ZERO);
        assert repeated.applyBlock(BlockVector3.at(-1, -2, -3)) == current;
        record("wrapped", List.of(reads, nested.getOrigin(), nested.getOffset()));
    }

    private void plugins(WorldEdit api) throws Exception {
        record("parsers", factory.getParsers().stream().map(p -> p.getClass().getSimpleName()).toList());
        record("complete", List.of(factory.getSuggestions("lamp,12%#co", context),
            factory.getSuggestions("#clipboard@", context), factory.getSuggestions("^bulb[l", context)));
        var custom = new InputParser<Pattern>(api) {
            @Override public Pattern parseFromInput(String input, ParserContext ignored) {
                return input.equals("custom") ? current : null;
            }
        };
        factory.register(custom);
        assert parse("custom") == current;
        assert parse("custom,custom").applyBlock(ZERO) == current;
        record("custom", List.of(factory.getParsers().size(), new PatternFactory(api).getParsers().size()));
    }

    // Keep the reference translation implementation on the stock class path only.
    private static final class Messages {
        private static TranslationManager manager;
        static Object get() throws IOException {
            if (manager == null) {
                var root = Path.of("translations");
                manager = new TranslationManager(new ArchiveUnpacker(root.resolve("archives")), root::resolve);
            }
            return manager;
        }
    }

    private static Platform platform() {
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        return (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(), new Class<?>[]{Platform.class},
            (self, method, args) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:patterns";
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.WORLD_EDITING, Preference.NORMAL);
                case "getConfiguration" -> config;
                case "getRegistries" -> BundledRegistries.getInstance();
                case "getTranslationManager" -> Messages.get();
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == args[0];
                default -> throw new AssertionError(method);
            });
    }

    public static void main(String[] args) throws Exception {
        noChoice(new RandomPattern());
        var api = WorldEdit.getInstance();
        var platform = platform();
        var original = Locale.getDefault();
        Locale.setDefault(Locale.US);
        api.getPlatformManager().register(platform);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            api.getEventBus().post(new PlatformReadyEvent(platform));
            var checks = new PatternChecks(api);
            checks.random();
            checks.applying();
            checks.copying();
            checks.plugins(api);
        } finally {
            api.getEventBus().post(new PlatformUnreadyEvent(platform));
            api.getPlatformManager().unregister(platform);
            Locale.setDefault(original);
        }
    }
}
