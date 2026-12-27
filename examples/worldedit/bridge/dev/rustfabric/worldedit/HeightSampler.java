// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import javax.imageio.ImageIO;
import javax.imageio.spi.IIORegistry;
import javax.imageio.spi.ImageReaderSpi;
import javax.imageio.stream.MemoryCacheImageInputStream;

/** ImageHeightmap scaling. This helper never opens a file, URL or disk cache. */
public final class HeightSampler {
    public static final int MAX_BYTES = 1 << 20;
    public static final int MAX_SIDE = 512;

    private HeightSampler() {}

    private static boolean supported(String name) {
        return switch (name.toLowerCase(java.util.Locale.ROOT)) {
            case "png", "jpeg", "gif", "bmp", "wbmp", "tif", "tiff" -> true;
            default -> false;
        };
    }

    public static BufferedImage decode(byte[] data) throws IOException {
        if (data.length == 0 || data.length > MAX_BYTES) return null;
        var providers = IIORegistry.getDefaultInstance().getServiceProviders(ImageReaderSpi.class, true);
        while (providers.hasNext()) {
            var provider = providers.next();
            if (provider.getClass().getModule() != ImageIO.class.getModule()
                    || !supported(provider.getFormatNames()[0])) continue;
            try (var input = new MemoryCacheImageInputStream(new ByteArrayInputStream(data))) {
                if (!provider.canDecodeInput(input)) continue;
                input.seek(0);
                var reader = provider.createReaderInstance();
                try {
                    reader.setInput(input, true, true);
                    int width = reader.getWidth(0);
                    int height = reader.getHeight(0);
                    if (width < 1 || height < 1 || width > 1024 || height > 1024
                            || width * height > 262144) return null;
                    int tileWidth = reader.getTileWidth(0);
                    int tileHeight = reader.getTileHeight(0);
                    if (tileWidth < 1 || tileHeight < 1 || tileWidth > 1024 || tileHeight > 1024
                            || tileWidth * tileHeight > 262144) return null;
                    return reader.read(0);
                } finally {
                    reader.dispose();
                }
            }
        }
        return null;
    }

    // The brush owns the final X/Z-oriented samples in Rust. Return packed
    // pixels in one bulk read so that commands never re-enter the native bridge.
    public static boolean pixels(byte[] data, int side, int[] output) {
        if (side < 1 || side > 65 || (side & 1) == 0 || output.length != side * side) return false;
        try {
            var image = decode(data);
            if (image == null) return false;
            scale(image, side, output);
            return true;
        } catch (IOException | RuntimeException malformed) {
            return false;
        }
    }

    public static void scale(BufferedImage image, int size, int[] output) {
        if (size < 1 || size > MAX_SIDE || output.length != size * size) {
            throw new IllegalArgumentException("Invalid sample grid");
        }
        var resized = new BufferedImage(size, size, BufferedImage.TYPE_INT_RGB);
        var graphics = resized.createGraphics();
        try {
            graphics.drawImage(image, 0, 0, size, size, null);
        } finally {
            graphics.dispose();
        }
        resized.getRGB(0, 0, size, size, output, 0, size);
    }
}
