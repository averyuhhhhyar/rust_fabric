// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package com.sk89q.worldedit.util.formatting.component;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.formatting.text.event.ClickEvent;
import com.sk89q.worldedit.util.formatting.text.event.HoverEvent;
import com.sk89q.worldedit.util.formatting.text.format.TextColor;
import dev.rustfabric.worldedit.ChatLayout;
import java.util.List;

public abstract class PaginationBox extends MessageBox {
    private String command;
    private int rows = 8;
    private int currentPage = -1;

    protected PaginationBox(String title) { this(title, null); }

    protected PaginationBox(String title, String command) {
        super(title, new TextComponentProducer());
        if (command != null && !command.contains("%page%")) {
            throw new IllegalArgumentException("pageCommand must contain %page% if provided.");
        }
        this.command = command;
    }

    public abstract Component getComponent(int number);
    public abstract int getComponentsSize();
    public void setComponentsPerPage(int count) { rows = count; }
    protected final int getCurrentPage() { return currentPage; }

    public void formatForConsole() {
        command = null;
        rows = 20;
    }

    public Component create(int page) throws InvalidComponentException {
        if (page == 1 && getComponentsSize() == 0) {
            return getContents().reset().append("No results found.").create();
        }
        int pages = ChatLayout.pages(page, getComponentsSize(), rows);
        if (pages < 1) {
            throw new InvalidComponentException(TranslatableComponent.of("worldedit.error.invalid-page"));
        }
        currentPage = page;
        // Subclasses can observe currentPage and change their available rows.
        int[] links = new int[3];
        int end = ChatLayout.window(page, pages, rows, getComponentsSize(), links);
        for (int index = links[0]; index < end; index++) {
            if (index != links[0]) getContents().newline();
            getContents().append(getComponent(index));
        }
        if (pages > 1) getContents().newline().append(centerAndBorder(footer(page, pages, links)));
        return super.create();
    }

    private TextComponent footer(int page, int pages, int[] links) {
        var summary = TextComponent.builder("Page ", TextColor.YELLOW)
            .append(TextComponent.of(page, TextColor.GOLD)).append(" of ")
            .append(TextComponent.of(pages, TextColor.GOLD)).build();
        if (command == null) return summary;
        var navigation = TextComponent.builder();
        if (links[1] != 0) navigation.append(link("<<< ", links[1]));
        navigation.append(summary);
        if (links[2] != 0) navigation.append(link(" >>>", links[2]));
        return navigation.build();
    }

    private TextComponent link(String text, int page) {
        return TextComponent.of(text, TextColor.GOLD)
            .clickEvent(ClickEvent.runCommand(command.replace("%page%", Integer.toString(page))))
            .hoverEvent(HoverEvent.showText(TextComponent.of("Click to navigate")));
    }

    @Override public TextComponent create() {
        throw new IllegalStateException("Pagination components must be created with a page");
    }

    public static PaginationBox fromStrings(String header, String command, List<String> lines) {
        return fromComponents(header, command, lines.stream().<Component>map(TextComponent::of).toList());
    }

    public static PaginationBox fromComponents(String header, String command, List<Component> lines) {
        return new PaginationBox(header, command) {
            @Override public Component getComponent(int number) { return lines.get(number); }
            @Override public int getComponentsSize() { return lines.size(); }
        };
    }
}
