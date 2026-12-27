package dev.rustfabric.worldedit.replay;

import com.sk89q.jnbt.CompoundTag;
import com.sk89q.jnbt.CompoundTagBuilder;
import com.sk89q.jnbt.ListTagBuilder;
import com.sk89q.jnbt.StringTag;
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

    private static void expectText(ItemType item, CompoundTag tag, String expected) {
        var actual = new BaseItem(item, tag).toString();
        assert actual.equals(item.id() + "{" + expected + "}") : actual;
    }

    private static void checkItemText(ItemType item) {
        // Exercise the upstream text representation, including unquoted numeric-looking strings.
        for (String literal : new String[] {"hello", "", "x.y-z+3_", "123", "true", "abc3",
                "a+b", "0a", "false", "2e10", "-1b"}) {
            expectText(item, CompoundTagBuilder.create().putString("text", literal).build(), "text:" + literal);
        }
        for (String quoted : new String[] {"x y", "\"", "abc:foo", "日本語", "abc/def", "💙"}) {
            expectText(item, CompoundTagBuilder.create().putString("text", quoted).build(), "text:'" + quoted + "'");
        }
        for (String[] pair : new String[][] {
                {"'", "\"'\""}, {"\"a'b", "'\"a\\'b'"}, {"'a\"b", "'\\'a\"b'"},
                {"\\\n\t\r", "'\\\\\n\t\r'"}, {"d\\s\\e", "'d\\\\s\\\\e'"}}) {
            expectText(item, CompoundTagBuilder.create().putString("text", pair[0]).build(), "text:" + pair[1]);
        }
        for (String[] key : new String[][] {
                {"x y", "'x y'"}, {"", ""}, {"key", "key"}, {"abc:foo", "'abc:foo'"},
                {"1key", "1key"}, {"'", "\"'\""}, {"hello-world", "hello-world"}, {"日本語", "'日本語'"}}) {
            expectText(item, CompoundTagBuilder.create().putInt(key[0], 1).build(), key[1] + ":1");
        }
        expectText(item, CompoundTagBuilder.create()
                .putByte("z", (byte) 1).putShort("a", (short) 2).putInt("y", 4)
                .putLong("d", 5).putDouble("f", 12.5).putFloat("g", 8.75f)
                .putIntArray("i", new int[] {1, -2}).putLongArray("l", new long[] {4, 7})
                .putByteArray("b", new byte[] {-1, 20}).build(),
                "z:1B,a:2S,y:4,d:5L,f:12.5D,g:8.75F,i:[I;1,-2],l:[L;4L,7L],b:[B;-1B,20B]");
        expectText(item, CompoundTagBuilder.create()
                .put("obj", CompoundTagBuilder.create().putString("nested", "abc").build())
                .put("list", ListTagBuilder.createWith(new StringTag("one"), new StringTag("two words")).build())
                .build(), "obj:{nested:abc},list:[one,'two words']");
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
        checkItemText(item);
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
