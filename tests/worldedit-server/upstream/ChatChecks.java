// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import com.sk89q.worldedit.util.formatting.text.serializer.gson.GsonComponentSerializer;
import java.util.EnumSet;
import java.util.List;

public final class ChatChecks {
    private ChatChecks() {}

    private static void result(String label, Object value) {
        System.out.println("RF_RESULT " + label + " " + value);
    }

    public static void main(String[] args) {
        var codec = GsonComponentSerializer.INSTANCE;
        var blank = TextComponent.empty();
        result("empty", blank.isEmpty() + " " + TextComponent.of("").isEmpty() + " "
            + (blank == TextComponent.empty()) + " " + (blank == TextComponent.of(""))
            + " " + (blank == TextComponent.of("", Style.empty())));
        result("space", TextComponent.space().content().codePointAt(0) + " "
            + TextComponent.newline().content().codePointAt(0) + " "
            + (TextComponent.space() == TextComponent.space()) + " "
            + (TextComponent.newline() == TextComponent.newline())
            + " " + (TextComponent.space() == TextComponent.of(" "))
            + " " + (TextComponent.newline() == TextComponent.of("\n")));
        result("styled-empty", TextComponent.of("", TextColor.GREEN).isEmpty() + " "
            + TextComponent.class.cast(blank.append(TextComponent.space())).isEmpty());
        Component base = TextComponent.of("help");
        var click = ClickEvent.runCommand("/help");
        var hover = HoverEvent.showText(TextComponent.of("Read more"));
        var hint = base.decoration(TextDecoration.ITALIC, true).colorIfAbsent(TextColor.GOLD)
            .clickEvent(click).hoverEvent(hover).insertion("/help ");
        result("command", codec.serialize(hint));
        result("events", hint.clickEvent().value() + " " + hint.hoverEvent().action()
            + " " + hint.insertion() + " " + hint.hasStyling() + " " + base.hasStyling());
        result("retained", hint.colorIfAbsent(TextColor.RED).color()
            + " " + (hint.colorIfAbsent(TextColor.RED) == hint) + " " + hint.hasDecoration(TextDecoration.ITALIC));
        var clear = hint.decoration(TextDecoration.BOLD, TextDecoration.State.FALSE)
            .hoverEvent(null).clickEvent(null).insertion(null);
        result("cleared", codec.serialize(clear));
        result("decorations", clear.decorations() + " " + clear.decoration(TextDecoration.BOLD)
            + " " + clear.decorations(EnumSet.of(TextDecoration.UNDERLINED)));
        result("append", codec.serialize(base.append(TextComponent.space()).append(hint)
            .append(TextComponent.newline()).append(blank)));
        result("unchanged", codec.serialize(base));
        result("builder", codec.serialize(hint.style(Style.builder().color(TextColor.RED))));
        result("edit", codec.serialize(base.color(TextColor.GREEN).style(b -> b.decoration(TextDecoration.BOLD, true))));
        for (var text : List.of(TextComponent.of(true), TextComponent.of('A'), TextComponent.of(Long.MAX_VALUE),
            TextComponent.of(Float.MIN_NORMAL), TextComponent.of(-0d))) {
            result("number", text.content());
        }
        var tr = TranslatableComponent.of("count", TextColor.GRAY, List.of(TextComponent.of(7)));
        result("translation", codec.serialize(tr));
        Component nested = codec.deserialize("""
            {"text":"outer","color":"gold","italic":true,"extra":[
              {"translate":"message","color":"gray","italic":false,"with":[
                {"text":"inner","color":"red","bold":true,
                 "click_event":{"action":"suggest_command","command":"/help "}}
              ]}
            ]}
            """);
        var message = (TranslatableComponent) nested.children().getFirst();
        var argument = (TextComponent) message.args().getFirst();
        assert nested.color() == TextColor.GOLD && nested.hasDecoration(TextDecoration.ITALIC);
        assert message.color() == TextColor.GRAY;
        assert message.decoration(TextDecoration.ITALIC) == TextDecoration.State.FALSE;
        assert argument.color() == TextColor.RED && argument.hasDecoration(TextDecoration.BOLD);
        result("nested-style", message.key() + " " + argument.content() + " " + argument.clickEvent().value());
        result("nested-json", codec.serialize(nested));
    }
}
