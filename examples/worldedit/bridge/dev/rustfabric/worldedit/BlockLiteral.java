// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.extension.input.InputParseException;
import com.sk89q.worldedit.world.block.BlockTypes;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.List;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.nbt.NbtIo;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.EntityBlock;
import net.minecraft.world.level.block.state.BlockState;
import org.enginehub.linbus.tree.LinCompoundTag;

/** Convert a syntax-checked block literal once, before the edit starts. */
public final class BlockLiteral {
    private BlockLiteral() {}

    /**
     * Null indicates malformed input. An ordinary block has no payload, even
     * when the user specified a compound. A one-byte result signals overflow.
     */
    public static byte[] encode(int sample, String text, byte[] inherited, int limit) {
        if (text.length() > 65_536 || limit < 0 || limit > 32 << 20 || inherited.length > limit) {
            return new byte[1];
        }
        var state = Block.stateById(sample);
        if (Block.getId(state) != sample) throw new IllegalArgumentException("Unknown block state.");
        try {
            var supplied = NativeNbt.parseValidated(text);
            if (!state.hasBlockEntity()) return new byte[0];
            if (inherited.length != 0) {
                var input = new DataInputStream(new ByteArrayInputStream(inherited));
                supplied = NativeNbt.merge(NativeNbt.readRoot(input).value(), supplied);
                if (input.available() != 0) throw new IOException("Trailing inherited data");
            }

            return write(state, supplied, limit);
        } catch (IOException invalid) {
            return null;
        }
    }

    /** The command reader has already split the input and resolved the target.
     * The wrappers use the type alone when building their fields. Keep the
     * actual game state, including orientation, for the wire payload. */
    public static byte[] legacy(int sample, int count, String first, String second, String third, String fourth) {
        if (count < 0 || count > 4) throw new IllegalArgumentException("Invalid number of legacy fields.");
        var state = Block.stateById(sample);
        if (Block.getId(state) != sample) throw new IllegalArgumentException("Unknown block state.");
        if (!state.hasBlockEntity()) return new byte[0];
        var type = BlockTypes.get(BuiltInRegistries.BLOCK.getKey(state.getBlock()).toString());
        if (type == null) return null;
        try {
            var block = LegacyLiteral.payload(WorldEdit.getInstance(), type.getDefaultState(),
                List.of("", first, second, third, fourth), count + 1);
            var data = block.getNbt();
            return data == null ? new byte[0] : write(state, data, 32 << 20);
        } catch (InputParseException failure) {
            // A named root starts with TAG_COMPOUND. Prefix a diagnostic with
            // TAG_END so even a translated message starting with LF is distinct.
            return ("\0" + failure.getMessage()).getBytes(StandardCharsets.UTF_8);
        } catch (IOException invalid) {
            return null;
        }
    }

    private static byte[] write(BlockState state, LinCompoundTag supplied, int limit) throws IOException {
        // The reference loads into the block entity belonging to the target
        // state. Derive its type without touching the level. Neither an
        // input ID nor coordinates can select a different type or position.
        if (!(state.getBlock() instanceof EntityBlock block)) return null;
        var tile = block.newBlockEntity(BlockPos.ZERO, state);
        if (tile == null || !tile.isValidBlockState(state)) return null;
        var data = NativeNbt.toMinecraft(supplied);
        data.remove("x");
        data.remove("y");
        data.remove("z");
        data.putString("id", BuiltInRegistries.BLOCK_ENTITY_TYPE.getKey(tile.getType()).toString());
        var bytes = new ByteArrayOutputStream();
        NbtIo.write(data, new DataOutputStream(bytes));
        return bytes.size() <= limit ? bytes.toByteArray() : new byte[1];
    }
}
