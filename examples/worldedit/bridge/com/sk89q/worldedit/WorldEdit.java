// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

package com.sk89q.worldedit;

import com.google.common.util.concurrent.ListeningExecutorService;
import com.sk89q.worldedit.entity.Player;
import com.sk89q.worldedit.event.platform.BlockInteractEvent;
import com.sk89q.worldedit.event.platform.InputType;
import com.sk89q.worldedit.event.platform.Interaction;
import com.sk89q.worldedit.event.platform.PlayerInputEvent;
import com.sk89q.worldedit.extension.factory.BlockFactory;
import com.sk89q.worldedit.extension.factory.ItemFactory;
import com.sk89q.worldedit.extension.factory.MaskFactory;
import com.sk89q.worldedit.extension.factory.PatternFactory;
import com.sk89q.worldedit.extension.platform.Actor;
import com.sk89q.worldedit.extension.platform.Capability;
import com.sk89q.worldedit.extension.platform.Locatable;
import com.sk89q.worldedit.extension.platform.PlatformManager;
import com.sk89q.worldedit.internal.SchematicsEventListener;
import com.sk89q.worldedit.internal.schematic.SchematicsManager;
import com.sk89q.worldedit.internal.util.LogManagerCompat;
import com.sk89q.worldedit.math.BlockVector3;
import com.sk89q.worldedit.session.SessionManager;
import com.sk89q.worldedit.util.Direction;
import com.sk89q.worldedit.util.Location;
import com.sk89q.worldedit.util.asset.AssetLoaders;
import com.sk89q.worldedit.util.eventbus.EventBus;
import com.sk89q.worldedit.util.io.file.FilenameException;
import com.sk89q.worldedit.util.task.SimpleSupervisor;
import com.sk89q.worldedit.util.task.Supervisor;
import com.sk89q.worldedit.util.translation.TranslationManager;
import com.sk89q.worldedit.world.World;
import dev.rustfabric.worldedit.CommandArguments;
import java.io.File;
import java.nio.file.Path;
import java.util.Locale;
import org.apache.logging.log4j.Logger;

/** One event bus and platform registry per WorldEdit class loader. */
public final class WorldEdit {
    public static final Logger logger = LogManagerCompat.getLogger();
    private static final Direction[] DIRECTIONS = Direction.values();
    private static final WorldEdit INSTANCE = new WorldEdit();

    private final EventBus eventBus = new EventBus();
    private final Supervisor supervisor = new SimpleSupervisor();
    private final PlatformManager platformManager = new PlatformManager(this);
    @SuppressWarnings("deprecation")
    private final EditSessionFactory editSessionFactory = new EditSessionFactory.EditSessionFactoryImpl(this);
    private final SessionManager sessions = new SessionManager(this);
    private AssetLoaders assets;
    private SchematicsManager schematics;

    private final BlockFactory blockFactory = new BlockFactory(this);
    private final ItemFactory itemFactory = new ItemFactory(this);
    private final MaskFactory maskFactory = new MaskFactory(this);
    private final PatternFactory patternFactory = new PatternFactory(this);

    private WorldEdit() {}

    public static WorldEdit getInstance() { return INSTANCE; }
    public static String getVersion() { return Version.VALUE; }

    private static final class Version {
        static final String VALUE = WorldEditManifest.load().getWorldEditVersion();
    }

    public BlockFactory getBlockFactory() { return blockFactory; }
    public ItemFactory getItemFactory() { return itemFactory; }
    public MaskFactory getMaskFactory() { return maskFactory; }
    public PatternFactory getPatternFactory() { return patternFactory; }
    public SessionManager getSessionManager() { return sessions; }
    public EventBus getEventBus() { return eventBus; }
    public Supervisor getSupervisor() { return supervisor; }
    /** Defer image services and filesystem setup until an asset consumer exists. */
    public AssetLoaders getAssetLoaders() {
        synchronized (platformManager) {
            if (assets == null) {
                assets = new AssetLoaders(this);
                var events = platformManager.getPreferred(Capability.CONFIGURATION).events();
                events.onInvalidated(assets, (service, owner) -> service.uninit());
                events.onNewValue(assets, (service, owner) -> service.init());
            }
            return assets;
        }
    }

    public SchematicsManager getSchematicsManager() {
        synchronized (platformManager) {
            if (schematics == null) {
                schematics = new SchematicsManager(this);
                eventBus.register(new SchematicsEventListener());
                var preferred = platformManager.getPreferred(Capability.CONFIGURATION);
                preferred.events().onInvalidated(schematics, (manager, owner) -> manager.uninit());
                if (preferred.isValid()) schematics.init();
            }
            return schematics;
        }
    }

    public TranslationManager getTranslationManager() {
        return platformManager.queryCapability(Capability.CONFIGURATION).getTranslationManager();
    }

    /** @deprecated Mappings initialize lazily. Retained for existing callers. */
    @Deprecated(forRemoval = true)
    public void loadMappings() {}

