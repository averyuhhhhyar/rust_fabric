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
    private HeightSampler() {}

    private static boolean supported(String name) {
        return switch (name.toLowerCase(java.util.Locale.ROOT)) {
            case "png", "jpeg", "gif", "bmp", "wbmp", "tif", "tiff" -> true;
            default -> false;
        };
    }

    private static BufferedImage decode(byte[] data) throws IOException {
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

    // One row per X. WorldEdit flips the vertical image coordinate along Z.
    public static boolean sample(byte[] data, int side, int[] sums) {
        if (data.length == 0 || data.length > 1048576 || side < 1 || side > 65
                || (side & 1) == 0 || sums.length != side * side) return false;
        BufferedImage image;
        try {
            image = decode(data);
        } catch (IOException | RuntimeException malformed) {
            return false;
        }
        if (image == null) return false;
        var resized = new BufferedImage(side, side, BufferedImage.TYPE_INT_RGB);
        var graphics = resized.createGraphics();
        try {
            graphics.drawImage(image, 0, 0, side, side, null);
        } finally {
            graphics.dispose();
        }
        for (int x = 0; x < side; ++x) {
            for (int z = 0; z < side; ++z) {
                int rgb = resized.getRGB(x, side - 1 - z);
                sums[x * side + z] = ((rgb >>> 16) & 255) + ((rgb >>> 8) & 255) + (rgb & 255);
            }
        }
        return true;
    }
}
