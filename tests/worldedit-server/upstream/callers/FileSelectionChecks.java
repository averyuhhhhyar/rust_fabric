// SPDX-License-Identifier: GPL-3.0-or-later
package dev.rustfabric.worldedit.replay;

import com.sk89q.worldedit.LocalConfiguration;
import com.sk89q.worldedit.WorldEdit;
import com.sk89q.worldedit.event.platform.PlatformReadyEvent;
import com.sk89q.worldedit.event.platform.PlatformUnreadyEvent;
import com.sk89q.worldedit.event.platform.PlatformsRegisteredEvent;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.NoCapablePlatformException;
import com.sk89q.worldedit.extension.platform.Platform;
import com.sk89q.worldedit.extension.platform.Preference;
import com.sk89q.worldedit.util.formatting.text.TranslatableComponent;
import com.sk89q.worldedit.util.io.file.ArchiveUnpacker;
import com.sk89q.worldedit.util.io.file.FileSelectionAbortedException;
import com.sk89q.worldedit.util.io.file.FilenameException;
import com.sk89q.worldedit.util.io.file.FilenameResolutionException;
import com.sk89q.worldedit.util.io.file.InvalidFilenameException;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.registry.BundledRegistries;
import java.io.File;
import java.io.IOException;
import java.lang.reflect.Proxy;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Locale;
import java.util.Map;

/** Select names in a fresh, private directory. Neither lookup nor a dialog may write the file. */
public final class FileSelectionChecks {
    private final WorldEdit api = WorldEdit.getInstance();
    private final Path root = Path.of("test files").toAbsolutePath();
    private final File dir = root.toFile();
    private final List<String> prompts = new ArrayList<>();
    private File selection;

    private static void record(String label, Object result) {
        System.out.println("RF_RESULT " + label + " " + result);
    }

    private String name(File selected) {
        assert selected.isAbsolute() && selected.toPath().startsWith(root);
        return root.relativize(selected.toPath()).toString().replace(File.separatorChar, '/');
    }

    private String rejected(String input) throws Exception {
        try {
            throw new AssertionError(api.getSafeOpenFile(null, dir, input, "schem"));
        } catch (InvalidFilenameException | FilenameResolutionException failure) {
            assert failure.getFilename().equals(input);
            return failure.getClass().getSimpleName() + ":" + ((TranslatableComponent) failure.getRichMessage()).key();
        }
    }

    private void names() throws Exception {
        assert !api.getConfiguration().allowSymlinks;
        record("suffix", List.of(name(api.getSafeSaveFile(null, dir, "my folder/1 + 2", "txt")),
            name(api.getSafeSaveFile(null, dir, "tile.SchEM", "schem")),
            name(api.getSafeSaveFile(null, dir, "a.txt", "dat", "txt")),
            name(api.getSafeSaveFile(null, dir, "a.", "dat")),
            name(api.getSafeSaveFile(null, dir, "notes.md", null))));
        assert Files.notExists(root);
        Files.createDirectory(root);
        Path old = Files.writeString(root.resolve("first.txt"), "old", StandardOpenOption.CREATE_NEW);
        Path preferred = Files.createFile(root.resolve("first.dat"));
        record("preference", List.of(
            name(api.getSafeOpenFile(null, dir, "first", "txt", "dat")),
            name(api.getSafeOpenFile(null, dir, "first", "dat", "txt")),
            name(api.getSafeOpenFile(null, dir, "first", "absent", "txt", "dat")),
            name(api.getSafeOpenFile(null, dir, "first", null, "txt", "dat"))));
        record("missing", List.of(name(api.getSafeOpenFile(null, dir, "next", "txt", "dat", "csv")),
            name(api.getSafeOpenFile(null, dir, "next", "txt", (String[]) null)),
            name(api.getSafeOpenFile(null, dir, "next", "txt", (String) null))));
        record("invalid", List.of(rejected("😺"), rejected("x=y"), rejected("#"), rejected("")));
        record("outside", rejected("../other"));
        assert Files.readString(old).equals("old") && Files.size(preferred) == 0;
        try (var children = Files.list(root)) {
            assert children.count() == 2;
        }
    }

