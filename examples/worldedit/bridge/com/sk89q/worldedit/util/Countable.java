// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.util;

/** Mutable row shared by a distribution counter and its callers. */
public class Countable<T> implements Comparable<Countable<T>> {
    private T id;
    private int amount;

    public Countable(T id, int amount) {
        this.id = id;
        this.amount = amount;
    }

    public T getID() { return id; }
    public void setID(T id) { this.id = id; }
    public int getAmount() { return amount; }
    public void setAmount(int amount) { this.amount = amount; }
    public void decrement() { amount--; }
    public void increment() { amount++; }
    @Override public int compareTo(Countable<T> other) { return Integer.compare(amount, other.amount); }
}
