package dev.rustfabric.worldedit;

import com.google.gson.JsonElement;
import com.mojang.serialization.JsonOps;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.TreeMap;
import net.minecraft.core.RegistryAccess;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.Style;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemStack;

/** Serialize on the owning game thread. Do not retain mutable player state across ticks. */
final class Observations {
    private Observations() {}

    static Feedback.Message message(RegistryAccess registries, Component content, boolean overlay) {
        var ops = registries.createSerializationContext(JsonOps.INSTANCE);
        var spans = new ArrayList<Feedback.Run>();
        content.visit((style, text) -> {
            if (!text.isEmpty()) {
                spans.add(new Feedback.Run(text, Style.Serializer.CODEC.encodeStart(ops, style).getOrThrow()));
            }
            return Optional.empty();
        }, true, Style.EMPTY);
        return new Feedback.Message(content.getString(), overlay, List.copyOf(spans));
    }

    static Map<Integer, JsonElement> items(Player player) {
        var items = new TreeMap<Integer, JsonElement>();
        var ops = player.registryAccess().createSerializationContext(JsonOps.INSTANCE);
        var inventory = player.getInventory();
        for (int i = 0; i < inventory.getContainerSize(); i++) {
            var stack = inventory.getItem(i);
            if (!stack.isEmpty()) items.put(i, ItemStack.CODEC.encodeStart(ops, stack).getOrThrow());
        }
        return items;
    }
}
