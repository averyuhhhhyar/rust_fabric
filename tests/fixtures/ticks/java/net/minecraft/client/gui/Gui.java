package net.minecraft.client.gui;

import net.minecraft.client.gui.screens.Screen;

public final class Gui {
    public Screen screen;
    public int reads;
    public Screen screen() { ++reads; return screen; }
}
