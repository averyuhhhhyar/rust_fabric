// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.AffineTransform;
import com.sk89q.worldedit.math.transform.CombinedTransform;
import com.sk89q.worldedit.math.transform.Transform;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;

public final class AffineChecks {
    private AffineChecks() {}

    private static void trace(String key, AffineTransform t) {
        System.out.println("RF_RESULT " + key + " " + Arrays.toString(t.coefficients())
            + " " + t.isIdentity() + " " + t.isHorizontalFlip() + " " + t.isVerticalFlip());
    }

    private static void vector(String key, Transform t) {
        var p = t.apply(Vector3.at(6.5, -2.5, 17));
        System.out.println("RF_RESULT " + key + " " + p.x() + " " + p.y() + " " + p.z());
    }

    @SuppressWarnings("deprecation")
    public static void main(String[] args) {
        Locale.setDefault(Locale.ROOT);
        var a = new AffineTransform();
        var b = a.rotateY(-90);
        var c = b.rotateY(90);
        trace("id", c);
        if (a.inverse() != a) throw new AssertionError();
        trace("turn", b);
        vector("turn", b);
        trace("signed", a.rotateX(-450).rotateZ(270));
        trace("scale", b.scale(-2, 1.5, 1));
        trace("flip", b.scale(Vector3.at(1, -1, 1)));
        trace("9", new AffineTransform(new double[]{1,2,3,4,5,6,7,8,9}));
        var d = new AffineTransform(new double[]{3,-2,5,9,1,8,7,4,-6,5,9,2});
        trace("12", d);
        trace("inverse", d.inverse());
        trace("singular", a.scale(0).inverse());
        trace("translate", d.translate(BlockVector3.at(-5,7,11)).translate(Vector3.at(3,1,4)));
        trace("post", b.combine(d));
        trace("pre", b.preConcatenate(d));
        vector("affine", b.combine((Transform) d));
        var chain = new CombinedTransform(List.of(b, d));
        vector("chain", chain);
        vector("reverse", chain.inverse());
        vector("compose", chain.combine(new CombinedTransform(b, c)));
        System.out.println("RF_RESULT fmt " + d);
        try {
            new AffineTransform(new double[11]);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("RF_RESULT bad " + expected.getMessage());
        }
    }
}
