// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.internal;

import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.ConfigurationLoadEvent;
import com.sk89q.worldedit.util.eventbus.Subscribe;

public class SchematicsEventListener {
    @Subscribe
    public void onConfigLoad(ConfigurationLoadEvent event) {
        WorldEdit.getInstance().getSchematicsManager().init();
    }
}
