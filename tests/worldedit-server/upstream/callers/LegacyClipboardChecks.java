// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.jnbt.IntTag;
import com.sk89q.jnbt.Tag;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extent.clipboard.io.legacycompat.BannerBlockCompatibilityHandler;
import com.sk89q.worldedit.extent.clipboard.io.legacycompat.BedBlockCompatibilityHandler;
import com.sk89q.worldedit.extent.clipboard.io.legacycompat.EntityNBTCompatibilityHandler;
import com.sk89q.worldedit.extent.clipboard.io.legacycompat.FlowerPotCompatibilityHandler;
import com.sk89q.worldedit.extent.clipboard.io.legacycompat.NBTCompatibilityHandler;
import com.sk89q.worldedit.extent.clipboard.io.legacycompat.NoteBlockCompatibilityHandler;
import com.sk89q.worldedit.extent.clipboard.io.legacycompat.Pre13HangingCompatibilityHandler;
import com.sk89q.worldedit.extent.clipboard.io.legacycompat.SignCompatibilityHandler;
import com.sk89q.worldedit.extent.clipboard.io.legacycompat.SkullBlockCompatibilityHandler;
import com.sk89q.worldedit.registry.state.BooleanProperty;
import com.sk89q.worldedit.registry.state.DirectionalProperty;
import com.sk89q.worldedit.registry.state.EnumProperty;
import com.sk89q.worldedit.registry.state.IntegerProperty;
import com.sk89q.worldedit.registry.state.Property;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.block.BlockStateHolder;
import com.sk89q.worldedit.world.block.BlockType;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.entity.EntityType;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.enginehub.linbus.tree.LinByteTag;
import org.enginehub.linbus.tree.LinCompoundTag;
import org.enginehub.linbus.tree.LinIntTag;
import org.enginehub.linbus.tree.LinListTag;
import org.enginehub.linbus.tree.LinStringTag;
import org.enginehub.linbus.tree.LinTag;
import org.enginehub.linbus.tree.LinTagType;

@SuppressWarnings("deprecation")
public final class LegacyClipboardChecks {
    private static final DirectionalProperty FACING = new DirectionalProperty("facing", List.of(Direction.WEST, Direction.NORTH));
    private static final IntegerProperty ROTATION = new IntegerProperty("rotation", List.of(0, 2, 9));
    private static final IntegerProperty NOTE = new IntegerProperty("note", List.of(0, 7, 24));
    private static final BooleanProperty OCCUPIED = new BooleanProperty("occupied", List.of(true, false));
    private static final EnumProperty PART = new EnumProperty("part", List.of("head", "foot"));

    private static void register(String name, Property<?>... keys) {
        String id = "minecraft:" + name;
        var properties = new LinkedHashMap<String, Property<?>>();
        for (var key : keys) properties.put(key.name(), key);
        BlockType.REGISTRY.register(id, new BlockType(id) {
            @Override public Map<String, ? extends Property<?>> getPropertyMap() { return properties; }
        });
    }

    private static BaseBlock source(BlockType type, Map<String, LinTag<?>> values) {
        return type.getDefaultState().toBaseBlock(LazyReference.computed(LinCompoundTag.of(values)));
    }

    private static void row(String label, Object value) { System.out.println("RF_RESULT " + label + " " + value); }

    private static void colors() {
        var handler = new BedBlockCompatibilityHandler();
        var old = source(BlockTypes.RED_BED, Map.of("color", LinIntTag.of(0), "keep", LinIntTag.of(12))).with(PART, "foot");
        var changed = handler.updateNbt(old);
        assert changed.getBlockType() == BlockTypes.WHITE_BED && !changed.getState(OCCUPIED);
        assert changed.getNbt().value().size() == 1 && old.getNbt().value().size() == 2;
        row("legacy-bed", changed.getState(PART) + " " + changed.getState(FACING) + " " + changed.getNbt().value().get("keep").value());
        var invalid = source(BlockTypes.RED_BED, Map.of("color", LinIntTag.of(Integer.MAX_VALUE)));
        assert handler.updateNbt(invalid) == invalid;
        row("legacy-invalid", handler.isAffectedBlock(invalid));

        var patterns = LinListTag.of(LinTagType.compoundTag(), List.of(
                LinCompoundTag.of(Map.of("Color", LinIntTag.of(3))),
                LinCompoundTag.of(Map.of("Color", LinIntTag.of(Integer.MIN_VALUE))),
                LinCompoundTag.of(Map.of("other", LinIntTag.of(0)))));
        var banner = new BannerBlockCompatibilityHandler();
        var block = source(BlockTypes.WHITE_BANNER, Map.of("Base", LinIntTag.of(0), "Patterns", patterns)).with(ROTATION, 9);
        var standing = banner.updateNbt(block);
        assert standing.getBlockType() == BlockTypes.BLACK_BANNER && standing.getState(ROTATION) == 9;
        var stripes = standing.getNbt().findListTag("Patterns", LinTagType.compoundTag()).value();
        assert stripes.size() == 3 && stripes.get(2).value().containsKey("other");
        row("legacy-stripes", stripes.get(0).value().get("Color").value() + " " + stripes.get(1).value().get("Color").value());
        var wall = banner.updateNbt(source(BlockTypes.WHITE_WALL_BANNER, Map.of("Base", LinIntTag.of(0))).with(FACING, Direction.NORTH));
        row("legacy-wall", wall.getBlockType().id() + " " + wall.getState(FACING));
    }

