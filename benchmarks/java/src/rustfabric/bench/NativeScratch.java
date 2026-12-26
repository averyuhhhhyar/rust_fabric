package rustfabric.bench;

import java.lang.foreign.Arena;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.util.Arrays;
import java.util.SplittableRandom;
import org.lwjgl.system.MemoryStack;
import org.lwjgl.system.MemoryUtil;

import static rustfabric.bench.Meter.Variant;

/** Temporary camera/quad payloads. This isolated experiment does not submit Vulkan commands. */
public final class NativeScratch {
    private final int bytes;
    private final int[] input, output;
    private int nonce;
    private boolean written;

    private NativeScratch(int bytes) {
        if (bytes < 4 || bytes > 4096 || bytes % 4 != 0)
            throw new IllegalArgumentException("Expected 1 to 1024 complete words");
        this.bytes = bytes;
        input = new int[bytes / 4];
        output = input.clone();
        var random = new SplittableRandom(224L);
        Arrays.setAll(input, i -> random.nextInt());
        input[0] = 0x7fc00001; // Preserve a noncanonical NaN payload.
        if (input.length > 1) input[1] = 0x80000000;
    }

    private long use(ByteBuffer data) {
        data.order(ByteOrder.nativeOrder());
        for (int i = 0; i < input.length; ++i) data.putInt(i * 4, input[i] ^ nonce);
        long checksum = 0;
        for (int i = 0; i < output.length; ++i) {
            output[i] = data.getInt(i * 4);
            checksum += output[i];
        }
        ++nonce;
        written = true;
        return checksum;
    }

    private void reset() {
        if (written) {
            for (int i = 0; i < output.length; ++i) {
                if (output[i] != (input[i] ^ (nonce - 1))) throw new AssertionError("Bad output " + i);
            }
        }
        nonce = 0;
        written = false;
        Arrays.fill(output, -1);
    }

    private void compare(String mode, Variant... variants) throws Throwable {
        for (var variant : variants) {
            variant.work().batch(1);
            reset();
        }
        Meter.compareReset("scratch/" + mode + "/" + bytes, 16, this::reset, variants);
        reset();
    }

    private Variant reused(String name, ByteBuffer data) {
        if (data.isDirect() && data.alignmentOffset(0, Integer.BYTES) != 0)
            throw new AssertionError("Unaligned native buffer");
        return new Variant(name, count -> {
            long sum = 0;
            for (int i = 0; i < count; ++i) sum += use(data);
            return sum;
        });
    }

    private void reuse() throws Throwable {
        var nativeBuffer = MemoryUtil.memAlloc(bytes);
        try (var confined = Arena.ofConfined(); var shared = Arena.ofShared();
                var stack = MemoryStack.stackPush()) {
            compare("reuse", reused("direct", ByteBuffer.allocateDirect(bytes)),
                reused("heap", ByteBuffer.allocate(bytes)), reused("lwjgl", nativeBuffer),
                reused("stack", stack.malloc(Integer.BYTES, bytes)),
                reused("confined", confined.allocate(bytes, Integer.BYTES).asByteBuffer()),
                reused("shared", shared.allocate(bytes, Integer.BYTES).asByteBuffer()));
        } finally {
            MemoryUtil.memFree(nativeBuffer);
        }
    }

    private void fresh() throws Throwable {
        compare("fresh",
            new Variant("direct", count -> {
                long sum = 0;
                for (int i = 0; i < count; ++i) sum += use(ByteBuffer.allocateDirect(bytes));
                return sum;
            }),
            new Variant("heap", count -> {
                long sum = 0;
                for (int i = 0; i < count; ++i) sum += use(ByteBuffer.allocate(bytes));
                return sum;
            }),
            new Variant("lwjgl", count -> {
                long sum = 0;
                for (int i = 0; i < count; ++i) {
                    var data = MemoryUtil.memAlloc(bytes);
                    try {
                        sum += use(data);
                    } finally {
                        MemoryUtil.memFree(data);
                    }
                }
                return sum;
            }),
            new Variant("stack", count -> {
                long sum = 0;
                for (int i = 0; i < count; ++i) {
                    try (var stack = MemoryStack.stackPush()) {
                        sum += use(stack.malloc(Integer.BYTES, bytes));
                    }
                }
                return sum;
            }),
            new Variant("confined", count -> {
                long sum = 0;
                for (int i = 0; i < count; ++i) {
                    try (var arena = Arena.ofConfined()) {
                        sum += use(arena.allocate(bytes, Integer.BYTES).asByteBuffer());
                    }
                }
                return sum;
            }),
            new Variant("shared", count -> {
                long sum = 0;
                for (int i = 0; i < count; ++i) {
                    try (var arena = Arena.ofShared()) {
                        sum += use(arena.allocate(bytes, Integer.BYTES).asByteBuffer());
                    }
                }
                return sum;
            }));
    }

    public static void main(String[] args) throws Throwable {
        if (args.length == 0) args = new String[] {"64", "136", "144", "224", "4096"};
        for (String size : args) {
            var experiment = new NativeScratch(Integer.parseInt(size));
            int top = MemoryStack.stackGet().getPointer();
            experiment.reuse();
            experiment.fresh();
            if (top != MemoryStack.stackGet().getPointer()) throw new AssertionError("Unbalanced stack");
        }
    }
}
