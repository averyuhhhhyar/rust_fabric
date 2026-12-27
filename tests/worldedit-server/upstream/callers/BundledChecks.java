package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.util.SideEffectSet;
import com.sk89q.worldedit.util.formatting.text.TextComponent;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.io.ResourceLoader;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.registry.BlockMaterial;
import com.sk89q.worldedit.world.registry.BundledBlockData;
import com.sk89q.worldedit.world.registry.BundledItemData;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import com.sk89q.worldedit.world.registry.ItemMaterial;
import com.sk89q.worldedit.world.registry.PassthroughBlockMaterial;
import com.sk89q.worldedit.world.registry.PassthroughItemMaterial;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/** Exercise the public data singletons and their registry views with a plugin-provided table. */
@SuppressWarnings({"deprecation", "removal"})
public final class BundledChecks implements ResourceLoader {
    private final List<String> requests = new ArrayList<>();

    @Override public Path getLocalResource(String name) { return Path.of(name); }

    @Override
    public URL getResource(Class<?> owner, String name) throws IOException {
        assert owner == BundledRegistries.class;
        requests.add(name);
        String data = switch (name) {
            case "blocks.json" -> """
                [
                  {"id":"minecraft:test","localizedName":"discard"},
                  {"id":"minecraft:test","localizedName":"猫","material":{
                    "isAir":true,"liquid":true,"fragileWhenPushed":true,"powerSource":true,
                    "unpushable":true,"replacedDuringPlacement":true,"isTranslucent":true,
                    "hasContainer":true,"lightValue":4,"hardness":1.25,"resistance":6,"slipperiness":0.5}},
                  {"id":"plugin:other","localizedName":"Other"},
                  {"id":"plugin:empty","localizedName":"Empty"}
                ]
                """;
            case "items.json" -> """
                [
                  {"id":"plugin:tool/test","localizedName":"Air","maxStackSize":4,"maxDamage":501},
                  {"id":"minecraft:test","localizedName":"Token","maxStackSize":16}
                ]
                """;
            default -> throw new AssertionError(name);
        };
        return Files.writeString(getLocalResource(name), data, StandardOpenOption.CREATE_NEW).toUri().toURL();
    }

    private Platform platform() {
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        return (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(),
            new Class<?>[]{Platform.class}, (self, method, args) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:bundled";
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL);
                case "getConfiguration" -> config;
                case "getResourceLoader" -> this;
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == args[0];
                default -> throw new AssertionError(method);
            });
    }

    private static void blocks(BundledRegistries registries) {
        var blocks = registries.getBlockRegistry();
        var table = BundledBlockData.getInstance();
        var entry = table.findById("test");
        assert table == BundledBlockData.getInstance();
        assert entry == table.findById("minecraft:test") && entry.localizedName.equals("猫");
        assert table.findById("Test") == null && table.findById("other") == null;
        assert new BundledBlockData.BlockEntry().localizedName == null;
        var type = new BlockType("minecraft:test");
        assert blocks.getName(type).equals("猫");
        entry.localizedName = "Changed";
        assert blocks.getName(type).equals("Changed");
        System.out.println("RF_RESULT block-name " + ((TextComponent) blocks.getRichName(type)).content());

        var raw = table.getMaterialById("test");
        assert raw == table.getMaterialById("minecraft:test");
        assert !table.getMaterialById("plugin:empty").equals(table.getMaterialById("plugin:other"));
        BlockMaterial wrapped = blocks.getMaterial(type);
        assert wrapped instanceof PassthroughBlockMaterial && wrapped != blocks.getMaterial(type);
        assert wrapped.isAir() && wrapped.isLiquid() && wrapped.isFragileWhenPushed() && wrapped.isPowerSource();
        assert wrapped.isUnpushable() && wrapped.isReplacedDuringPlacement() && wrapped.isTranslucent();
        assert wrapped.hasContainer() && !wrapped.isSolid() && !wrapped.isOpaque();
        System.out.println("RF_RESULT material " + wrapped.getLightValue() + " " + wrapped.getHardness()
            + " " + wrapped.getResistance() + " " + wrapped.getSlipperiness());

        var absent = new BlockType("plugin:not/there");
        assert blocks.getName(absent) == null && table.getMaterialById(absent.id()) == null;
        var fallback = blocks.getMaterial(absent);
        assert fallback.isFullCube() && fallback.isOpaque() && fallback.isSolid() && fallback.isTicksRandomly();
        assert fallback.isMovementBlocker() && fallback.isBurnable() && fallback.isToolRequired();
        assert !fallback.isAir() && !fallback.isLiquid() && !fallback.isTranslucent() && !fallback.hasContainer();
        System.out.println("RF_RESULT block-key " + ((TranslatableComponent) blocks.getRichName(absent)).key());
    }

    private static void items(BundledRegistries registries) {
        var items = registries.getItemRegistry();
        var table = BundledItemData.getInstance();
        assert table == BundledItemData.getInstance();
        assert table.findById("test") == table.findById("minecraft:test");
        assert table.findById("test").localizedName.equals("Token");
        assert new BundledItemData.ItemEntry().localizedName == null;
        var type = new ItemType("plugin:tool/test");
        assert items.getName(type).equals("tool/test");
        System.out.println("RF_RESULT item-key " + ((TranslatableComponent) items.getRichName(type)).key());
        table.findById(type.id()).localizedName = "Override";
        assert items.getName(type).equals("Override");
        System.out.println("RF_RESULT item-name " + ((TextComponent) items.getRichName(type)).content());
        var raw = table.getMaterialById(type.id());
        assert raw != table.getMaterialById(type.id()) && raw.equals(table.getMaterialById(type.id()));
        ItemMaterial wrapped = items.getMaterial(type);
        assert wrapped instanceof PassthroughItemMaterial && wrapped != items.getMaterial(type);
        assert wrapped.getMaxStackSize() == raw.maxStackSize() && wrapped.getMaxDamage() == raw.maxDamage();
        assert table.getMaterialById("missing") == null && items.getName(new ItemType("missing")) == null;
        assert items.getMaterial(new ItemType("missing")).maxStackSize() == 0;
        System.out.println("RF_RESULT stack " + wrapped.maxStackSize() + " " + wrapped.maxDamage());
    }

    public static void main(String[] args) {
        assert SideEffectSet.defaults().doesApplyAny();
        var api = WorldEdit.getInstance();
        var fixture = new BundledChecks();
        var platform = fixture.platform();
        api.getPlatformManager().register(platform);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            var registries = BundledRegistries.getInstance();
            assert fixture.requests.isEmpty();
            blocks(registries);
            assert fixture.requests.equals(List.of("blocks.json"));
            items(registries);
            assert fixture.requests.equals(List.of("blocks.json", "items.json"));
            System.out.println("RF_RESULT loaded " + fixture.requests);
        } finally {
            api.getPlatformManager().unregister(platform);
        }
    }
}
