// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.util;

import com.sk89q.worldedit.WorldEditException;
import com.sk89q.worldedit.extent.clipboard.BlockArrayClipboard;
import com.sk89q.worldedit.extent.clipboard.Clipboard;
import com.sk89q.worldedit.extent.transform.BlockTransformExtent;
import com.sk89q.worldedit.function.operation.ForwardExtentCopy;
import com.sk89q.worldedit.function.operation.Operations;
import com.sk89q.worldedit.math.transform.AffineTransform;
import com.sk89q.worldedit.math.transform.CombinedTransform;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.regions.CuboidRegion;
import java.util.List;

public class ClipboardTransformBaker {
    private ClipboardTransformBaker() {}

    private static CuboidRegion bounds(Clipboard original, Transform transform) {
        var region = original.getRegion();
        var low = region.getMinimumPoint().toVector3();
        var high = region.getMaximumPoint().toVector3();
        var aroundOrigin = new CombinedTransform(
            new AffineTransform().translate(original.getOrigin().multiply(-1)),
            transform, new AffineTransform().translate(original.getOrigin()));
        // Preserve the callback order even for a flat region with repeated corners.
        var min = aroundOrigin.apply(low);
        var max = min;
        for (var corner : List.of(high, low.withX(high.x()), low.withY(high.y()), low.withZ(high.z()),
                high.withX(low.x()), high.withY(low.y()), high.withZ(low.z()))) {
            var point = aroundOrigin.apply(corner);
            min = min.getMinimum(point);
            max = max.getMaximum(point);
        }
        return new CuboidRegion(min.floor().toBlockPoint(), max.ceil().toBlockPoint());
    }

    public static Clipboard bakeTransform(Clipboard original, Transform transform) throws WorldEditException {
        if (transform.isIdentity()) return original;
        var target = new BlockArrayClipboard(bounds(original, transform));
        target.setOrigin(original.getOrigin());
        var view = new BlockTransformExtent(original, transform);
        var copy = new ForwardExtentCopy(view, original.getRegion(), original.getOrigin(), target, original.getOrigin());
        copy.setTransform(transform);
        if (original.hasBiomes()) copy.setCopyingBiomes(true);
        Operations.complete(copy);
        return target;
    }
}
