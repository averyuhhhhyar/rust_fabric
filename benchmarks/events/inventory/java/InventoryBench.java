package rustfabric.bench;

import java.net.URL;
import java.net.URLClassLoader;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.SplittableRandom;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents.EndTick;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.inventory.InventoryScreen;
import net.minecraft.world.item.ItemStack;
import rustfabric.bench.Meter.Variant;

/** Run the packaged Rust callbacks on identical, deterministic screen histories. */
public final class InventoryBench {
    private static final String ENTRY = "dev.rustfabric.hello_0world.HelloWorldClient";
    private static final int BATCH = 1024;

    private static URLClassLoader open(String jar) throws Exception {
        URL location = Path.of(jar).toRealPath().toUri().toURL();
        return new URLClassLoader(new URL[]{location}, InventoryBench.class.getClassLoader());
    }

    private static EndTick install(ClassLoader loader) throws Exception {
        Class<?> type = Class.forName(ENTRY, true, loader);
        if (type.getClassLoader() != loader) throw new AssertionError("Mod leaked onto classpath");
        var mod = (ClientModInitializer) type.getConstructor().newInstance();
        mod.onInitializeClient();
        return ClientTickEvents.END_CLIENT_TICK.detachForComparison();
    }

    /** The Java listener is a control. Its inventory work, like Rust's, occurs outside timing. */
    private static final class Direct implements EndTick {
        private boolean wasOpen;

        @Override public void onEndTick(Minecraft client) {
            boolean open = client.gui.screen() instanceof InventoryScreen;
            if (!wasOpen && open && client.player != null) {
                var inventory = client.player.getInventory();
                System.out.println("Player inventory:");
                for (int i = 0; i < inventory.getContainerSize(); ++i) {
                    var stack = inventory.getItem(i);
                    if (!stack.isEmpty()) {
                        System.out.println("Slot " + i + ": " + stack.getHoverName().getString()
                                + " x" + stack.getCount());
                    }
                }
            }
            wasOpen = open;
        }
    }

    private final Minecraft client = new Minecraft();
    private final Screen[] idle = new Screen[BATCH];
    private final Screen[] held = new Screen[BATCH];

    private InventoryBench() {
        var random = new SplittableRandom(26_04_01L);
        var other = new Screen();
        var inventory = new InventoryScreen();
        var resized = new InventoryScreen();
        for (int i = 0; i < BATCH; ++i) {
            idle[i] = random.nextInt(8) == 0 ? other : null;
            held[i] = random.nextInt(8) == 0 ? resized : inventory;
        }
    }

    // Exercise a real slot transfer before the held-screen test and again
    // afterwards. Timed iterations must never read or print a single item.
    private void checkEntry(EndTick tick) {
        Arrays.fill(ItemStack.calls, 0);
        client.gui.screen = null;
        tick.onEndTick(client);
        client.gui.screen = held[0];
        tick.onEndTick(client);
        tick.onEndTick(client);
        if (!Arrays.equals(ItemStack.calls, new int[]{2, 0, 1, 0, 0, 0, 1})) {
            throw new AssertionError("Unexpected inventory reads " + Arrays.toString(ItemStack.calls));
        }
        Arrays.fill(ItemStack.calls, 0);
    }

    private Variant variant(String name, EndTick tick, Screen[] trace) {
        return new Variant(name, count -> {
            int start = client.gui.reads;
            for (int i = 0; i < count; ++i) {
                client.gui.screen = trace[i];
                tick.onEndTick(client);
            }
            int observed = client.gui.reads - start;
            if (observed != count || ItemStack.calls[0] != 0) {
                throw new AssertionError("Expected one screen read and zero inventory reads per tick");
            }
            return observed;
        });
    }

    private void compare(EndTick baseline, EndTick filtered) throws Throwable {
        var direct = new Direct();
        Meter.compare("inventory/idle", BATCH,
                variant("unfiltered", baseline, idle), variant("filtered", filtered, idle),
                variant("java", direct, idle));
        checkEntry(baseline);
        checkEntry(filtered);
        checkEntry(direct);
        Meter.compare("inventory/held", BATCH,
                variant("unfiltered", baseline, held), variant("filtered", filtered, held),
                variant("java", direct, held));
        checkEntry(baseline);
        checkEntry(filtered);
        checkEntry(direct);
    }

    public static void main(String[] args) throws Throwable {
        try (var baseline = open(args[0]); var filtered = open(args[1])) {
            new InventoryBench().compare(install(baseline), install(filtered));
        }
    }
}
