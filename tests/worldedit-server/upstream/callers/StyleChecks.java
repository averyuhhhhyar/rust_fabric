// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.util.formatting.text.Component;
import com.sk89q.worldedit.util.formatting.text.serializer.ComponentSerializer;
import com.sk89q.worldedit.util.formatting.text.serializer.gson.GsonComponentSerializer;

public final class StyleChecks {
    private StyleChecks() {}

    public static void main(String[] args) {
        ComponentSerializer<Component, Component, String> codec = GsonComponentSerializer.INSTANCE;
        // These cases cover processing omitted by the two original tests.
        String[] cases = {
            "{\"text\":\"plain\"}",
            "{\"text\":\"mixed\",\"color\":\"#FFEEDD\",\"bold\":true,\"italic\":false,\"insertion\":\"a\\\"b\"}",
            "{\"text\":\"colored\",\"color\":\"gold\",\"underlined\":true}",
            "{\"text\":\"override\",\"color\":\"bold\",\"bold\":false}",
            "{\"text\":\"left\",\"click_event\":{\"action\":\"open_url\",\"url\":\"https://example.org/\"}}",
            "{\"text\":\"right\",\"click_event\":{\"action\":\"run_command\",\"command\":\"/help\"}}",
            "{\"text\":\"tab\",\"click_event\":{\"action\":\"suggest_command\",\"command\":\"/help\"}}",
            "{\"text\":\"next\",\"click_event\":{\"action\":\"change_page\",\"page\":14}}",
            "{\"text\":\"copy\",\"click_event\":{\"action\":\"copy_to_clipboard\",\"value\":\"value\"}}",
            "{\"text\":\"old\",\"clickEvent\":{\"action\":\"open_url\",\"value\":\"https://example.org/\"}}",
            "{\"text\":\"hover\",\"hover_event\":{\"action\":\"show_text\",\"value\":{\"text\":\"tip\",\"color\":\"aqua\"}}}",
            "{\"text\":\"item\",\"hover_event\":{\"action\":\"show_item\",\"value\":{\"text\":\"stone\"}}}",
            "{\"text\":\"entity\",\"hover_event\":{\"action\":\"show_entity\",\"value\":{\"text\":\"sheep\"}}}",
            "{\"text\":\"bare\",\"click_event\":{},\"hover_event\":{}}",
            "{\"text\":\"missing\",\"click_event\":{\"action\":\"run_command\"}}",
            "{\"text\":\"invalid\",\"click_event\":{\"action\":\"change_page\",\"page\":\"x\"}}"
        };
        for (int i = 0; i < cases.length; i++) {
            String result;
            try {
                result = codec.serialize(codec.deserialize(cases[i]));
            } catch (IllegalArgumentException ex) {
                result = ex.getClass().getSimpleName() + " " + ex.getMessage();
            }
            System.out.println("RF_RESULT " + i + " " + result);
        }
    }
}
