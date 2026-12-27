// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.blocks;

import com.google.gson.Gson;
import com.sk89q.jnbt.CompoundTag;
import com.sk89q.jnbt.ListTag;
import com.sk89q.jnbt.StringTag;
import com.sk89q.jnbt.Tag;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.internal.Constants;
import com.sk89q.worldedit.world.block.BlockState;
import java.util.Arrays;
import java.util.HashMap;
import java.util.Map;

@Deprecated
public class SignBlock extends LegacyBaseBlockWrapper {
    private static final Gson JSON = new Gson();
    private static final String EMPTY = "{\"text\":\"\"}";
    private String[] text;

    public SignBlock(BlockState state, String[] lines) {
        super(state);
        text = lines == null ? blanks() : lines;
        // Legacy callers observe both the JSON conversion in place and any later array changes.
        if (lines != null) {
            for (int i = 0; i < lines.length; i++) {
                String line = lines[i];
                lines[i] = line.isEmpty() ? EMPTY : "{\"text\":" + JSON.toJson(line) + "}";
            }
        }
    }

    private static String[] blanks() { return new String[] { EMPTY, EMPTY, EMPTY, EMPTY }; }

    private static boolean legacy() {
        return WorldEdit.getInstance().getPlatformManager().queryCapability(Capability.WORLD_EDITING)
            .getDataVersion() < Constants.DATA_VERSION_MC_1_20;
    }

    public String[] getText() { return text; }

    public void setText(String[] lines) {
        if (lines == null) throw new IllegalArgumentException("Can't set null text for a sign");
        text = lines;
    }

    @Override @Deprecated public boolean hasNbtData() { return true; }
    @Override public String getNbtId() { return "minecraft:sign"; }

    @Override
    @Deprecated
    public CompoundTag getNbtData() {
        if (legacy()) {
            var tags = new HashMap<String, Tag<?, ?>>();
            for (int i = 0; i < 4; i++) tags.put("Text" + (i + 1), new StringTag(text[i]));
            return new CompoundTag(tags);
        }
        var messages = new ListTag<>(StringTag.class, Arrays.stream(text).map(StringTag::new).toList());
        return new CompoundTag(Map.of("front_text", new CompoundTag(Map.of("messages", messages))));
    }

    @Override
    @Deprecated
    public void setNbtData(CompoundTag data) {
        if (data == null) return;
        text = blanks();
        requireType(data);
        var fields = data.getValue();
        if (legacy()) {
            for (int i = 0; i < text.length; i++) {
                if (fields.get("Text" + (i + 1)) instanceof StringTag line) text[i] = line.getValue();
            }
        } else {
            var front = (CompoundTag) fields.get("front_text");
            ListTag<?, ?> messages = front.getListTag("messages");
            int i = 0;
            for (Tag<?, ?> entry : messages.getValue()) text[i++] = ((StringTag) entry).getValue();
        }
    }
}
