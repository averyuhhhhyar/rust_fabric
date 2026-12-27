// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit;

import java.lang.management.ManagementFactory;
import java.util.concurrent.TimeUnit;

/** A bounded selection of the JVM metrics from SystemInfoReport. */
public final class RuntimeReport {
    private RuntimeReport() {}

    public static String system() {
        var runtime = Runtime.getRuntime();
        var vm = ManagementFactory.getRuntimeMXBean();
        var os = ManagementFactory.getOperatingSystemMXBean();
        var loader = ManagementFactory.getClassLoadingMXBean();
        int mb = 1 << 20;
        return String.join("\n",
            "Java: " + property("java.vendor") + " " + property("java.version")
                + " (" + property("java.vendor.url") + ")",
            "Operating System: " + property("os.name") + " " + property("os.version")
                + " (" + property("os.arch") + ")",
            "Available Processors: " + runtime.availableProcessors(),
            "Free Memory: " + runtime.freeMemory() / mb + " MB",
            "Max Memory: " + runtime.maxMemory() / mb + " MB",
            "Total Memory: " + runtime.totalMemory() / mb + " MB",
            "System Load Average: " + os.getSystemLoadAverage(),
            "Java Uptime: " + TimeUnit.MILLISECONDS.toMinutes(vm.getUptime()) + " minutes",
            "Virtual Machine: ",
            "\tName: " + property("java.vm.name"),
            "\tVendor: " + property("java.vm.vendor"),
            "\tVersion: " + property("java.vm.version"),
            "Specification: ",
            "\tName: " + property("java.vm.specification.name"),
            "\tVendor: " + property("java.vm.specification.vendor"),
            "\tVersion: " + property("java.vm.specification.version"),
            "Class Loader: ",
            "\tLoaded Class Count: " + loader.getLoadedClassCount(),
            "\tTotal Loaded Class Count: " + loader.getTotalLoadedClassCount(),
            "\tUnloaded Class Count: " + loader.getUnloadedClassCount(),
            "Threads: " + ManagementFactory.getThreadMXBean().getThreadCount());
    }

    private static String property(String name) {
        String value = System.getProperty(name, "");
        if (value.length() > 256) return "(omitted)";
        return value.replace('\r', ' ').replace('\n', ' ');
    }
}
