// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.extent.clipboard.io.legacycompat;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.google.gson.JsonSyntaxException;
import com.sk89q.worldedit.internal.util.DeprecationUtil;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.block.BaseBlock;
import java.util.LinkedHashMap;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinStringTag;

public class SignCompatibilityHandler implements NBTCompatibilityHandler {
    @Override public BaseBlock updateNbt(BaseBlock block) {
        if (!DeprecationUtil.isSign(block.getBlockType())) return block;
        var input = block.getNbt();
        if (input == null) return block;
        var lines = new LinkedHashMap<>(input.value());
        for (int i = 1; i <= 4; i++) {
            String key = "Text" + i;
            if (!(lines.get(key) instanceof LinStringTag line)) continue;
            String text = line.value();
            if (text.startsWith("{")) {
                try {
                    if (JsonParser.parseString(text).isJsonObject()) continue;
                } catch (JsonSyntaxException invalid) {
                    // Malformed JSON is plain text, including the opening brace.
                }
            }
            var literal = new JsonObject();
            literal.addProperty("text", text);
            lines.put(key, LinStringTag.of(literal.toString()));
        }
        return block.toBaseBlock(LazyReference.computed(LinCompoundTag.of(lines)));
    }
}
