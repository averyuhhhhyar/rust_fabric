// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit.event.platform;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.event.Event;
import java.util.Objects;

public class ConfigurationLoadEvent extends Event {
    private final LocalConfiguration configuration;

    public ConfigurationLoadEvent(LocalConfiguration configuration) {
        this.configuration = Objects.requireNonNull(configuration);
    }

    public LocalConfiguration getConfiguration() { return configuration; }
}
