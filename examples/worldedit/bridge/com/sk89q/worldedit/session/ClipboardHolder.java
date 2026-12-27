// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.session;

import com.sk89q.worldedit.extent.Extent;
import com.sk89q.worldedit.extent.clipboard.Clipboard;
import com.sk89q.worldedit.math.transform.Identity;
import com.sk89q.worldedit.math.transform.Transform;
import java.util.Objects;

/** Keep paste orientation separate from the original clipboard extent. */
public class ClipboardHolder {
    private final Clipboard clipboard;
    private Transform transform = new Identity();

    public ClipboardHolder(Clipboard clipboard) { this.clipboard = Objects.requireNonNull(clipboard); }

    public Clipboard getClipboard() { return clipboard; }
    public Transform getTransform() { return transform; }
    public void setTransform(Transform transform) { this.transform = Objects.requireNonNull(transform); }
    public PasteBuilder createPaste(Extent target) { return new PasteBuilder(this, target); }
}
