// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.expression;

public interface ExpressionEnvironment {
    int getBlockType(double x, double y, double z);
    int getBlockData(double x, double y, double z);
    int getBlockTypeAbs(double x, double y, double z);
    int getBlockDataAbs(double x, double y, double z);
    int getBlockTypeRel(double x, double y, double z);
    int getBlockDataRel(double x, double y, double z);
}
