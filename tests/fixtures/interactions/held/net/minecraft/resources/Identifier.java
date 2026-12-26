package net.minecraft.resources;

public record Identifier(String key) {
    public static Identifier tryParse(String text) {
        return text.indexOf(' ') < 0 ? new Identifier(text) : null;
    }
}