    private static void entities() {
        var handler = new Pre13HangingCompatibilityHandler();
        var frame = new EntityType("minecraft:item_frame");
        var values = new ArrayList<Integer>();
        for (String key : List.of("Dir", "Direction", "Facing")) {
            for (int n : new int[] {-1, 0, 1, 2, 3, 4, 258}) {
                var tag = LinCompoundTag.of(Map.of(key, LinIntTag.of(n)));
                assert handler.updateNbt(new EntityType("test:board"), tag) == tag;
                values.add((int) handler.updateNbt(frame, tag).getTag("Facing", LinTagType.byteTag()).value());
            }
        }
        row("legacy-faces", values);
        var old = new CompoundTag(Map.of("Dir", new IntTag(0), "Direction", new IntTag(3)));
        assert handler.isAffectedEntity(frame, old);
        row("legacy-priority", handler.updateNBT(frame, old).getByte("Facing"));
        EntityNBTCompatibilityHandler fallback = new EntityNBTCompatibilityHandler() {
            @Override public CompoundTag updateNBT(EntityType type, CompoundTag tag) { return old; }
        };
        row("legacy-fallback", fallback.updateNbt(frame, LinCompoundTag.of(Map.of())).equals(old.toLinTag()));
    }

    private static void data() {
        var skull = new SkullBlockCompatibilityHandler();
        var head = skull.updateNbt(source(BlockTypes.SKELETON_SKULL,
                Map.of("SkullType", LinByteTag.of((byte) 3), "Rot", LinByteTag.of((byte) 9))));
        row("legacy-head", head.getBlockType().id() + " " + head.getState(ROTATION) + " " + head.getNbt().value().size());
        var note = new NoteBlockCompatibilityHandler();
        var base = source(BlockTypes.NOTE_BLOCK, Map.of("note", LinByteTag.of((byte) 24)));
        var pitched = note.updateNbt(base);
        row("legacy-note", pitched.getState(NOTE) + " " + (base.getNbt() == pitched.getNbt()));

        var sign = new SignCompatibilityHandler();
        var text = source(BlockTypes.SIGN, Map.of("Text1", LinStringTag.of("{bad"), "Text2", LinStringTag.of("{}"),
                "Text3", LinStringTag.of("a\"b"), "Text4", LinStringTag.of("{x:1}")));
        var converted = sign.updateNbt(text);
        row("legacy-sign", List.of("Text1", "Text2", "Text3", "Text4").stream()
                .map(k -> converted.getNbt().value().get(k).value()).toList());
        var pot = new FlowerPotCompatibilityHandler();
        var potted = pot.updateNbt(source(BlockTypes.FLOWER_POT, Map.of("Item", LinStringTag.of("minecraft:cactus"))));
        row("legacy-plant", potted.getBlockType().id() + " " + (potted.getNbt() == null));

        var data = new HashMap<String, Tag<?, ?>>();
        data.put("color", new IntTag(0));
        var updated = new BedBlockCompatibilityHandler().updateNBT(BlockTypes.RED_BED.getDefaultState(), data);
        row("legacy-map", updated.getBlockType().id() + " " + data.size());
        NBTCompatibilityHandler old = new NBTCompatibilityHandler() {
            @Override public <B extends BlockStateHolder<B>> boolean isAffectedBlock(B block) { return true; }
            @Override public <B extends BlockStateHolder<B>> B updateNBT(B block, Map<String, Tag<?, ?>> fields) {
                fields.put("legacy", new IntTag(6));
                return block;
            }
        };
        row("legacy-mutation", old.updateNbt(text).getNbt().value().get("legacy").value());
        try {
            new NBTCompatibilityHandler() {}.updateNbt(text);
            throw new AssertionError("missing override");
        } catch (IllegalStateException expected) {
            row("legacy-delegate", expected.getClass().getSimpleName());
        }
    }

    public static void main(String[] args) {
        register("red_bed", FACING, OCCUPIED, PART);
        register("white_bed", FACING, OCCUPIED, PART);
        for (String name : List.of("black", "white")) {
            register(name + "_banner", ROTATION);
            register(name + "_wall_banner", FACING);
        }
        register("skeleton_skull", ROTATION);
        register("player_head", ROTATION);
        register("skeleton_wall_skull", FACING);
        register("note_block", NOTE);
        register("sign");
        register("flower_pot");
        register("potted_cactus");
        WorldEdit.getInstance().getEventBus().post(new PlatformsRegisteredEvent());
        colors();
        entities();
        data();
    }
}
