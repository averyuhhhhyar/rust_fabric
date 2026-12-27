// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.platform.PlatformReadyEvent;
import com.sk89q.worldedit.event.platform.PlatformUnreadyEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.factory.ItemFactory;
import com.sk89q.worldedit.extension.factory.parser.DefaultItemParser;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.internal.registry.InputParser;
import com.sk89q.worldedit.util.HandSide;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.io.ResourceLoader;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import com.sk89q.worldedit.world.registry.LegacyMapper;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** A plugin changes the historic ID table without changing the game's item names. */
public final class ItemParserChecks implements ResourceLoader {
    private int reads;

    @Override public Path getLocalResource(String name) { return Path.of(name); }

    @Override public URL getResource(Class<?> owner, String name) throws IOException {
        assert owner == LegacyMapper.class && name.equals("legacy.json");
        reads++;
        return Files.writeString(getLocalResource(name), """
            {"blocks":{},"items":{"1:0":"plugin:berry","1:2":"minecraft:apple"}}
            """, StandardOpenOption.CREATE_NEW).toUri().toURL();
    }

    // This nested class is only loaded by the reference platform.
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

    private Platform platform() {
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        return (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(), new Class<?>[]{Platform.class},
            (self, method, args) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:items";
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.WORLD_EDITING, Preference.NORMAL);
                case "getConfiguration" -> config;
                case "getRegistries" -> BundledRegistries.getInstance();
                case "getTranslationManager" -> Messages.get();
                case "getResourceLoader" -> this;
                case "getDataFixer" -> null;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == args[0];
                default -> throw new AssertionError(method);
            });
    }

    private static String invalid(ItemFactory factory, ParserContext context, String input) {
        try {
            factory.parseFromInput(input, context);
            throw new AssertionError(input);
        } catch (InputParseException error) {
            var message = (TranslatableComponent) error.getRichMessage();
            return error.getClass().getSimpleName() + ":" + message.key()
                + message.args().stream().map(arg -> ((TextComponent) arg).content()).toList();
        }
    }

    private static void record(String name, Object value) {
        System.out.println("RF_RESULT " + name + " " + value);
    }

    private static Player player(BaseItemStack held, ItemType berry, List<HandSide> calls) {
        return (Player) Proxy.newProxyInstance(Player.class.getClassLoader(), new Class<?>[]{Player.class},
            (self, method, args) -> {
                if (!method.getName().equals("getItemInHand")) throw new AssertionError(method);
                var side = (HandSide) args[0];
                calls.add(side);
                return side == HandSide.MAIN_HAND ? held : new BaseItemStack(berry);
            });
    }

    private static void hands(ItemFactory factory, ParserContext context, ItemType berry) throws Exception {
        context.setActor(null);
        record("absent", invalid(factory, context, "HAND"));
        context.setActor((Actor) Proxy.newProxyInstance(Actor.class.getClassLoader(), new Class<?>[]{Actor.class},
            (self, method, args) -> { throw new AssertionError(method); }));
        record("not-player", invalid(factory, context, "oFfHaNd"));

        var source = factory.parseFromInput("apple{keep:1,sub:{old:1}}", context);
        var held = new BaseItemStack(source.getType(), LazyReference.computed(source.getNbt()), 42);
        var calls = new ArrayList<HandSide>();
        context.setActor(player(held, berry, calls));
        var plain = factory.parseFromInput("hAnD", context);
        assert plain != held && plain.getNbt() == held.getNbt();
        var merged = factory.parseFromInput("hand{sub:{new:2}}", context);
        assert merged.getNbt().equals(factory.parseFromInput("apple{keep:1,sub:{new:2}}", context).getNbt());
        assert !merged.getNbt().equals(held.getNbt()) && held.getNbt() == source.getNbt();
        record("main", List.of(plain.getType().id(), merged.getNbt().value().size(), held.getAmount()));
        var other = factory.parseFromInput("OFFHAND{sub:'fruit'}", context);
        assert other.getType() == berry && other.getNbt() != null;
        assert invalid(factory, context, "offhand{").contains("hanging-lbrace");
        assert calls.equals(List.of(HandSide.MAIN_HAND, HandSide.MAIN_HAND, HandSide.OFF_HAND));
        record("offhand", calls);
    }

    public static void main(String[] args) throws Exception {
        var api = WorldEdit.getInstance();
        var factory = api.getItemFactory();
        assert api.getItemFactory() == factory && factory.getParsers().getFirst() instanceof DefaultItemParser;
        var context = new ParserContext();
        var apple = new ItemType("minecraft:apple");
        var berry = new ItemType("plugin:berry");
        ItemType.REGISTRY.register(apple.id(), apple);
        ItemType.REGISTRY.register(berry.id(), berry);
        // A held item already has a type, so it needs no active platform or registry lookup.
        context.setActor(player(new BaseItemStack(apple), berry, new ArrayList<>()));
        assert factory.parseFromInput("hand", context).getType() == apple;
        context.setActor(null);
        var fixture = new ItemParserChecks();
        var platform = fixture.platform();
        var original = Locale.getDefault();
        Locale.setDefault(Locale.US);
        api.getPlatformManager().register(platform);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            api.getEventBus().post(new PlatformReadyEvent(platform));
            var named = factory.parseFromInput("ApPlE", context);
            assert named.getType() == apple && named.getNbtReference() == null;
            record("names", List.of(named.getType().id(), factory.parseFromInput("PLUGIN:BERRY", context).getType().id()));
            record("complete", List.of(factory.getSuggestions("Ap", context), factory.getSuggestions("plugin:b", context)));
            record("brace", List.of(invalid(factory, context, "😺{"), invalid(factory, context, "apple{a:1")));
            record("invalid", List.of(invalid(factory, context, "apple{}"), invalid(factory, context, "apple{x:1,}")));
            record("unknown", List.of(invalid(factory, context, "unknown{}"), invalid(factory, context, "item ")));
            record("tag", factory.parseFromInput("apple{x:1}unused", context).getNbt().value().keySet());
            context.setTryLegacy(false);
            record("disabled", invalid(factory, context, "1"));
            context.setTryLegacy(true);
            record("whole", List.of(invalid(factory, context, "1{x:1}"), invalid(factory, context, "1:"),
                invalid(factory, context, "1:2:3"), invalid(factory, context, "2147483648")));
            assert fixture.reads == 0;
            assert factory.parseFromInput("+１", context).getType() == berry;
            assert factory.parseFromInput("1:+٢", context).getType() == apple;
            record("legacy", List.of(fixture.reads, invalid(factory, context, "2")));
            assert fixture.reads == 1;
            hands(factory, context, berry);
            factory.register(new InputParser<>(api) {
                @Override public BaseItem parseFromInput(String input, ParserContext parser) {
                    return input.equals("apple") ? new BaseItem(berry) : null;
                }
            });
            assert factory.parseFromInput("apple", context).getType() == berry;
            assert new ItemFactory(api).parseFromInput("apple", context).getType() == apple;
        } finally {
            api.getEventBus().post(new PlatformUnreadyEvent(platform));
            api.getPlatformManager().unregister(platform);
            Locale.setDefault(original);
        }
    }
}
