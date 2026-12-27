// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.blocks.MobSpawnerBlock;
import com.sk89q.worldedit.blocks.SignBlock;
import com.sk89q.worldedit.blocks.SkullBlock;
import com.sk89q.worldedit.coremc.internal.CoreMcDataFixer;
import com.sk89q.worldedit.coremc.internal.CoreMcDataFixer.LegacyType;
import com.sk89q.worldedit.extension.factory.parser.DefaultBlockParser;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.extension.input.NoMatchException;
import com.sk89q.worldedit.extension.input.ParserContext;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.fabric.FabricAdapter;
import com.sk89q.worldedit.fabric.internal.FabricWorldEdit;
import com.sk89q.worldedit.internal.Constants;
import com.sk89q.worldedit.internal.block.BlockStateIdAccess;
import com.sk89q.worldedit.registry.state.DirectionalProperty;
import com.sk89q.worldedit.registry.state.EnumProperty;
import com.sk89q.worldedit.world.DataFixer;
import com.sk89q.worldedit.world.biome.BiomeCategories;
import com.sk89q.worldedit.world.biome.BiomeCategory;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BlockCategories;
import com.sk89q.worldedit.world.block.BlockCategory;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.generation.ConfiguredFeatureType;
import com.sk89q.worldedit.world.generation.StructureType;
import com.sk89q.worldedit.world.generation.TreeType;
import com.sk89q.worldedit.world.generation.WorldEditTreeTypes;
import com.sk89q.worldedit.world.item.ItemCategories;
import com.sk89q.worldedit.world.item.ItemCategory;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.item.ItemTypes;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.core.registries.Registries;
import net.minecraft.gametest.framework.GameTestHelper;
import net.minecraft.nbt.CompoundTag;
import net.minecraft.nbt.ListTag;
import net.minecraft.tags.BlockTags;
import net.minecraft.tags.ItemTags;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;

/** Use the server's actual state domains and tag contents, including data-pack additions. */
public final class RegistryTest {
    @GameTest
    public void legacyData(GameTestHelper test) {
        var fixer = new CoreMcDataFixer(FabricWorldEdit.getPlatform(), 1343);
        var level = new CompoundTag();
        var sections = new ListTag();
        var section = new CompoundTag();
        section.putByte("Y", (byte) -2);
        section.putByteArray("Blocks", new byte[] {0, 26});
        sections.add(section);
        level.putInt("xPos", -2);
        level.putInt("zPos", 11);
        level.put("Sections", sections);
        level.put("TileEntities", new ListTag());
        var chunk = new CompoundTag();
        chunk.put("Level", level);
        var fixed = fixer.convert(LegacyType.CHUNK, chunk, 1124);
        test.assertTrue(fixed == chunk, "Legacy converter replaced the chunk root");
        var bed = fixed.getCompoundOrEmpty("Level").getListOrEmpty("TileEntities").getCompoundOrEmpty(0);
        test.assertTrue(bed.getStringOr("id", "").equals("bed") && !bed.contains("color")
            && bed.getIntOr("x", 0) == -31 && bed.getIntOr("y", 0) == -32 && bed.getIntOr("z", 0) == 176,
            "WorldEdit bed upgrade at negative coordinates");
        var sign = new CompoundTag();
        sign.putString("id", "Sign");
        sign.putString("Text1", "raw");
        var oldSign = fixer.convert(LegacyType.BLOCK_ENTITY, sign, 100);
        test.assertTrue(oldSign.getStringOr("Text1", "").contains("raw") && oldSign.contains("Text4")
            && oldSign.getStringOr("id", "").equals("minecraft:sign"), "Registry-backed text upgrade");
        var pig = new CompoundTag();
        pig.putString("id", "Pig");
        var horse = new CompoundTag();
        horse.putString("id", "EntityHorse");
        pig.put("Riding", horse);
        var mount = fixer.convert(LegacyType.ENTITY, pig);
        test.assertTrue(mount == horse && !pig.contains("Riding")
            && mount.getListOrEmpty("Passengers").get(0) == pig
            && pig.getStringOr("id", "").equals("minecraft:pig"), "Legacy mounted entity root");
        var item = new CompoundTag();
        item.putShort("id", (short) 1);
        var updated = fixer.convert(LegacyType.ITEM_INSTANCE.getDFUType(), item, -1);
        test.assertTrue(updated.getStringOr("id", "").equals("minecraft:stone"), "Legacy numerical item");
        test.assertTrue(fixer.convert(LegacyType.ITEM_INSTANCE, item, 1343) == item, "No-op data version");
        test.succeed();
    }

