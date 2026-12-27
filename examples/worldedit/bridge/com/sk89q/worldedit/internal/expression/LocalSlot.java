// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.expression;

/** A named value in the expression's slot table. */
public interface LocalSlot {
    double value();

    record Constant(double value) implements LocalSlot {
        @Override
        public String toString() {
            return String.valueOf(value);
        }
    }

    final class Variable implements LocalSlot {
        private final double[] storage;
        private final int offset;

        public Variable(double value) {
            this(new double[2], 0);
            setValue(value);
        }

        Variable(double[] storage, int offset) {
            this.storage = storage;
            this.offset = offset;
        }

        boolean present() {
            return storage[offset + 1] != 0;
        }

        public void setValue(double value) {
            storage[offset] = value;
            storage[offset + 1] = 1;
        }

        @Override
        public double value() {
            return storage[offset];
        }

        @Override
        public String toString() {
            return String.valueOf(value());
        }
    }
}
