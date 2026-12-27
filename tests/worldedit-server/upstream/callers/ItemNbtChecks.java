package dev.rustfabric.worldedit.replay;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.worldedit.blocks.BaseItem;
import com.sk89q.worldedit.blocks.BaseItemStack;
import com.sk89q.worldedit.entity.BaseEntity;
import com.sk89q.worldedit.util.concurrency.LazyReference;
import com.sk89q.worldedit.world.NbtValued;
import com.sk89q.worldedit.world.block.BlockTypes;
import com.sk89q.worldedit.world.entity.EntityType;
import com.sk89q.worldedit.world.entity.EntityTypes;
import com.sk89q.worldedit.world.item.ItemType;
import com.sk89q.worldedit.world.item.ItemTypes;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Exercise old and new callers on the same lazy tag without a running platform. */
@SuppressWarnings("deprecation")
public final class ItemNbtChecks {
    private ItemNbtChecks() {}

    private static final class Legacy implements NbtValued {
        private CompoundTag data;
        @Override public CompoundTag getNbtData() { return data; }
        @Override public void setNbtData(CompoundTag tag) { data = tag; }
    }

    private static final class Observer extends BaseEntity {
        int writes;
        Observer(BaseEntity source) { super(source); }
        @Override public void setNbtReference(LazyReference<LinCompoundTag> tag) {
            writes++;
            super.setNbtReference(tag);
        }
    }

    public static void main(String[] args) {
        // Load the generated field owners for origin checks without initializing a platform registry.
        for (Class<?> holder : new Class<?>[] {BlockTypes.class, ItemTypes.class, EntityTypes.class}) {
            assert holder.getClassLoader() == BaseItem.class.getClassLoader();
        }
        var type = new EntityType("pig");
        assert type.equals(new EntityType("minecraft:pig"));
        assert type.getName() == type.id() && type.toString() == type.id();
        for (String id : new String[] {":", ":missing", "example:1:2", "x:\ud800"}) {
            assert new EntityType(id).id() == id;
        }
        assert new EntityType("").id().equals("minecraft:");
        assert EntityType.REGISTRY.id().equals("entity_type");
        assert EntityType.REGISTRY.getDefaultNamespace().equals("minecraft");
        assert new BaseEntity((EntityType) null).getType() == null;
        try {
            new EntityType(null);
            throw new AssertionError("null entity id");
        } catch (NullPointerException expected) {
            System.out.println("RF_RESULT " + type + " " + EntityType.REGISTRY.getName());
        }

        var tag = LinCompoundTag.builder().putString("custom", "x y").build();
        int[] reads = {0};
        var lazy = LazyReference.from(() -> { reads[0]++; return tag; });
        var source = new BaseEntity(type, lazy);
        var copy = new Observer(source);
        assert copy.writes == 1 && copy.getNbtReference() == lazy && copy.getType() == type;
        source.setNbt(null);
        assert source.getNbtReference() == null && reads[0] == 0;
        assert copy.hasNbtData() && copy.getNbtData().toLinTag() == tag && reads[0] == 1;
        copy.setNbtReference(LazyReference.computed(null));
        assert copy.getNbtReference() != null && !copy.hasNbtData() && copy.getNbtData() == null;
        System.out.println("RF_RESULT copy " + copy.writes + " " + reads[0]);

        var item = new ItemType("apple");
        var stack = new BaseItemStack(item, lazy, Integer.MIN_VALUE);
        assert stack.getAmount() == Integer.MIN_VALUE && stack.getType() == item;
        assert stack.getNbtReference() == lazy && new BaseItemStack(item).getAmount() == 1;
        assert new BaseItemStack(item, 0).getAmount() == 0;
        stack.setAmount(Integer.MAX_VALUE);
        var legacyTag = new CompoundTag(tag);
        assert new BaseItemStack(item, legacyTag, -1).getNbt() == tag;
        assert new BaseEntity(type, legacyTag).getNbt() == tag;
        assert new BaseItem(item, (CompoundTag) null).toString().equals(item.id());
        try {
            new BaseItem(null);
            throw new AssertionError("null item constructor");
        } catch (NullPointerException expected) {
            System.out.println("RF_RESULT " + stack + " " + stack.getAmount());
        }
        stack.setType(null);
        assert stack.getType() == null;

        var legacy = new Legacy();
        legacy.setNbtReference(lazy);
        assert legacy.data.toLinTag() == tag && legacy.getNbt() == tag;
        legacy.setNbt(null);
        assert legacy.data == null && legacy.getNbtReference() == null;
        var missing = new NbtValued() {};
        try {
            missing.getNbt();
            throw new AssertionError("missing getter");
        } catch (IllegalStateException expected) {
            System.out.println("RF_RESULT " + expected.getMessage());
        }
        try {
            missing.setNbt(tag);
            throw new AssertionError("missing setter");
        } catch (IllegalStateException expected) {
            System.out.println("RF_RESULT " + expected.getMessage());
        }
    }
}