    @GameTest
    @SuppressWarnings("deprecation")
    public void legacyPayloads(GameTestHelper test) throws InputParseException {
        var parser = new DefaultBlockParser(WorldEdit.getInstance());
        var context = new ParserContext();
        context.setRestricted(false);
        var sign = (SignBlock) parser.parseFromInput("oak_sign|one||three|four|ignored", context);
        test.assertTrue(BlockCategories.SIGNS.contains(sign) && sign.getText().length == 4, "Sign category");
        test.assertTrue(sign.getText()[1].equals("{\"text\":\"\"}"), "Empty sign line");
        var front = (com.sk89q.jnbt.CompoundTag) sign.getNbtData().getValue().get("front_text");
        var messages = front.getListTag("messages");
        test.assertTrue(messages.getString(2).equals("{\"text\":\"three\"}"), "Sign messages");
        test.assertTrue(messages.getValue().size() == 4, "Extra sign line retained");
        var skull = (SkullBlock) parser.parseFromInput("player_head;First Last", context);
        test.assertTrue(skull.getOwner().equals("First_Last") && skull.getNbtData().containsKey("SkullOwner"),
            "Skull owner");
        test.assertTrue(parser.parseFromInput("spawner", context) instanceof MobSpawnerBlock defaults
            && defaults.getMobType().equals("minecraft:pig"), "Default spawner");
        test.assertTrue(parser.parseFromInput("spawner|ZOMBIE", context) instanceof MobSpawnerBlock explicit
            && explicit.getMobType().equals("minecraft:zombie"), "Named spawner");
        try {
            parser.parseFromInput("spawner|rustfabric:missing", context);
            test.fail("Unknown entity accepted");
        } catch (NoMatchException expected) {
            // Invalid IDs must not select the default spawner.
        }
        test.assertTrue(!(parser.parseFromInput("player_head{foo:1}", context) instanceof SkullBlock),
            "Explicit NBT replaced");
        context.setTryLegacy(false);
        test.assertTrue(!(parser.parseFromInput("spawner|pig", context) instanceof MobSpawnerBlock),
            "Legacy payload applied when disabled");
        test.succeed();
    }

