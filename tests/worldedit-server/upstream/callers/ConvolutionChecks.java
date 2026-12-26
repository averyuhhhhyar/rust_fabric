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

    public static void main(String[] args) {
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
