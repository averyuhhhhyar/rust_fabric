package com.sk89q.worldedit;

import com.sk89q.worldedit.extent.transform.BlockTransformExtentTest;

/** Invoke the one disabled upstream case separately with the upstream test platform. */
public final class PlatformTransform {
    private PlatformTransform() {}

    public static void main(String[] args) {
        BaseWorldEditTest.setUpPlatform();
        try {
            var test = new BlockTransformExtentTest();
            test.setUp();
            test.testTransform();
        } finally {
            BaseWorldEditTest.tearDown();
        }
        System.out.println("RUST_FABRIC_WORLDEDIT_TRANSFORM_DONE");
    }
}
