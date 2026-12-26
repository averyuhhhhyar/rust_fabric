package net.minecraft.resources;

public record Identifier(String name) {
    @Override public String toString() { return name; }
}
