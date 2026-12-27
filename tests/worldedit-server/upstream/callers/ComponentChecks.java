// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonParseException;
import com.sk89q.worldedit.internal.command.CommandUtil;
import com.sk89q.worldedit.util.formatting.text.BlockNbtComponent;
import com.sk89q.worldedit.util.formatting.text.BlockNbtComponent.WorldPos.Coordinate;
import com.sk89q.worldedit.util.formatting.text.BuildableComponent;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.ComponentBuilders;
import com.sk89q.worldedit.util.formatting.text.EntityNbtComponent;
import com.sk89q.worldedit.util.formatting.text.KeybindComponent;
import com.sk89q.worldedit.util.formatting.text.ScoreComponent;
import com.sk89q.worldedit.util.formatting.text.SelectorComponent;
import com.sk89q.worldedit.util.formatting.text.StorageNbtComponent;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import com.sk89q.worldedit.util.formatting.text.renderer.FriendlyComponentRenderer;
import com.sk89q.worldedit.util.formatting.text.renderer.TranslatableComponentRenderer;
import com.sk89q.worldedit.util.formatting.text.serializer.gson.GsonComponentSerializer;
import com.sk89q.worldedit.util.formatting.text.serializer.plain.PlainComponentSerializer;
import com.sk89q.worldedit.util.kyori.Key;
import java.text.MessageFormat;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.function.Supplier;

/** Compile once against the reference. Command and selector fields remain inert strings. */
public final class ComponentChecks {
    private ComponentChecks() {}

    private static void record(String name, Object output) {
        System.out.println("RF_RESULT " + name + "=" + output);
    }

    private static void rejects(String name, Supplier<?> action) {
        try {
            throw new AssertionError("unexpected success: " + action.get());
        } catch (RuntimeException failure) {
            record(name, failure.getClass().getSimpleName() + " " + failure.getMessage());
        }
    }

    @SuppressWarnings("deprecation")
    private static void compatibleRendering(GsonComponentSerializer json) {
        var gson = GsonComponentSerializer.populate(new GsonBuilder()).create();
        assert gson.toJson(TextColor.RED).equals("\"red\"");
        assert gson.fromJson("\"bold\"", TextDecoration.class) == TextDecoration.BOLD;
        assert gson.toJson(ClickEvent.Action.SUGGEST_COMMAND).equals("\"suggest_command\"");
        assert gson.fromJson("\"show_text\"", HoverEvent.Action.class) == HoverEvent.Action.SHOW_TEXT;
        var pos = gson.fromJson("\"^1 ^2 ^3\"", BlockNbtComponent.Pos.class);
        assert gson.toJson(pos).equals("\"^1.0 ^2.0 ^3.0\"");
        try {
            throw new AssertionError(gson.fromJson("\"RED\"", TextColor.class));
        } catch (JsonParseException expected) {
            assert expected.getMessage().equals("invalid text color:  RED");
        }

        var lookups = new ArrayList<String>();
        var renderer = FriendlyComponentRenderer.<Locale>from((locale, key) -> {
            assert locale.equals(Locale.JAPAN);
            lookups.add(key);
            return new MessageFormat(key.equals("slot") ? "{0}!" : key, locale);
        });
        var hint = HoverEvent.showText(TranslatableComponent.of("hover"));
        var child = TranslatableComponent.of("child");
        var simple = TranslatableComponent.of("simple").hoverEvent(hint).append(child);
        assert renderer.render(simple, Locale.JAPAN).children().isEmpty();
        assert lookups.equals(List.of("simple", "hover"));
        lookups.clear();
        var argument = TranslatableComponent.of("arg");
        var withArg = TranslatableComponent.of("slot", argument).hoverEvent(hint).append(child);
        var rendered = renderer.render(withArg, Locale.JAPAN);
        assert json.serialize(rendered).contains("\"text\":\"child\"");
        assert lookups.equals(List.of("slot", "hover", "arg", "hover", "child"));

        String command = "//perf 😺 <quoted>";
        var usage = CommandUtil.createNewCommandReplacementText(command);
        assert usage.color() == TextColor.GOLD && usage.children().size() == 2;
        var link = usage.children().getFirst();
        assert link.hasDecoration(TextDecoration.UNDERLINED);
        assert link.clickEvent().action() == ClickEvent.Action.SUGGEST_COMMAND;
        assert link.clickEvent().value().equals(command);
        assert PlainComponentSerializer.INSTANCE.serialize(usage).equals("Please use " + command + " instead.");
    }

