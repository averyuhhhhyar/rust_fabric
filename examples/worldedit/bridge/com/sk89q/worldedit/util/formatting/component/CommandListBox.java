// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.component;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import java.util.ArrayList;
import java.util.List;

public class CommandListBox extends PaginationBox {
    private record Entry(String alias, Component description, String insertion) {}

    private final List<Entry> entries = new ArrayList<>();
    private final String helpCommand;
    private boolean hideHelp;

    public CommandListBox(String title, String pageCommand, String helpCommand) {
        super(title, pageCommand);
        this.helpCommand = helpCommand;
    }

    public void appendCommand(String alias, Component description) {
        appendCommand(alias, description, null);
    }

    @Deprecated
    public void appendCommand(String alias, String description, String insertion) {
        appendCommand(alias, TextComponent.of(description), insertion);
    }

    public void appendCommand(String alias, Component description, String insertion) {
        entries.add(new Entry(alias, description, insertion));
    }

    public boolean isHidingHelp() { return hideHelp; }
    public void setHidingHelp(boolean hidden) { hideHelp = hidden; }

    @Override public int getComponentsSize() { return entries.size(); }

    @Override public Component getComponent(int number) {
        var entry = entries.get(number);
        var line = new TextComponentProducer();
        if (!hideHelp) {
            line.append(SubtleFormat.wrap("? ")
                .clickEvent(ClickEvent.runCommand(helpCommand + " " + entry.insertion()))
                .hoverEvent(HoverEvent.showText(TextComponent.of("Additional Help"))));
        }
        var alias = TextComponent.of(entry.alias(), TextColor.GOLD);
        if (entry.insertion() != null) {
            alias = alias.clickEvent(ClickEvent.suggestCommand(entry.insertion()))
                .hoverEvent(HoverEvent.showText(TextComponent.of("Click to select")));
        }
        return line.append(alias).append(": ").append(entry.description()).create();
    }
}