    private void dialogs() throws Exception {
        var actor = (Actor) Proxy.newProxyInstance(Actor.class.getClassLoader(), new Class<?>[]{Actor.class},
            (self, method, args) -> {
                assert method.getName().equals("openFileOpenDialog") || method.getName().equals("openFileSaveDialog");
                prompts.add(method.getName() + ":" + Arrays.toString((String[]) args[0]));
                return selection;
            });
        selection = root.resolve("dialog choice").toFile();
        record("dialogs", List.of(name(api.getSafeSaveFile(actor, dir, "#", "txt", "dat", "csv")),
            name(api.getSafeOpenFile(actor, dir, "#", "txt", (String) null))));
        assert !selection.exists();
        selection = null;
        try {
            throw new AssertionError(api.getSafeOpenFile(actor, dir, "#", "txt"));
        } catch (FileSelectionAbortedException cancelled) {
            assert cancelled.getFilename().isEmpty();
            record("cancelled", cancelled.getMessage());
        }
        selection = root.resolveSibling("elsewhere").toFile();
        try {
            throw new AssertionError(api.getSafeSaveFile(actor, dir, "#", "txt", "txt"));
        } catch (FilenameResolutionException denied) {
            assert denied.getFilename().equals("#");
            record("denied", denied.getMessage());
        }
        record("prompts", prompts);
    }

    @SuppressWarnings("deprecation")
    private static void messages() {
        FilenameException plain = new InvalidFilenameException("name");
        assert plain.getMessage() == null && plain.getRichMessage() == null;
        record("messages", List.of(plain.getFilename(), new FileSelectionAbortedException("stop").getMessage(),
            new InvalidFilenameException("n", "reason").getMessage(),
            new FilenameResolutionException("p", "resolution").getMessage()));
    }

    private void run() throws Exception {
        try {
            throw new AssertionError(api.getSafeSaveFile(null, dir, "x", "txt"));
        } catch (NoCapablePlatformException missing) {
            assert missing.getMessage().contains("CONFIGURATION");
        }
        var platform = platform();
        api.getPlatformManager().register(platform);
        try {
            api.getEventBus().post(new PlatformsRegisteredEvent());
            api.getEventBus().post(new PlatformReadyEvent(platform));
            names();
            dialogs();
            messages();
        } finally {
            api.getEventBus().post(new PlatformUnreadyEvent(platform));
            api.getPlatformManager().unregister(platform);
        }
    }

    public static void main(String[] args) throws Exception {
        Locale.setDefault(Locale.US);
        new FileSelectionChecks().run();
    }

    // Load the reference translation implementation in the original product only.
    private static final class Messages {
        static Object get() throws IOException {
            var root = Path.of("translations");
            return new TranslationManager(new ArchiveUnpacker(root.resolve("archives")), root::resolve);
        }
    }

    private static Platform platform() {
        var config = new LocalConfiguration() {
            @Override public void load() {}
        };
        return (Platform) Proxy.newProxyInstance(Platform.class.getClassLoader(), new Class<?>[]{Platform.class},
            (self, method, args) -> switch (method.getName()) {
                case "getVersion", "getPlatformVersion" -> "1";
                case "getPlatformName", "id", "toString" -> "test:files";
                case "getCapabilities" -> Map.of(Capability.CONFIGURATION, Preference.NORMAL,
                    Capability.WORLD_EDITING, Preference.NORMAL);
                case "getConfiguration" -> config;
                case "getRegistries" -> BundledRegistries.getInstance();
                case "getTranslationManager" -> Messages.get();
                case "hashCode" -> System.identityHashCode(self);
                case "equals" -> self == args[0];
                default -> throw new AssertionError(method);
            });
    }
}