    public PlatformManager getPlatformManager() { return platformManager; }
    public LocalConfiguration getConfiguration() { return platformManager.getConfiguration(); }
    public ListeningExecutorService getExecutorService() { return platformManager.getExecutorService(); }

    public void checkMaxRadius(double radius) throws MaxRadiusException {
        if (CommandArguments.exceeds(getConfiguration().maxRadius, radius)) throw new MaxRadiusException();
    }

    public void checkMaxBrushRadius(double radius) throws MaxBrushRadiusException {
        if (CommandArguments.exceeds(getConfiguration().maxBrushRadius, radius)) {
            throw new MaxBrushRadiusException();
        }
    }

    public Path getWorkingDirectoryPath(String path) {
        Path child = Path.of(path);
        return child.isAbsolute() ? child : getConfiguration().getWorkingDirectoryPath().resolve(path);
    }

    @Deprecated
    public File getWorkingDirectoryFile(String path) { return getWorkingDirectoryPath(path).toFile(); }

    public File getSafeSaveFile(Actor actor, File dir, String name, String defaultExt, String... extensions)
            throws FilenameException {
        return FileSelection.select(this, actor, dir, name, defaultExt, extensions, true);
    }

    public File getSafeOpenFile(Actor actor, File dir, String name, String defaultExt, String... extensions)
            throws FilenameException {
        return FileSelection.select(this, actor, dir, name, defaultExt, extensions, false);
    }

    public BlockVector3 getDirection(Player player, String input) throws UnknownDirectionException {
        return direction(player, input, false);
    }

    public BlockVector3 getDiagonalDirection(Player player, String input) throws UnknownDirectionException {
        return direction(player, input, true);
    }

    private static BlockVector3 direction(Player player, String input, boolean diagonal)
            throws UnknownDirectionException {
        String name = input.toLowerCase(Locale.ROOT);
        int code = name.length() > 9 ? -1 : CommandArguments.bearing(name.toCharArray());
        if (code < 0) throw new UnknownDirectionException(name);
        Direction direction;
        if (code < DIRECTIONS.length) {
            direction = DIRECTIONS[code];
        } else {
            if (player == null) throw new UnknownDirectionException("Only a player can use relative directions");
            // The parser biases offsets by 360 so even left (-90) cannot alias an enum ordinal.
            int yaw = code - 360;
            direction = player.getCardinalDirection(yaw);
            if (yaw == 180 && direction.isUpright()) {
                direction = direction == Direction.UP ? Direction.DOWN : Direction.UP;
            }
        }
        if (direction.isCardinal() || direction.isUpright() || (diagonal && direction.isOrdinal())) {
            return direction.toBlockVector();
        }
        throw new UnknownDirectionException(direction.name());
    }

    /** @deprecated Prefer {@link #newEditSessionBuilder()}. */
    @Deprecated
    public EditSessionFactory getEditSessionFactory() { return editSessionFactory; }

    public EditSessionBuilder newEditSessionBuilder() { return new EditSessionBuilder(eventBus); }

    public EditSession newEditSession(World world) {
        return newEditSessionBuilder().world(world).build();
    }

    public <A extends Actor & Locatable> EditSession newEditSession(A actor) {
        return newEditSessionBuilder().locatableActor(actor).build();
    }

    public void flushBlockBag(Actor actor, EditSession edit) {
        var bag = edit.getBlockBag();
        if (bag != null) bag.flushChanges();
        var missing = edit.popMissingBlocks();
        if (missing.isEmpty()) return;
        var message = com.sk89q.worldedit.util.formatting.text.TextComponent.builder().append("Missing these blocks: ");
        var rows = missing.entrySet().iterator();
        while (rows.hasNext()) {
            var entry = rows.next();
            message.append(entry.getKey().getRichName()).append(" [Amt: ").append(entry.getValue().toString()).append("]");
            if (rows.hasNext()) message.append(", ");
        }
        actor.printError(message.build());
    }

    public boolean handleArmSwing(Player player) { return input(player, InputType.PRIMARY); }
    public boolean handleRightClick(Player player) { return input(player, InputType.SECONDARY); }

    private boolean input(Player player, InputType type) {
        var event = new PlayerInputEvent(player, type);
        eventBus.post(event);
        return event.isCancelled();
    }

    @Deprecated
    public boolean handleBlockLeftClick(Player player, Location clicked) {
        return handleBlockLeftClick(player, clicked, null);
    }

    @Deprecated
    public boolean handleBlockRightClick(Player player, Location clicked) {
        return handleBlockRightClick(player, clicked, null);
    }

    public boolean handleBlockLeftClick(Player player, Location clicked, Direction face) {
        return block(player, clicked, face, Interaction.HIT);
    }

    public boolean handleBlockRightClick(Player player, Location clicked, Direction face) {
        return block(player, clicked, face, Interaction.OPEN);
    }

    private boolean block(Player player, Location clicked, Direction face, Interaction interaction) {
        var event = new BlockInteractEvent(player, clicked, face, interaction);
        eventBus.post(event);
        return event.isCancelled();
    }
}
