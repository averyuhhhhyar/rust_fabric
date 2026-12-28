// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.math.interpolation;

import com.sk89q.worldedit.math.Vector3;

public class Node {
    private Vector3 position;
    private double bias;
    private double tension;
    private double continuity;

    public Node() { this(Vector3.ZERO); }
    public Node(Vector3 position) { this.position = position; }

    public Node(Node other) {
        this(other.position);
        bias = other.bias;
        tension = other.tension;
        continuity = other.continuity;
    }

    public Vector3 getPosition() { return position; }
    public void setPosition(Vector3 value) { position = value; }
    public double getBias() { return bias; }
    public void setBias(double value) { bias = value; }
    public double getTension() { return tension; }
    public void setTension(double value) { tension = value; }
    public double getContinuity() { return continuity; }
    public void setContinuity(double value) { continuity = value; }
}
