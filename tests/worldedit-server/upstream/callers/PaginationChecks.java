// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.util.formatting.component.CodeFormat;
import com.sk89q.worldedit.util.formatting.component.ErrorFormat;
import com.sk89q.worldedit.util.formatting.component.InvalidComponentException;
import com.sk89q.worldedit.util.formatting.component.MessageBox;
import com.sk89q.worldedit.util.formatting.component.PaginationBox;
import com.sk89q.worldedit.util.formatting.component.SubtleFormat;
import com.sk89q.worldedit.util.formatting.component.TextComponentProducer;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.serializer.gson.GsonComponentSerializer;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.translation.TranslationManager;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.stream.IntStream;

public final class PaginationChecks {
    private PaginationChecks() {}

    private static void result(String label, Object value) {
        System.out.println("RF_RESULT " + label + " " + (value instanceof Component component
            ? GsonComponentSerializer.INSTANCE.serialize(component) : value));
    }

    private static final class Header extends MessageBox {
        Header(String title) { super(title, new TextComponentProducer(), TextColor.RED); }
        Component center(TextComponent text) { return centerAndBorder(text); }
    }

    private static final class Rows extends PaginationBox {
        private final List<String> trace = new ArrayList<>();

        Rows() { super("Rows", "/history %page%: %page%"); }

        @Override public int getComponentsSize() {
            trace.add("size:" + getCurrentPage());
            return getCurrentPage() == 2 ? 4 : 7;
        }

        @Override public Component getComponent(int index) {
            trace.add("item:" + index + ":" + getCurrentPage());
            return TextComponent.of(index);
        }
    }

    // Only the reference platform requests this service. Use its own embedded translations.
    private static final class Messages {
        private static Object load() throws IOException {
            var root = Path.of("translations").toAbsolutePath();
            return new TranslationManager(new ArchiveUnpacker(root.resolve("archive")), root::resolve);
        }
    }

    private static void invalid() throws Exception {
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        var platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:pages";
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL);
                case "getConfiguration" -> config;
                case "getTranslationManager" -> Messages.load();
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        var api = WorldEdit.getInstance();
        api.getPlatformManager().register(platform);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            for (int page : new int[]{0, -1, 2}) {
                try {
                    PaginationBox.fromStrings("invalid", null, List.of("entry")).create(page);
                    throw new AssertionError("Invalid page accepted");
                } catch (InvalidComponentException expected) {
                    result("invalid-" + page, expected.getMessage());
                    result("invalid-key-" + page, expected.getRichMessage());
                }
            }
        } finally {
            api.getPlatformManager().unregister(platform);
        }
    }

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.ENGLISH);
        var box = new Header("A\ud83d\ude3a");
        box.getContents().append(CodeFormat.wrap("cmd", " --help")).append(SubtleFormat.wrap("extra"));
        result("box", box.create());
        box.getContents().append(ErrorFormat.wrap("error"));
        result("repeat", box.create());
        for (int length : new int[]{0, 1, 42, 43, 44, 45, 46, 47, 48}) {
            result("border-" + length, box.center(TextComponent.of("x".repeat(length))));
        }
        result("nested", box.center(TextComponent.of("hi").append(TextComponent.of("\ud83d\ude3a")
            .append(TextComponent.of("nested"))).append(TranslatableComponent.of("elided")
            .append(TextComponent.of("not counted")))));
        var lines = IntStream.rangeClosed(1, 21).mapToObj(Integer::toString).toList();
        for (int page : new int[]{1, 2, 3}) {
            result("page-" + page, PaginationBox.fromStrings("help", "/help %page%", lines).create(page));
        }
        var console = PaginationBox.fromStrings("help", "/help %page%", lines);
        console.formatForConsole();
        result("console", console.create(2));
        var values = new ArrayList<Component>();
        var live = PaginationBox.fromComponents("live", null, values);
        result("empty", live.create(1));
        values.add(TextComponent.of("late"));
        result("live", live.create(1));
        var rows = new Rows();
        rows.setComponentsPerPage(3);
        result("callback", rows.create(2));
        result("trace", rows.trace);
        rows.setComponentsPerPage(0);
        result("zero", rows.create(1));
        try {
            live.create();
            throw new AssertionError("Parameterless create accepted");
        } catch (IllegalStateException expected) {
            result("no-page", expected.getMessage());
        }
        try {
            PaginationBox.fromStrings("help", "/bad", lines);
            throw new AssertionError("Invalid command accepted");
        } catch (IllegalArgumentException expected) {
            result("bad-command", expected.getMessage());
        }
        invalid();
    }
}
