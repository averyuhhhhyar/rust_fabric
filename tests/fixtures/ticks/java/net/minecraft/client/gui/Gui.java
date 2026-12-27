package net.minecraft.client.gui;

import net.minecraft.client.gui.screens.Screen;

public final class Gui {
    public Screen screen;
    public int reads;
    public Runnable onRead;

    public Screen screen() {
        ++reads;
        var value = screen;
        var callback = onRead;
        onRead = null;
        if (callback != null) callback.run();
        return value;
    }
}