    public static void main(String[] args) {
        var json = GsonComponentSerializer.INSTANCE;
        compatibleRendering(json);
        var plain = PlainComponentSerializer.INSTANCE;
        var renderer = TranslatableComponentRenderer.<Locale>from((locale, key) ->
            new MessageFormat(key.equals("slot") ? "<{0}>" : "Translated " + key, locale));
        var local = BlockNbtComponent.LocalPos.of(1.25, 0, 3);
        var world = BlockNbtComponent.WorldPos.of(Coordinate.relative(1),
            Coordinate.absolute(4), Coordinate.of(0, Coordinate.Type.RELATIVE));
        var storage = Key.of("example|path/to-data", '|');
        var score = ScoreComponent.make("source", "points", builder -> builder.value("17"));
        var selector = SelectorComponent.make("@p", builder -> builder.pattern("@a[tag=builders]"));
        var keybind = KeybindComponent.of("key.jump", TextColor.RED, TextDecoration.BOLD);
        var child = TranslatableComponent.of("child");
        var command = ClickEvent.of(ClickEvent.Action.SUGGEST_COMMAND, "//set 😺 <stone> & \"air\"");
        var hover = HoverEvent.showText(TranslatableComponent.of("help"));
        int index = 0;
        for (BuildableComponent<?, ?> value : List.of(keybind, selector, score, score.value(null),
                BlockNbtComponent.of("Inventory[0]", local),
                BlockNbtComponent.make(builder -> builder.nbtPath("b").pos(world).interpret(true)),
                EntityNbtComponent.of("Name", "@s"), StorageNbtComponent.of("data", storage))) {
            var builder = value.toBuilder().append(child).clickEvent(command).hoverEvent(hover).insertion("copy");
            Component message = builder.build();
            builder.append(TextComponent.of("later")).resetStyle();
            assert message.children().size() == 1 && message.children().getFirst() == child;
            assert message.style().clickEvent().value().equals(command.value());
            String wire = json.serialize(message);
            var restored = json.deserialize(wire);
            assert json.serialize(restored).equals(wire);
            assert restored.equals(message);
            assert restored.hashCode() == message.hashCode();
            var rendered = renderer.render(TranslatableComponent.of("slot", message), Locale.JAPAN);
            record("wire-" + index, wire);
            record("translation-" + index++, json.serialize(rendered));
        }

        Component sequence = ComponentBuilders.keybind("jump").append(ComponentBuilders.selector("@r"))
            .append(ComponentBuilders.score("who", "obj")).append(child).build();
        assert keybind.keybind(keybind.keybind()) == keybind;
        assert keybind.style(keybind.style()) == keybind;
        assert keybind.toBuilder().build().equals(keybind);
        assert json.deserialize("{\"nbt\":\"n\",\"entity\":\"@e\",\"storage\":\"ignored\"}")
            .equals(EntityNbtComponent.of("n", "@e"));
        assert json.deserialize("{\"nbt\":\"n\",\"block\":\"1 ~2 ~0\"}")
            .equals(BlockNbtComponent.of("n", BlockNbtComponent.WorldPos.of(Coordinate.absolute(1),
                Coordinate.relative(2), Coordinate.relative(0))));
        record("plain", plain.serialize(sequence));
        var buf = new StringBuilder(">");
        new PlainComponentSerializer(key -> "K:" + key.keybind(), tr -> "T:" + tr.key()).serialize(buf, sequence);
        record("custom", buf);
        record("literal", plain.deserialize("keep {\"keybind\":\"x\"}").content());
        record("order", List.of(storage.asString(), Key.of("mine"), Key.of(":path"),
            Key.of("a:z").compareTo(Key.of("b:x")), Key.of("aa:z").compareTo(Key.of("c:z"))));
        record("positions", List.of(local, world, world.x().value(), world.y().type(),
            ComponentBuilders.blockNbt().nbtPath("p").absoluteWorldPos(-3, 4, 2).build()
                .relativeWorldPos(-1, 0, 1).pos()));
        var nbt = ComponentBuilders.entityNbt().selector("@r").nbtPath("a").build().nbtPath("b").interpret(true);
        record("nbt", json.serialize(nbt.selector("@e")));
        record("storage", json.serialize(ComponentBuilders.storageNbt().nbtPath("path").storage(storage)
            .build().storage(Key.of("abc", "def"))));
        record("mixed", json.serialize(json.deserialize(
            "{\"keybind\":\"k\",\"selector\":\"@a\",\"score\":{\"name\":1,\"objective\":\"x\",\"value\":22}}")));

        rejects("missing-name", () -> ComponentBuilders.score().build());
        rejects("missing-pos", () -> ComponentBuilders.blockNbt().nbtPath("path").build());
        rejects("missing-path", () -> ComponentBuilders.storageNbt().build());
        rejects("bad-score", () -> json.deserialize("{\"score\":{\"name\":\"X\"}}"));
        rejects("bad-key", () -> Key.of("Uppercase:path"));
        rejects("bad-coordinate", () -> json.deserialize("{\"nbt\":\"p\",\"block\":\"0 ^1 2\"}"));
        rejects("signed-wire", () -> json.deserialize("{\"nbt\":\"p\",\"block\":\"0 -1 2\"}"));
        rejects("no-context", () -> plain.serialize(nbt));
    }
}
