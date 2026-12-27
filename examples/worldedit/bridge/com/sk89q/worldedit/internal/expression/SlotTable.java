// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal.expression;

import java.util.Collections;
import java.util.HashMap;
import java.util.LinkedHashSet;
import java.util.Map;
import java.util.Optional;
import java.util.OptionalDouble;

public class SlotTable {
    final double[] storage;
    private final Map<String, LocalSlot> slots = new HashMap<>();

    SlotTable(String[] arguments, String locals) {
        // Rust assigns one index per distinct parameter, then one per local.
        // A local remains absent until execution reaches its first assignment.
        var names = new LinkedHashSet<String>();
        Collections.addAll(names, arguments);
        int count = names.size();
        if (!locals.isEmpty()) Collections.addAll(names, locals.split(","));
        storage = new double[Math.multiplyExact(names.size(), 2)];
        int index = 0;
        for (String name : names) {
            var variable = new LocalSlot.Variable(storage, index * 2);
            if (index < count) variable.setValue(0);
            slots.put(name, variable);
            index++;
        }
        slots.put("e", new LocalSlot.Constant(Math.E));
        slots.put("pi", new LocalSlot.Constant(Math.PI));
        slots.put("true", new LocalSlot.Constant(1));
        slots.put("false", new LocalSlot.Constant(0));
    }

    public Optional<LocalSlot> getSlot(String name) {
        LocalSlot slot = slots.get(name);
        if (slot instanceof LocalSlot.Variable variable && !variable.present()) return Optional.empty();
        return Optional.ofNullable(slot);
    }

    public boolean containsSlot(String name) {
        return getSlot(name).isPresent();
    }

    public Optional<LocalSlot.Variable> getVariable(String name) {
        return getSlot(name).filter(LocalSlot.Variable.class::isInstance).map(LocalSlot.Variable.class::cast);
    }

    public OptionalDouble getSlotValue(String name) {
        LocalSlot slot = getSlot(name).orElse(null);
        return slot == null ? OptionalDouble.empty() : OptionalDouble.of(slot.value());
    }
}
