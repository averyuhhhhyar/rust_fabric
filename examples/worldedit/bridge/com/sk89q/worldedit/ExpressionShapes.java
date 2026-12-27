// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.sk89q.worldedit.extent.InputExtent;
import com.sk89q.worldedit.function.pattern.Pattern;
import com.sk89q.worldedit.internal.expression.Expression;
import com.sk89q.worldedit.internal.expression.ExpressionTimeoutException;
import com.sk89q.worldedit.internal.expression.LocalSlot.Variable;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.math.Vector3;
import com.sk89q.worldedit.math.transform.Transform;
import com.sk89q.worldedit.regions.Region;
import com.sk89q.worldedit.regions.shape.ArbitraryBiomeShape;
import com.sk89q.worldedit.regions.shape.ArbitraryShape;
import com.sk89q.worldedit.regions.shape.WorldEditExpressionEnvironment;
import com.sk89q.worldedit.world.biome.BiomeType;
import com.sk89q.worldedit.world.block.BaseBlock;
import com.sk89q.worldedit.world.registry.LegacyMapper;
import java.util.ArrayList;

/** Adapt live JVM transforms and world callbacks to the Rust expression evaluator. */
final class ExpressionShapes {
    private final WorldEditExpressionEnvironment environment;
    private final Transform inverse;
    private int timeouts;

    private ExpressionShapes(EditSession edit, Transform transform, Expression expression) {
        environment = new WorldEditExpressionEnvironment(edit, transform);
        expression.setEnvironment(environment);
        inverse = transform.inverse();
    }

    private Vector3 input(Vector3 world) {
        environment.setCurrentBlock(world);
        return inverse.apply(world);
    }

    static Expression xyz(String code) {
        var expression = Expression.compile(code, "x", "y", "z");
        expression.optimize();
        return expression;
    }

    private static Variable required(Expression expression, String name) {
        return expression.getSlots().getVariable(name).orElseThrow(() ->
                new IllegalStateException("Expression is missing required variable: " + name));
    }

    static int blocks(EditSession edit, Region region, Transform transform, Pattern pattern, Expression expression,
            boolean hollow, int timeout) throws MaxChangedBlocksException {
        required(expression, "x");
        required(expression, "y");
        required(expression, "z");
        var type = required(expression, "type");
        var data = required(expression, "data");
        var context = new ExpressionShapes(edit, transform, expression);
        var shape = new ArbitraryShape(region) {
            @Override protected BaseBlock getMaterial(int x, int y, int z, BaseBlock fallback) {
                var p = context.input(Vector3.at(x, y, z));
                try {
                    var legacy = LegacyMapper.getInstance().getLegacyFromBlock(fallback.toImmutableState());
                    int id = legacy == null ? -1 : legacy[0];
                    int meta = legacy == null || legacy.length < 2 ? -1 : legacy[1];
                    if (expression.evaluate(new double[] {p.x(), p.y(), p.z(), id, meta}, timeout) <= 0) return null;
                    int newId = (int) type.value();
                    int newMeta = (int) data.value();
                    if (newId == id && newMeta == meta) return fallback;
                    var state = LegacyMapper.getInstance().getBlockFromLegacy(newId, newMeta);
                    return state == null ? fallback : state.toBaseBlock();
                } catch (ExpressionTimeoutException ignored) {
                    context.timeouts++;
                    return null;
                }
            }
        };
        int changed = shape.generate(edit, pattern, hollow);
        if (context.timeouts > 0) {
            throw new ExpressionTimeoutException(String.format(
                    "%d blocks changed. %d blocks took too long to evaluate (increase with //timeout).",
                    changed, context.timeouts));
        }
        return changed;
    }

    static int biomes(EditSession edit, Region region, Transform transform, BiomeType biome, Expression expression,
            boolean hollow, int timeout) {
        var context = new ExpressionShapes(edit, transform, expression);
        var shape = new ArbitraryBiomeShape(region) {
            @Override protected BiomeType getBiome(int x, int y, int z, BiomeType fallback) {
                var p = context.input(Vector3.at(x, y, z));
                try {
                    return expression.evaluate(new double[] {p.x(), p.y(), p.z()}, timeout) <= 0 ? null : fallback;
                } catch (ExpressionTimeoutException ignored) {
                    context.timeouts++;
                    return null;
                } catch (Exception failure) {
                    System.getLogger(EditSession.class.getName()).log(System.Logger.Level.WARNING,
                            "Failed to create shape", failure);
                    return null;
                }
            }
        };
        int changed = shape.generate(edit, biome, hollow);
        if (context.timeouts > 0) {
            throw new ExpressionTimeoutException(String.format(
                    "%d biomes changed. %d biomes took too long to evaluate (increase time with //timeout)",
                    changed, context.timeouts));
        }
        return changed;
    }

    private record Pending(BlockVector3 position, BaseBlock material) {}

    static int deform(EditSession edit, Region region, Transform target, Expression expression, int timeout,
            InputExtent source, Transform transform) throws MaxChangedBlocksException {
        var slots = expression.getSlots();
        var x = slots.getVariable("x").orElseThrow(IllegalStateException::new);
        var y = slots.getVariable("y").orElseThrow(IllegalStateException::new);
        var z = slots.getVariable("z").orElseThrow(IllegalStateException::new);
        var context = new ExpressionShapes(edit, target, expression);
        // The source can alias the destination. Finish all reads before the
        // first write, preserving duplicate positions and the full block tags.
        var pending = new ArrayList<Pending>();
        for (var position : region) {
            var p = context.input(position.toVector3());
            expression.evaluate(new double[] {p.x(), p.y(), p.z()}, timeout);
            var sample = transform.apply(Vector3.at(x.value(), y.value(), z.value())).add(0.5, 0.5, 0.5);
            pending.add(new Pending(position, source.getFullBlock(sample.toBlockPoint())));
        }
        int changed = 0;
        for (var entry : pending) {
            if (edit.setBlock(entry.position(), entry.material())) changed++;
        }
        return changed;
    }
}
