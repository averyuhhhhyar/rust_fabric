// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.util.formatting.component.TextComponentProducer;
import com.sk89q.worldedit.util.formatting.component.TextUtils;
import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.ComponentBuilders;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.Style;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import com.sk89q.worldedit.util.formatting.text.format.TextDecoration;
import com.sk89q.worldedit.util.formatting.text.renderer.TranslatableComponentRenderer;
import com.sk89q.worldedit.util.formatting.text.serializer.gson.GsonComponentSerializer;
import java.text.MessageFormat;
import java.util.List;
import java.util.Locale;
import java.util.Set;

public final class BuilderChecks {
    private BuilderChecks() {}

    private static final class CopyStyle extends Style.Builder {
        CopyStyle(Component original) { super(original); }
    }

    private static void result(String label, Object value) {
        System.out.println("RF_RESULT " + label + " " + (value instanceof Component c
            ? GsonComponentSerializer.INSTANCE.serialize(c) : value));
    }

    private static void attempt(String label, Runnable action) {
        try {
            action.run();
            result(label, "ok");
        } catch (RuntimeException failure) {
            result(label, failure.getClass().getSimpleName() + ": " + failure.getMessage());
        }
    }

    public static void main(String[] args) {
        var child = TextComponent.of("child", TextColor.GOLD, TextDecoration.UNDERLINED);
        var builder = TextComponent.builder("root", TextColor.RED)
            .append(child).append(" ", style -> style.insertion("/help")).append(ComponentBuilders.text(2));
        var first = builder.build();
        result("snapshot", first);
        result("second", builder.content("later").append("!").resetStyle().build());
        result("original", first);
        result("copy", first.toBuilder().colorIfAbsent(TextColor.GREEN).build());
        result("join", TextComponent.join(TextComponent.space(), first, child));
        result("empty", TextComponent.builder().build());
        attempt("key", () -> TranslatableComponent.builder().build());
        attempt("cycle", () -> child.detectCycle(first));
        result("contains", first.contains(child) + " " + child.contains(child) + " "
            + first.contains(child.toBuilder().build()));
        var mapped = first.toBuilder().mapChildren(value ->
            value instanceof TextComponent text ? text.content("C" + text.content()) : value).build();
        result("map", mapped);
        result("deep", TextComponent.builder("start").append(first)
            .mapChildrenDeep(value -> value instanceof TextComponent text
                ? text.content("D" + text.content()) : value)
            .applyDeep(b -> b.decoration(TextDecoration.BOLD, true)).build());
        var nested = TextComponent.make("parent", b -> b.append("leaf")
            .clickEvent(ClickEvent.suggestCommand("/msg")).hoverEvent(HoverEvent.showText(child)));
        var style = Style.builder().color(TextColor.RED).insertion("one")
            .decoration(TextDecoration.ITALIC, true).merge(nested.style()).build();
        var source = child.insertion("two").decoration(TextDecoration.ITALIC, false);
        for (var strategy : Style.Merge.Strategy.values()) {
            result("merge-" + strategy, first.style(style.merge(source.style(), strategy)));
            result("edit-" + strategy, first.style(style).style(b -> b.color(TextColor.BLUE), strategy));
        }
        result("select", nested.mergeStyle(source, Style.Merge.colorAndDecorations()));
        result("styles", builder.mergeStyle(nested, Set.of(Style.Merge.EVENTS))
            .mergeStyle(source, Set.of(Style.Merge.COLOR))
            .decorations(Set.of(TextDecoration.ITALIC), false).build());
        var argument = ComponentBuilders.text("arg").color(TextColor.AQUA);
        var number = ComponentBuilders.translatable("number").args(argument);
        var tr = TranslatableComponent.builder("pair").args(number, argument).color(TextColor.YELLOW)
            .append("done").build();
        argument.content("changed");
        result("args", tr);
        result("replace", tr.toBuilder().key("one").args(child).build());
        result("make", TranslatableComponent.make("one", List.of(child), b -> b.append(first)));
        result("decoration", TranslatableComponent.of("q", TextColor.RED, Set.of(TextDecoration.BOLD), child));
        var renderer = TranslatableComponentRenderer.<Locale>from((locale, key) -> switch (key) {
            case "number" -> new MessageFormat("No. {0}", locale);
            case "pair" -> new MessageFormat("{1}, {0} and {1}!", locale);
            case "plain" -> new MessageFormat("bonjour", locale);
            default -> null;
        });
        result("translated", renderer.render(tr, Locale.ENGLISH));
        result("plain", renderer.render(TranslatableComponent.of("plain"), Locale.FRENCH));
        result("missing", renderer.render(tr.key("unknown"), Locale.ROOT));
        result("hover", renderer.render(nested.hoverEvent(HoverEvent.showText(tr)), Locale.ROOT));
        var producer = new TextComponentProducer().append("see ").append(child).newline();
        producer.getBuilder().color(TextColor.GREEN);
        var previous = producer.create();
        result("producer", previous);
        result("reset", producer.reset().append("new").create());
        result("join-output", TextUtils.join(List.of(previous, producer.create()), TextComponent.space()));
        result("locale", TextUtils.getLocaleByMinecraftTag("fr_fr") + " "
            + TextUtils.getLocaleByMinecraftTag(null));
        result("empty-child", TextComponent.builder().append(TextComponent.empty()).build());
        result("single", TextComponent.join(TextComponent.space(), child));
        result("parents", tr.contains(tr.args().getFirst()) + " "
            + nested.contains(nested.hoverEvent().value()));
        result("fresh-style", TextComponent.of(3L, TextColor.GRAY, TextDecoration.BOLD)
            .style(b -> b.decoration(TextDecoration.ITALIC, true)));
        result("numeric", TextComponent.of(-3.5d, Style.of(TextDecoration.BOLD)));
        var invalid = TextComponent.of("goto").clickEvent(ClickEvent.openUrl("bad address"));
        result("event-merge", invalid.mergeStyle(nested, Set.of(Style.Merge.EVENTS)).toBuilder().build());
        result("hover-raw", renderer.render(invalid.hoverEvent(HoverEvent.showText(tr)), Locale.ROOT));
        result("hover-child", renderer.render(tr.append(invalid), Locale.ROOT));
        result("hover-argument", renderer.render(tr.args(child, invalid), Locale.ROOT));
        var item = renderer.render(child.hoverEvent(HoverEvent.showItem(tr)), Locale.ROOT);
        attempt("item", () -> GsonComponentSerializer.INSTANCE.serialize(item));
        var entity = renderer.render(child.hoverEvent(HoverEvent.showEntity(tr)), Locale.ROOT);
        attempt("entity", () -> GsonComponentSerializer.INSTANCE.serialize(entity));
        result("locale-case", TranslatableComponentRenderer.<Locale>from((locale, key) ->
            new MessageFormat(locale.toLanguageTag(), locale))
            .render(TranslatableComponent.of("language"), Locale.JAPAN));
        result("literal-empty", TextComponent.empty() == TextComponent.builder().build());
        var seen = new java.util.ArrayList<String>();
        var trace = TranslatableComponentRenderer.<Locale>from((locale, key) -> {
            seen.add(key);
            return new MessageFormat(key.equals("root") ? "{1}, {0}, {1}" : key, locale);
        });
        var repeated = TranslatableComponent.of("root", TranslatableComponent.of("a"),
            TranslatableComponent.of("b"), TranslatableComponent.of("unused"));
        result("repeat", trace.render(repeated, Locale.ENGLISH));
        result("lookups", seen);
        result("unknown-hover", renderer.render(tr.key("unknown").hoverEvent(
            HoverEvent.showText(TranslatableComponent.of("plain"))), Locale.ENGLISH));
        result("duplicate-content", renderer.render(tr.args(TextComponent.of("!"), TextComponent.of("!")
            .clickEvent(ClickEvent.openUrl("not a url"))), Locale.ROOT));
        result("unmapped-events", invalid.style(invalid.style().merge(style, Style.Merge.Strategy.IF_ABSENT_ON_TARGET)));
        result("styled-string", TextComponent.builder().append("x", TextColor.RED, TextDecoration.BOLD)
            .append("-", TextColor.GREEN).append("y", b -> b.hoverEvent(HoverEvent.showText(child))).build());
        result("deep-copy", TextComponent.builder().append(first).applyDeep(b -> b.colorIfAbsent(TextColor.GRAY))
            .build().children().getFirst());
        result("unknown-child", renderer.render(tr.key("unknown").append(TranslatableComponent.of("plain")), Locale.ENGLISH));
        result("malformed", TextUtils.getLocaleByMinecraftTag("-invalid!") + "/"
            + TextUtils.getLocaleByMinecraftTag("zh_hans_cn") + "/" + TextUtils.getLocaleByMinecraftTag("en_$$"));
        var unicode = TextComponent.of("\uD83D\uDE3A", TextColor.AQUA).insertion("shift-click")
            .clickEvent(ClickEvent.suggestCommand("/msg "));
        result("unicode", renderer.render(tr.args(unicode, child)
            .hoverEvent(HoverEvent.showText(TranslatableComponent.of("number", unicode))), Locale.ROOT));
        result("protected-copy", TextComponent.of("copy", new CopyStyle(nested).build()));
        result("empty-args", renderer.render(tr.args(TextComponent.empty(), child), Locale.ROOT));
        result("same-text", renderer.render(tr.args(
            TextComponent.empty().clickEvent(ClickEvent.openUrl("invalid one")),
            TextComponent.empty().clickEvent(ClickEvent.openUrl("invalid two"))), Locale.ROOT));
        result("object-text", renderer.render(tr.args(TextComponent.empty(), TextComponent.of("\uFFFC")), Locale.ROOT));
        result("applied", TextComponent.builder().apply(b -> b.append(child)).build());
    }
}