    @GameTest
    public void fabricRegistries(GameTestHelper test) {
        var manager = WorldEdit.getInstance().getPlatformManager();
        var platform = FabricWorldEdit.getPlatform();
        var server = test.getLevel().getServer();
        test.assertTrue(manager.isInitialized() && platform.isHookingEvents(), "Platform not ready");
        test.assertTrue(manager.queryCapability(Capability.GAME_HOOKS) == platform, "Selected hooks");
        test.assertTrue("Fabric-Rust".equals(platform.getPlatformName()), "Incorrect port attribution");
        test.assertTrue("enginehub:fabric".equals(platform.id()), "Unexpected Fabric platform ID");
        test.assertTrue(manager.getConfiguration() == platform.getConfiguration(), "Selected configuration");
        test.assertTrue(platform.serverRegistryAccess() == server.registryAccess(), "Wrong server registry");
        var adapter = FabricAdapter.get();
        test.assertTrue(BlockTypes.DETECTOR_RAIL == adapter.fromNativeBlock(Blocks.DETECTOR_RAIL), "Block alias");
        test.assertTrue(BlockTypes.DETECTOR_RAIL.getItemType() == ItemTypes.DETECTOR_RAIL, "Matching item");
        test.assertTrue(BlockTypes.DETECTOR_RAIL.getPropertyMap().get("shape") instanceof EnumProperty shape
            && Set.copyOf(shape.values()).equals(Set.of("north_south", "east_west", "ascending_north",
                "ascending_south", "ascending_east", "ascending_west")), "Detector rail domain");
        test.assertTrue(BlockTypes.CHEST.getPropertyMap().get("facing") instanceof DirectionalProperty, "Typed facing");

        for (var block : List.of(Blocks.DETECTOR_RAIL, Blocks.CHEST, Blocks.OAK_LOG, Blocks.STONE)) {
            var type = adapter.fromNativeBlock(block);
            test.assertTrue(adapter.toNativeBlockState(type.getDefaultState()) == block.defaultBlockState(),
                "Non-default state for " + type);
            test.assertTrue(BlockStateIdAccess.getBlockStateId(type.getFuzzyMatcher()) == -1,
                "Fuzzy state assigned an exact id");
            var actual = block.getStateDefinition().getPossibleStates();
            test.assertTrue(type.getAllStates().size() == actual.size(), "State count for " + type);
            for (var state : actual) {
                var canonical = adapter.fromNativeBlockState(state);
                int id = Block.getId(state);
                test.assertTrue(BlockStateIdAccess.getBlockStateId(canonical) == id, "Forward state id");
                test.assertTrue(BlockStateIdAccess.getBlockStateById(id) == canonical, "Reverse state id");
                test.assertTrue(platform.getTransmogrifier().transmogToMinecraft(canonical) == state,
                    "Failed state conversion at " + id);
            }
        }
        test.assertTrue(BlockStateIdAccess.getBlockStateById(Integer.MAX_VALUE) == null, "Invalid id became air");

        var logs = new HashSet<BlockType>();
        var items = new HashSet<ItemType>();
        var access = server.registryAccess();
        access.lookupOrThrow(Registries.BLOCK).get(BlockTags.LOGS).orElseThrow()
            .forEach(entry -> logs.add(adapter.fromNativeBlock(entry.value())));
        access.lookupOrThrow(Registries.ITEM).get(ItemTags.LOGS).orElseThrow()
            .forEach(entry -> items.add(adapter.fromNativeItem(entry.value())));
        test.assertTrue(BlockCategory.REGISTRY.get("logs").getAll().equals(logs), "Server block tag");
        test.assertTrue(ItemCategory.REGISTRY.get("minecraft:logs").getAll().equals(items), "Server item tag");

        test.assertTrue(BlockCategories.LOGS == BlockCategory.REGISTRY.get("logs"), "Block category identity");
        test.assertTrue(ItemCategories.LOGS == ItemCategory.REGISTRY.get("logs"), "Item category identity");

        test.assertTrue(BiomeCategories.IS_OVERWORLD == BiomeCategory.REGISTRY.get("is_overworld")
            && BiomeCategories.IS_OVERWORLD.contains(BiomeType.REGISTRY.get("plains")), "Live biome category");
        var biomes = access.lookupOrThrow(Registries.BIOME);
        var tag = biomes.getTags().filter(values -> values.size() > 0).findFirst().orElseThrow();
        var expected = new HashSet<BiomeType>();
        tag.forEach(holder -> expected.add(adapter.fromNativeBiome(holder.value())));
        var category = BiomeCategory.REGISTRY.get(tag.key().location().toString());
        test.assertTrue(category.getAll().equals(expected), "Server biome tag");
        category.invalidateCache();
        test.assertTrue(category.getAll().equals(expected), "Reloaded biome tag");
        test.assertTrue(access.lookupOrThrow(Registries.FEATURE).keySet().stream()
            .allMatch(id -> ConfiguredFeatureType.REGISTRY.get(id.toString()) != null), "Server feature keys");
        test.assertTrue(access.lookupOrThrow(Registries.STRUCTURE).keySet().stream()
            .allMatch(id -> StructureType.REGISTRY.get(id.toString()) != null), "Server structure keys");
        test.assertTrue(TreeType.REGISTRY.get("worldedit:pine") == WorldEditTreeTypes.PINE, "Common tree identity");
        test.assertTrue(TreeType.REGISTRY.get("minecraft:oak_checked") != null, "Placed oak tree");
        test.assertTrue(TreeType.REGISTRY.get("minecraft:ore_coal_upper") == null, "Ore isn't a tree");

        var fixer = platform.getDataFixer();
        String oldState = "minecraft:oak_log[axis=x]";
        var upgraded = fixer.fixUp(DataFixer.FixTypes.BLOCK_STATE, oldState, Constants.DATA_VERSION_MC_1_13_2);
        test.assertTrue(oldState.equals(upgraded), "Legacy block state fields: " + upgraded);
        CommandBlockLive.check(test);
        System.out.println("RF_REGISTRY live state ids, typed properties, tags and state conversion OK");
        test.succeed();
    }
}
