package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.math.convolution.GaussianKernel;
import com.sk89q.worldedit.math.convolution.HeightMapFilter;
import com.sk89q.worldedit.math.convolution.Kernel;
import com.sk89q.worldedit.math.convolution.LinearKernel;
import java.util.Arrays;
import java.util.Random;

/** Compile once against the pinned upstream ABI and run unchanged on each implementation. */
public final class ConvolutionChecks {
    private ConvolutionChecks() {}

    private static void dimensions() {
        for (Kernel kernel : new Kernel[] {new Kernel(0, 3, new float[0]),
                new Kernel(3, 0, new float[0]), new Kernel(-2, -2, new float[4]),
                new LinearKernel(-1), new GaussianKernel(-1, 1)}) {
            var filter = new HeightMapFilter(kernel);
            assert Arrays.equals(filter.filter(new int[] {4, 5, 6}, 1, 2, -0.25F), new int[] {-1, -1, 0});
            assert Arrays.equals(filter.filter(new float[] {4, 5}, 2, 1, 0.75F), new float[] {0.75F, 0.75F});
            assert Arrays.equals(filter.filter(new int[] {4, 5}, -1, 2), new int[2]);
            assert Arrays.equals(filter.filter(new int[] {4, 5}, 2, 0), new int[2]);
        }
        assert new LinearKernel(-1).getKernelData(null)[0] == 1F;
        assert Float.isNaN(new GaussianKernel(-1, 1).getKernelData(null)[0]);
        assert new GaussianKernel(Integer.MIN_VALUE, 1).getKernelData(null)[0] == 1F;
        var wrapped = new Kernel(65536, 65536, new float[0]);
        assert wrapped.getKernelData(null).length == 0;
        var truncated = new LinearKernel(32768);
        assert truncated.getWidth() == 65537;
        assert truncated.getKernelData(null).length == 131073;
        for (Kernel kernel : new Kernel[] {wrapped, truncated}) {
            try {
                new HeightMapFilter(kernel).filter(new int[] {0}, 1, 1);
                throw new AssertionError("Truncated coefficient array accepted");
            } catch (ArrayIndexOutOfBoundsException expected) {
                // The public constructor accepted the wrapped Java product.
            }
        }
        try {
            new Kernel(46341, 46341, new float[0]);
            throw new AssertionError("Negative wrapped array size accepted");
        } catch (NegativeArraySizeException expected) {
            // The product is negative in Java int arithmetic.
        }
        try {
            new HeightMapFilter(new LinearKernel(0)).filter(new int[] {1}, 65536, 65536);
            throw new AssertionError("Short input accepted");
        } catch (ArrayIndexOutOfBoundsException expected) {
            // Dimensions exceed the actual height map length.
        }
    }

    public static void main(String[] args) {
        dimensions();
        var values = new float[] {1, 2, 3, 4, 5, 6, -1};
        var filter = new HeightMapFilter(2, 3, values);
        values[0] = 0;
        var matrix = filter.getKernel();
        assert matrix.getXOrigin() == 0 && matrix.getYOrigin() == 1;
        assert matrix.getKernelData(null).length == 6;
        assert matrix.getKernelData(values) == values;
        assert values[0] == 1 && values[6] == -1;
        matrix.getKernelData(null)[0] = -1;
        assert matrix.getKernelData(null)[0] == 1;
        try {
            matrix.getKernelData(new float[5]);
            throw new AssertionError("Short destination accepted");
        } catch (IllegalArgumentException expected) {
            assert expected.getMessage().contains("6");
        }
        var random = new Random(91);
        for (Kernel kernel : new Kernel[] {matrix, new GaussianKernel(0, 1),
                new GaussianKernel(3, 2.25), new GaussianKernel(1, 0), new LinearKernel(4)}) {
            filter.setKernel(kernel);
            assert filter.getKernel() == kernel;
            System.out.println("RF_RESULT weights " + Arrays.hashCode(kernel.getKernelData(null)));
            for (int width : new int[] {1, 3, 8, 21}) {
                for (int height : new int[] {1, 4, 10}) {
                    int[] input = random.ints(width * height + 3, -1000, 1000).toArray();
                    float[] heights = new float[input.length];
                    for (int i = 0; i < input.length; i++) heights[i] = input[i] * 0.25F;
                    int[] rounded = filter.filter(input, width, height);
                    assert Arrays.equals(rounded, filter.filter(input, width, height, 0.5F));
                    assert rounded[rounded.length - 1] == 0;
                    System.out.println("RF_RESULT map " + Arrays.hashCode(rounded) + " "
                        + Arrays.hashCode(filter.filter(input, width, height, -0.75F)) + " "
                        + Arrays.hashCode(filter.filter(heights, width, height, 1.25F)));
                }
            }
        }
    }
}
