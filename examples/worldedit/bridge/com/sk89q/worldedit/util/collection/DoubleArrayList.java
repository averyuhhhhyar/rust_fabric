// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util.collection;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.ListIterator;
import java.util.Map;

/** Parallel key and value lists. Entries are immutable snapshots created on iteration. */
public class DoubleArrayList<A, B> implements Iterable<Map.Entry<A, B>> {
    private final ArrayList<A> keys = new ArrayList<>();
    private final ArrayList<B> values = new ArrayList<>();
    private final boolean reversed;

    public DoubleArrayList(boolean reversed) { this.reversed = reversed; }

    public void put(A key, B value) {
        keys.add(key);
        values.add(value);
    }

    public int size() { return keys.size(); }

    public void clear() {
        keys.clear();
        values.clear();
    }

    @Override public Iterator<Map.Entry<A, B>> iterator() { return iterator(reversed); }

    public Iterator<Map.Entry<A, B>> iterator(boolean reverse) {
        return reverse
                ? new ReverseEntryIterator<>(keys.listIterator(size()), values.listIterator(size()))
                : new ForwardEntryIterator<>(keys.iterator(), values.iterator());
    }

    public class ForwardEntryIterator<T extends Map.Entry<A, B>> implements Iterator<Map.Entry<A, B>> {
        private final Iterator<A> first;
        private final Iterator<B> second;

        public ForwardEntryIterator(Iterator<A> first, Iterator<B> second) {
            this.first = first;
            this.second = second;
        }

        @Override public boolean hasNext() { return first.hasNext(); }
        @Override public Map.Entry<A, B> next() { return new Entry<>(first.next(), second.next()); }
        @Override public void remove() { throw new UnsupportedOperationException(); }
    }

    public class ReverseEntryIterator<T extends Map.Entry<A, B>> implements Iterator<Map.Entry<A, B>> {
        private final ListIterator<A> first;
        private final ListIterator<B> second;

        public ReverseEntryIterator(ListIterator<A> first, ListIterator<B> second) {
            this.first = first;
            this.second = second;
        }

        @Override public boolean hasNext() { return first.hasPrevious(); }
        @Override public Map.Entry<A, B> next() { return new Entry<>(first.previous(), second.previous()); }
        @Override public void remove() { throw new UnsupportedOperationException(); }
    }

    public class Entry<C, D> implements Map.Entry<A, B> {
        private final A key;
        private final B value;

        private Entry(A key, B value) {
            this.key = key;
            this.value = value;
        }

        @Override public A getKey() { return key; }
        @Override public B getValue() { return value; }
        @Override public B setValue(B value) { throw new UnsupportedOperationException(); }
    }
}
