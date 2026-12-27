// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package dev.rustfabric.worldedit.tests;

import com.sk89q.worldedit.function.mask.ExpressionMask;
import com.sk89q.worldedit.function.mask.ExpressionMask2D;
import com.sk89q.worldedit.internal.expression.Expression;
import com.sk89q.worldedit.internal.expression.ExpressionEnvironment;
import com.sk89q.worldedit.internal.expression.ExpressionException;
import com.sk89q.worldedit.internal.expression.ExpressionTimeoutException;
import com.sk89q.worldedit.internal.expression.LexerException;
import com.sk89q.worldedit.math.BlockVector2;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.Identity;
import com.sk89q.worldedit.math.transform.ScaleAndTranslateTransform;
import com.sk89q.worldedit.regions.shape.WorldEditExpressionEnvironment;
import net.fabricmc.fabric.api.gametest.v1.GameTest;
import net.minecraft.gametest.framework.GameTestHelper;

public final class ExpressionTest {
    private static final double[] NONE = new double[0];
    private static void check(boolean value) {
        if (!value) throw new AssertionError();
    }

    private static double evaluate(Expression program) {
        return program.evaluate(NONE, 1000);
    }

    private static void slots() {
        var a = Expression.compile("x+=1; y=x; y", "x");
        var b = Expression.compile("x+=1; y=x; y", "x");
        check(!a.getSlots().containsSlot("y"));
        check(evaluate(a) == 1 && evaluate(a) == 2 && evaluate(b) == 1);
        check(evaluate(Expression.compile("2*3")) == 6);
        a.optimize();
        check(evaluate(a) == 3 && b.getSlots().getSlotValue("y").orElseThrow() == 1);
        var cell = a.getSlots().getVariable("x").orElseThrow();
        cell.setValue(41);
        check(evaluate(a) == 42 && cell.value() == 42);
        var names = Expression.compile("x", "x", "x", ":,😀", "");
        check(names.evaluate(new double[]{8, 9, -0.0, Double.NaN}, 1000) == 9);
        var slots = names.getSlots();
        check(Double.doubleToLongBits(slots.getSlotValue(":,😀").orElseThrow()) == Long.MIN_VALUE);
        check(Double.isNaN(slots.getSlotValue("").orElseThrow()));
    }

    private static void diagnostics() {
        try {
            Expression.compile("1;\n  #");
            throw new AssertionError();
        } catch (LexerException expected) {
            check(expected.getPosition() == 2);
            check(expected.getMessage().equals("Lexer error at 3: token recognition error at: '#'"));
        }
        try {
            Expression.compile("1", "pi");
            throw new AssertionError();
        } catch (ExpressionException expected) {
            check(expected.getPosition() == -1);
            check(expected.getMessage().equals("Tried to overwrite identifier 'pi'"));
        }
        try {
            Expression.compile("while(1)1").evaluate(NONE, 0);
            throw new AssertionError();
        } catch (ExpressionTimeoutException expected) {
            check(expected.getMessage().equals("Evaluation error: Calculations exceeded time limit."));
        }
    }

    private static final class Callbacks implements ExpressionEnvironment {
        private final Thread owner = Thread.currentThread();
        private final Expression expression = Expression.compile("x+=1; query(3,4,5,-1,-1); x", "x");
        private final IllegalStateException sentinel = new IllegalStateException("query");
        private boolean recursive;
        private int types;
        private int data;

        private void callbacks() {
            expression.setEnvironment(this);
            check(evaluate(expression) == 2 && types == 2 && data == 2);
            try {
                evaluate(expression);
                throw new AssertionError();
            } catch (IllegalStateException expected) {
                check(expected == sentinel && types == 3 && data == 2);
                check(expression.getSlots().getSlotValue("x").orElseThrow() == 3);
            }
            check(evaluate(expression) == 4 && types == 4 && data == 3);
            var signed = Expression.compile("a=-1;b=-1;queryAbs(1,1,1,a,b);queryRel(1,1,1,a,b);a+b");
            signed.setEnvironment(this);
            check(evaluate(signed) == -21);
        }

        @Override
        public int getBlockType(double x, double y, double z) {
            check(Thread.currentThread() == owner && x == 3 && y == 4 && z == 5);
            int n = ++types;
            check(expression.getSlots().getSlotValue("x").orElseThrow() == n);
            if (!recursive && n == 1) {
                recursive = true;
                check(evaluate(expression) == 2);
                check(evaluate(Expression.compile("40+2")) == 42);
                recursive = false;
            }
            if (n == 3) throw sentinel;
            return 10;
        }

        @Override
        public int getBlockData(double x, double y, double z) {
            return ++data;
        }

        @Override
        public int getBlockTypeAbs(double x, double y, double z) { return 17; }

        @Override
        public int getBlockDataAbs(double x, double y, double z) { return 19; }

        @Override
        public int getBlockTypeRel(double x, double y, double z) { return -18; }

        @Override
        public int getBlockDataRel(double x, double y, double z) { return -3; }
    }

    private static void masks() {
        var transform = new ScaleAndTranslateTransform(Vector3.at(1, -2, 3), Vector3.at(-2, 4, 0.5));
        var point = Vector3.at(7, 3, -1);
        check(transform.inverse().apply(transform.apply(point)).equals(point));
        check(transform.inverse().inverse() == transform);
        // These coordinate-only queries must not read a block from the extent.
        var environment = new WorldEditExpressionEnvironment(null, new Identity());
        check(environment.toWorld(-0.5, 0.5, -0.51).equals(BlockVector3.at(0, 1, -1)));
        var expression = Expression.compile("x+y-z", "x", "y", "z");
        expression.setEnvironment(environment);
        var mask = new ExpressionMask(expression, () -> 1000);
        check(mask.test(BlockVector3.at(1, 2, 2)));
        check(!mask.test(BlockVector3.at(1, 2, 3)));
        check(environment.toWorldRel(0, 0, 0).equals(Vector3.at(1, 2, 3)));
        try {
            // Stock's 2D path requires the supplier even for a constant.
            new ExpressionMask2D("1").test(BlockVector2.at(1, 0));
            throw new AssertionError();
        } catch (NullPointerException expected) {
            // The failure is local to Java. A new expression must still work.
        }
        var names = new String[]{"x", "x", "z"};
        var overflow = Expression.compile("x+=100;z", names);
        names[0] = "unrelated";
        try {
            overflow.evaluate(new double[]{2, 17, -0.0, 45}, 1000);
            throw new AssertionError();
        } catch (IndexOutOfBoundsException expected) {
            check(overflow.getSlots().getSlotValue("x").orElseThrow() == 17);
            check(Double.doubleToLongBits(evaluate(overflow)) == Long.MIN_VALUE);
        }
    }

    @GameTest
    public void expressionBridge(GameTestHelper test) {
        slots();
        diagnostics();
        masks();
        new Callbacks().callbacks();
        test.succeed();
    }
}
