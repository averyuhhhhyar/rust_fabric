// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.util.SideEffect;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.formatting.WorldEditText;
import com.sk89q.worldedit.util.formatting.component.CodeFormat;
import com.sk89q.worldedit.util.formatting.component.CommandListBox;
import com.sk89q.worldedit.util.formatting.component.ErrorFormat;
import com.sk89q.worldedit.util.formatting.component.LabelFormat;
import com.sk89q.worldedit.util.formatting.component.SideEffectBox;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.serializer.gson.GsonComponentSerializer;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.nio.file.Path;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;

public final class HelpChecks {
    private HelpChecks() {}

    private static void record(String label, Object value) {
        System.out.println("RF_RESULT " + label + " " + (value instanceof Component component
            ? GsonComponentSerializer.INSTANCE.serialize(component) : value));
    }

    @SuppressWarnings("deprecation")
    private static void commands() throws Exception {
        var box = new CommandListBox("Commands", "/help %page%", "/help");
        box.appendCommand("/one", LabelFormat.wrap("Missing ", "insertion"));
        box.appendCommand("/two", "Literal", "//two");
        box.appendCommand("/three", TextComponent.of("Styled", TextColor.RED)
            .append(CodeFormat.wrap("//three")).append(ErrorFormat.wrap("!"))
            .append(TextComponent.of("\ud83d\ude3a")), "//three --help");
        box.setComponentsPerPage(2);
        record("count", box.getComponentsSize());
        record("help", box.isHidingHelp());
        record("first", box.create(1));
        record("last", box.create(2));
        box.setHidingHelp(true);
        record("hide", box.isHidingHelp());
        record("plain", box.getComponent(0));
        record("suggest", box.getComponent(2));
        box.setHidingHelp(false);
        record("question", box.getComponent(1));
    }

    // Only the reference platform asks for its own translation service.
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

    public static void main(String[] args) throws Exception {
        var defaults = SideEffectSet.defaults();
        commands();
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        var supported = new LinkedHashSet<>(List.of(SideEffect.NETWORK, SideEffect.EVENTS, SideEffect.UPDATE,
            SideEffect.NEIGHBORS, SideEffect.VALIDATION, SideEffect.POI_UPDATE, SideEffect.ENTITY_AI, SideEffect.LIGHTING));
        var platform = (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, params) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:help";
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.WORLD_EDITING, Preference.NORMAL);
                case "getRegistries" -> BundledRegistries.getInstance();
                case "getTranslationManager" -> Messages.get();
                case "getConfiguration" -> config;
                case "getSupportedSideEffects" -> supported;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == params[0];
                default -> throw new AssertionError(method);
            });
        Locale original = Locale.getDefault();
        var api = WorldEdit.getInstance();
        api.getPlatformManager().register(platform);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            Locale.setDefault(Locale.FRANCE);
            var panel = new SideEffectBox(defaults.with(SideEffect.LIGHTING, SideEffect.State.DELAYED));
            record("visible", panel.getComponentsSize());
            for (int i = 0; i < panel.getComponentsSize(); i++) {
                var row = panel.getComponent(i);
                record("row-" + i, row);
                record("description-" + i, WorldEditText.reduceToText(row.children().get(0).hoverEvent().value(), Locale.US));
            }
            record("us", WorldEditText.reduceToText(panel.create(1), Locale.US).replace("\n", "\\n"));
            Locale.setDefault(Locale.JAPAN);
            supported.clear();
            record("cached", new SideEffectBox(SideEffectSet.none()).create(1));
            record("delayed", WorldEditText.reduceToText(
                TranslatableComponent.of(SideEffect.State.DELAYED.getDisplayName()), Locale.US));
        } finally {
            Locale.setDefault(original);
            api.getPlatformManager().unregister(platform);
        }
    }
}
