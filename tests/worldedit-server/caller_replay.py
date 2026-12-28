"""Compile supplemental ABI checks once against stock and replay on a second JAR."""

import argparse
import json
import subprocess
import zipfile
from pathlib import Path

from core_replay import (
    TEST_FAMILIES,
    classpath,
    require_isolated_manifest,
    source_inventory,
)
from run import CACHE, REFERENCE, add_cli_option, digest, tool_home
from upstream.core_inputs import directory_manifest, inputs, verify
from upstream.game import game_classpath
from upstream.results import origins
from upstream.source import REVISION, checkout

SUPPLEMENTAL = ("OverrideChecks", "ChatChecks", "BuilderChecks")

ACTORS = ("LifecycleChecks", "ProxyChecks", "ToolChecks", "SelectorChecks")

OBSERVATIONS = {
    "CommonRegistryChecks": 5,
    "BundledChecks": 7,
    "LifecycleChecks": 4,
    "ProxyChecks": 9,
    "ToolChecks": 32,
    "SelectorChecks": 5,
    "RoundChecks": 7,
    "ConvexChecks": 8,
    "DefaultSelectorChecks": 8,
    "SessionStoreChecks": 6,
    "OverrideChecks": 5,
    "ChatChecks": 20,
    "BuilderChecks": 59,
    "EditSessionChecks": 133,
    "LegacyBlockChecks": 17,
    "EntityFilterChecks": 7,
    "EntityCopyChecks": 7,
    "AffineChecks": 19,
    "BlockTransformChecks": 44,
    "DelegateChecks": 1,
    "StyleChecks": 16,
    "ComponentChecks": 32,
    "PaginationChecks": 29,
    "ArgumentChecks": 23,
    "HelpChecks": 24,
    "FactoryChecks": 20,
    "PlatformChecks": 16,
    "MaskChecks": 20,
    "ConfigurationChecks": 18,
    "AssetChecks": 16,
    "ShareChecks": 7,
    "LegacyClipboardChecks": 14,
    "FileClipboardChecks": 21,
    "SchematicChecks": 12,
    "TranslationChecks": 12,
    "RegenChecks": 6,
    "DateChecks": 10,
    "TraceChecks": 8,
    "BlockMapChecks": 10,
    "SplineChecks": 15,
    "ConvolutionChecks": 65,
    "FileSelectionChecks": 10,
    "TaskChecks": 12,
    "PatternChecks": 13,
    "ItemParserChecks": 13,
    "ItemNbtChecks": 5,
    "JnbtTagChecks": 18,
    "SideEffectsChecks": 9,
    "SnapshotStreamChecks": 5,
    "EventBusChecks": 8,
    "PackedChunkChecks": 25,
    "PathChecks": 14,
    "AdapterChecks": 22,
    "StringChecks": 8,
    "ContextChecks": 16,
    "VectorChecks": 14,
    "SorterChecks": 16,
}
CHECKS = {
    "CommonRegistryChecks": [
        "com.sk89q.worldedit.registry.CommonRegistries",
        "com.sk89q.worldedit.registry.Registries",
        "com.sk89q.worldedit.registry.Registry",
        "com.sk89q.worldedit.registry.NamespacedRegistry",
        "com.sk89q.worldedit.world.biome.BiomeCategory",
        "com.sk89q.worldedit.world.biome.BiomeCategories",
        "com.sk89q.worldedit.world.block.BlockCategory",
        "com.sk89q.worldedit.world.item.ItemCategory",
        "com.sk89q.worldedit.world.fluid.FluidType",
        "com.sk89q.worldedit.world.fluid.FluidCategory",
        "com.sk89q.worldedit.world.generation.ConfiguredFeatureType",
        "com.sk89q.worldedit.world.generation.StructureType",
        "com.sk89q.worldedit.world.generation.TreeType",
        "com.sk89q.worldedit.world.generation.WorldEditTreeTypes",
    ],
    "BundledChecks": [
        "com.sk89q.worldedit.world.registry.BundledRegistries",
        "com.sk89q.worldedit.world.registry.BundledBlockRegistry",
        "com.sk89q.worldedit.world.registry.BundledBlockData",
        "com.sk89q.worldedit.world.registry.BundledBlockData$BlockEntry",
        "com.sk89q.worldedit.world.registry.BundledItemRegistry",
        "com.sk89q.worldedit.world.registry.BundledItemData",
        "com.sk89q.worldedit.world.registry.BundledItemData$ItemEntry",
        "com.sk89q.worldedit.world.registry.PassthroughBlockMaterial",
        "com.sk89q.worldedit.world.registry.PassthroughItemMaterial",
        "com.sk89q.worldedit.world.registry.BlockMaterial",
        "com.sk89q.worldedit.world.registry.ItemMaterial",
    ],
    "LifecycleChecks": [
        "com.sk89q.worldedit.util." + name
        for name in (
            "concurrency.EvenMoreExecutors",
            "lifecycle.ConstantLifecycled",
            "lifecycle.Lifecycled",
            "lifecycle.LifecycledCallbackHandler",
            "lifecycle.SimpleLifecycled",
        )
    ],
    "ProxyChecks": ["com.sk89q.worldedit.util.eventbus.EventBus"],
    "ToolChecks": [
        "com.sk89q.worldedit." + name
        for name in (
            "command.tool.BlockDataCyler",
            "command.tool.QueryTool",
            "command.tool.AreaPickaxe",
            "command.tool.FloodFillTool",
            "command.tool.FloatingTreeRemover",
            "command.tool.RecursivePickaxe",
            "command.tool.StackTool",
            "command.tool.BlockReplacer",
            "command.tool.BlockTool",
            "command.tool.DistanceWand",
            "command.tool.LongRangeBuildTool",
            "command.tool.DoubleActionBlockTool",
            "command.tool.DoubleActionTraceTool",
            "command.tool.InvalidToolBindException",
            "command.tool.NavigationWand",
            "command.tool.SelectionWand",
            "command.tool.SinglePickaxe",
            "command.tool.Tool",
            "command.tool.TraceTool",
            "event.Cancellable",
            "event.platform.BlockInteractEvent",
            "event.platform.InputType",
            "event.platform.Interaction",
            "event.platform.PlayerInputEvent",
            "event.platform.SessionIdleEvent",
        )
    ],
    "SelectorChecks": [
        "com.sk89q.worldedit.regions.selector." + name
        for name in (
            "ExtendingCuboidRegionSelector",
            "ExtendingPolygonal2DRegionSelector",
            "Polygonal2DRegionSelector",
        )
    ],
    "RoundChecks": [
        "com.sk89q.worldedit." + name
        for name in (
            "math.geom.Polygons",
            "regions.CylinderRegion",
            "regions.EllipsoidRegion",
            "regions.iterator.FlatRegionIterator",
            "regions.iterator.FlatRegion3DIterator",
            "regions.selector.CylinderRegionSelector",
            "regions.selector.EllipsoidRegionSelector",
            "regions.selector.SphereRegionSelector",
        )
    ],
    "ConvexChecks": [
        "com.sk89q.worldedit.regions." + name
        for name in (
            "ConvexPolyhedralRegion",
            "polyhedron.Edge",
            "polyhedron.Triangle",
            "selector.ConvexPolyhedralRegionSelector",
        )
    ],
    "DefaultSelectorChecks": [
        "com.sk89q.worldedit.regions.selector.RegionSelectorType"
    ],
    "SessionStoreChecks": [
        "com.sk89q.worldedit.session.storage.SessionStore",
        "com.sk89q.worldedit.session.storage.VoidStore",
        "com.sk89q.worldedit.session.storage.JsonFileSessionStore",
    ],
    "OverrideChecks": [
        "com.sk89q.worldedit.internal.util.DeprecationUtil",
        "com.sk89q.worldedit.internal.util.NonAbstractForCompatibility",
    ],
    "ChatChecks": [
        "com.sk89q.worldedit.util.formatting.text.TextComponent",
        "com.sk89q.worldedit.util.formatting.text.TranslatableComponent",
        "com.sk89q.worldedit.util.formatting.text.serializer.gson.GsonComponentSerializer",
        "com.sk89q.worldedit.util.formatting.text.serializer.gson.StyleSerializer",
    ],
    "BuilderChecks": [
        "com.sk89q.worldedit.util.formatting.component.TextComponentProducer",
        "com.sk89q.worldedit.util.formatting.component.TextUtils",
        "com.sk89q.worldedit.util.formatting.text.TextComponent",
        "com.sk89q.worldedit.util.formatting.text.TextComponent$Builder",
        "com.sk89q.worldedit.util.formatting.text.TranslatableComponent",
        "com.sk89q.worldedit.util.formatting.text.TranslatableComponent$Builder",
        "com.sk89q.worldedit.util.formatting.text.BuildableComponent",
        "com.sk89q.worldedit.util.formatting.text.ScopedComponent",
        "com.sk89q.worldedit.util.formatting.text.ComponentBuilder",
        "com.sk89q.worldedit.util.formatting.text.format.Style$Builder",
        "com.sk89q.worldedit.util.formatting.text.format.Style$Merge",
        "com.sk89q.worldedit.util.formatting.text.format.Style$Merge$Strategy",
        "com.sk89q.worldedit.util.formatting.text.serializer.gson.GsonComponentSerializer",
        "com.sk89q.worldedit.util.formatting.text.serializer.gson.StyleSerializer",
    ],
    "EditSessionChecks": [
        "com.sk89q.worldedit." + name
        for name in (
            "command.tool.BrushTool",
            "command.tool.TreePlanter",
            "function.factory.Deform",
            "function.factory.Deform$Mode",
            "regions.TransformRegion",
            "regions.selector.limit.PermissiveSelectorLimits",
            "regions.factory.RegionFactory",
            "regions.factory.CuboidRegionFactory",
            "regions.factory.CylinderRegionFactory",
            "regions.factory.FixedHeightCuboidRegionFactory",
            "regions.factory.FixedHeightCylinderRegionFactory",
            "regions.factory.SphereRegionFactory",
            "function.generator.FeatureGenerator",
            "function.generator.FloraGenerator",
            "function.generator.GardenPatchGenerator",
            "command.tool.brush.Brush",
            "command.tool.brush.ClipboardBrush",
            "command.tool.brush.CylinderBrush",
            "command.tool.brush.GravityBrush",
            "command.tool.brush.HollowCylinderBrush",
            "command.tool.brush.HollowSphereBrush",
            "command.tool.brush.SphereBrush",
            "extent.buffer.ForgetfulExtentBuffer",
            "extent.buffer.internal.BatchingExtent",
            "EditSession$ReorderMode",
            "EditSessionFactory",
            "extent.reorder.ChunkBatchingExtent",
            "extent.reorder.MultiStageReorder",
            "extent.reorder.MultiStageReorder$PlacementPriority",
            "extent.reorder.ReorderingExtent",
            "function.operation.SetBlockMap",
            "extent.world.BlockQuirkExtent",
            "extent.world.BiomeQuirkExtent",
            "function.block.ApplySideEffect",
            "MissingWorldException",
            "world.WorldUnloadedException",
            "DisallowedItemException",
            "UnknownItemException",
            "InvalidItemException",
            "function.operation.SetLocatedBlocks",
            "function.pattern.BlockPattern",
            "history.changeset.BlockOptimizedHistory",
            "util.LocatedBlock",
            "util.collection.LocatedBlockList",
            "extent.validation.BlockChangeLimiter",
            "extent.world.SideEffectExtent",
            "function.biome.BiomeReplace",
            "function.block.BlockDistributionCounter",
            "function.block.Counter",
            "function.GroundFunction",
            "function.LayerFunction",
            "function.generator.ForestGenerator",
            "function.generator.TreeGenerator",
            "function.pattern.WaterloggedRemover",
            "function.visitor.BreadthFirstSearch",
            "function.visitor.DownwardVisitor",
            "function.visitor.LayerVisitor",
            "function.visitor.NonRisingVisitor",
            "function.visitor.RecursiveVisitor",
            "regions.Regions",
            "util.TreeGenerator",
            "util.TreeGenerator$TreeType",
            "function.operation.ChangeSetExecutor",
            "regions.AbstractFlatRegion",
            "regions.AbstractRegion",
            "regions.CuboidRegion",
            "regions.NullRegion",
            "regions.Polygonal2DRegion",
            "regions.Region",
            "regions.RegionIntersection",
            "regions.RegionOperationException",
            "regions.iterator.RegionIterator",
            "function.block.Naturalizer",
            "function.block.SnowSimulator",
            "function.factory.Snow",
            "function.util.RegionOffset",
            "regions.shape.ArbitraryBiomeShape",
            "regions.shape.ArbitraryShape",
            "regions.shape.RegionShape",
            "session.request.Request",
            "session.request.RequestSelection",
            "util.Countable",
            "util.SideEffectSet",
            "world.generation.WorldEditTreeGeneration",
            "world.snapshot.SnapshotRestore",
            "world.snapshot.experimental.SnapshotRestore",
        )
    ],
    "LegacyBlockChecks": [
        "com.sk89q.worldedit.blocks." + name
        for name in (
            "LegacyBaseBlockWrapper",
            "MobSpawnerBlock",
            "SignBlock",
            "SkullBlock",
        )
    ],
    "EntityFilterChecks": [
        "com.sk89q.worldedit.command.util.CreatureButcher",
        "com.sk89q.worldedit.command.util.CreatureButcher$Flags",
        "com.sk89q.worldedit.command.util.EntityRemover",
        "com.sk89q.worldedit.command.util.EntityRemover$Type",
        "com.sk89q.worldedit.entity.metadata.EntityProperties",
        "com.sk89q.worldedit.function.EntityFunction",
    ],
    "EntityCopyChecks": [
        "com.sk89q.worldedit.function." + name
        for name in (
            "EntityFunction",
            "entity.ExtentEntityCopy",
            "visitor.EntityVisitor",
        )
    ],
    "AffineChecks": [
        "com.sk89q.worldedit.math.transform." + name
        for name in ("Transform", "AffineTransform", "CombinedTransform")
    ],
    "BlockTransformChecks": [
        "com.sk89q.worldedit.extent.transform.BlockTransformExtent",
        "com.sk89q.worldedit.math.transform.AffineTransform",
    ],
    "DelegateChecks": [
        "com.sk89q.worldedit.extent." + name
        for name in ("InputExtent", "OutputExtent", "Extent", "AbstractDelegateExtent")
    ]
    + [
        "com.sk89q.worldedit.function.operation." + name
        for name in ("Operation", "OperationQueue", "RunContext")
    ],
    "ArgumentChecks": [
        "com.sk89q.worldedit.MaxRadiusException",
        "com.sk89q.worldedit.MaxBrushRadiusException",
        "com.sk89q.worldedit.UnknownDirectionException",
    ],
    "HelpChecks": [
        "com.sk89q.worldedit.util.formatting.component.CommandListBox",
        "com.sk89q.worldedit.util.formatting.component.SideEffectBox",
        "com.sk89q.worldedit.util.formatting.component.LabelFormat",
        "com.sk89q.worldedit.util.SideEffectSet",
    ],
    "PaginationChecks": [
        "com.sk89q.worldedit.util.formatting.component." + name
        for name in (
            "PaginationBox",
            "MessageBox",
            "InvalidComponentException",
            "CodeFormat",
            "ErrorFormat",
            "SubtleFormat",
        )
    ],
    "ComponentChecks": [
        "com.sk89q.worldedit.util.kyori.Key",
        "com.sk89q.worldedit.util.kyori.Key$ParseException",
        *(
            "com.sk89q.worldedit.util.formatting.text." + name
            for name in (
                "KeybindComponent",
                "KeybindComponent$Builder",
                "SelectorComponent",
                "SelectorComponent$Builder",
                "ScoreComponent",
                "ScoreComponent$Builder",
                "BlockNbtComponent",
                "BlockNbtComponent$Builder",
                "EntityNbtComponent",
                "EntityNbtComponent$Builder",
                "StorageNbtComponent",
                "StorageNbtComponent$Builder",
                "BlockNbtComponent$Pos",
                "BlockNbtComponent$WorldPos",
                "BlockNbtComponent$LocalPos",
                "BlockNbtComponent$WorldPos$Coordinate",
                "BlockNbtComponent$WorldPos$Coordinate$Type",
                "NbtComponent",
                "NbtComponentBuilder",
                "ComponentBuilders",
                "renderer.AbstractComponentRenderer",
                "renderer.FriendlyComponentRenderer",
                "renderer.TranslatableComponentRenderer",
                "serializer.gson.GsonComponentSerializer",
                "serializer.gson.BlockNbtComponentPosSerializer",
                "serializer.gson.NameMapSerializer",
                "serializer.gson.StyleSerializer",
                "serializer.plain.PlainComponentSerializer",
            )
        ),
    ],
    "StyleChecks": [
        "com.sk89q.worldedit.util.formatting.text.serializer." + name
        for name in (
            "ComponentSerializer",
            "gson.StyleSerializer",
            "gson.GsonComponentSerializer",
        )
    ],
    "TranslationChecks": [
        "com.sk89q.worldedit.util.translation.TranslationManager",
        "com.sk89q.worldedit.util.io.file.ArchiveUnpacker",
        "com.sk89q.worldedit.util.io.ResourceLoader",
    ],
    "AssetChecks": [
        "com.sk89q.worldedit.util.asset.AssetLoader",
        "com.sk89q.worldedit.util.asset.AssetLoaders",
        "com.sk89q.worldedit.util.asset.AssetLoadTask",
        "com.sk89q.worldedit.util.asset.ImageHeightmapLoader",
        "com.sk89q.worldedit.util.asset.holder.ImageHeightmap",
    ],
    "ShareChecks": [
        "com.sk89q.worldedit.extent.clipboard.io.share." + name
        for name in (
            "BuiltInClipboardShareDestinations",
            "ClipboardShareDestination",
            "ClipboardShareDestinations",
            "ClipboardShareMetadata",
            "ShareOutputProvider",
        )
    ],
    "LegacyClipboardChecks": [
        "com.sk89q.worldedit.extent.clipboard.io.legacycompat."
        + name
        + "CompatibilityHandler"
        for name in (
            "NBT",
            "EntityNBT",
            "Pre13Hanging",
            "BannerBlock",
            "BedBlock",
            "SkullBlock",
            "NoteBlock",
            "FlowerPot",
            "Sign",
        )
    ],
    "FileClipboardChecks": [
        "com.sk89q.worldedit.extent.clipboard.io." + name
        for name in (
            "BuiltInClipboardFormat",
            "ClipboardFormat",
            "ClipboardFormats",
            "ClipboardReader",
            "ClipboardWriter",
            "MCEditSchematicReader",
            "NBTSchematicReader",
            "SchematicLoadException",
            "SpongeSchematicReader",
            "SpongeSchematicWriter",
            "sponge.ReaderUtil",
            "sponge.SpongeSchematicV1Reader",
            "sponge.SpongeSchematicV2Reader",
            "sponge.SpongeSchematicV2Writer",
            "sponge.SpongeSchematicV3Reader",
            "sponge.SpongeSchematicV3Writer",
        )
    ],
    "SchematicChecks": [
        "com.sk89q.worldedit.internal.SchematicsEventListener",
        "com.sk89q.worldedit.internal.schematic.SchematicsManager",
        "com.sk89q.worldedit.internal.schematic.backends.SchematicsBackend",
        "com.sk89q.worldedit.internal.schematic.backends.PollingSchematicsBackend",
    ],
    "RegenChecks": [
        "com.sk89q.worldedit.world.World",
        "com.sk89q.worldedit.world.NullWorld",
        "com.sk89q.worldedit.world.RegenOptions",
        "com.sk89q.worldedit.world.RegenOptions$Builder",
    ],
    "FactoryChecks": [
        "com.sk89q.worldedit.function." + name
        for name in (
            "Contextual",
            "EditContext",
            "FlatRegionMaskingFilter",
            "ItemUseFunction",
            "factory.Apply",
            "factory.ApplyLayer",
            "factory.ApplyRegion",
            "factory.BiomeFactory",
            "factory.Paint",
            "util.ChangeLimitingFilter",
            "util.FlatRegionOffset",
            "visitor.FlatRegionVisitor",
        )
    ],
    "PlatformChecks": [
        "com.sk89q.worldedit.extension.platform.AbstractPlatform",
        "com.sk89q.worldedit.util.io.WorldEditResourceLoader",
        "com.sk89q.worldedit.world.fluid.FluidCategories",
        "com.sk89q.worldedit.world.fluid.FluidCategory",
        "com.sk89q.worldedit.world.fluid.FluidType",
        "com.sk89q.worldedit.world.fluid.FluidTypes",
    ],
    "MaskChecks": [
        "com.sk89q.worldedit.function.mask.BiomeMask2D",
        "com.sk89q.worldedit.function.mask.BlockStateMask",
        "com.sk89q.worldedit.function.mask.BoundedHeightMask",
        "com.sk89q.worldedit.function.mask.MaskIntersection",
        "com.sk89q.worldedit.function.mask.MaskIntersection2D",
        "com.sk89q.worldedit.function.mask.MaskUnion",
        "com.sk89q.worldedit.function.mask.MaskUnion2D",
        "com.sk89q.worldedit.function.mask.OffsetMask",
        "com.sk89q.worldedit.function.mask.OffsetMask2D",
        "com.sk89q.worldedit.function.mask.SplatterMask",
        "com.sk89q.worldedit.function.mask.SplatterMask2D",
        "com.sk89q.worldedit.session.request.RequestExtent",
    ],
    "ConfigurationChecks": [
        "com.sk89q.worldedit.LocalConfiguration",
        "com.sk89q.worldedit.util.PropertiesConfiguration",
    ],
    "DateChecks": ["com.sk89q.worldedit.LocalSession"],
    "TraceChecks": [
        "com.sk89q.worldedit.EditSessionBuilder",
        "com.sk89q.worldedit.extent.TracingExtent",
        "com.sk89q.worldedit.extent.TracingExtent$Action",
        "com.sk89q.worldedit.event.extent.EditSessionEvent",
    ],
    "BlockMapChecks": [
        "com.sk89q.worldedit.util.collection.BlockMap",
        "com.sk89q.worldedit.internal.block.BlockStateIdAccess",
    ],
    "JnbtTagChecks": [
        "com.sk89q.jnbt." + name
        for name in (
            "CompoundTag",
            "CompoundTagBuilder",
            "LinBusConverter",
            "ListTag",
            "ListTagBuilder",
            "NamedTag",
            "NBTConstants",
            "NBTInputStream",
            "NBTOutputStream",
            "NBTUtils",
            "Tag",
            "EndTag",
            "ByteTag",
            "ShortTag",
            "IntTag",
            "LongTag",
            "FloatTag",
            "DoubleTag",
            "StringTag",
            "ByteArrayTag",
            "IntArrayTag",
            "LongArrayTag",
        )
    ]
    + [
        "com.sk89q.worldedit.world.DataException",
        "com.sk89q.worldedit.world.storage.InvalidFormatException",
    ],
    "FileSelectionChecks": [
        "com.sk89q.worldedit.util.io.file.FilenameException",
        "com.sk89q.worldedit.util.io.file.InvalidFilenameException",
        "com.sk89q.worldedit.util.io.file.FilenameResolutionException",
        "com.sk89q.worldedit.util.io.file.FileSelectionAbortedException",
    ],
    "TaskChecks": [
        "com.sk89q.worldedit.util.task.AbstractTask",
        "com.sk89q.worldedit.util.task.FutureForwardingTask",
        "com.sk89q.worldedit.util.task.SimpleSupervisor",
        "com.sk89q.worldedit.util.task.Supervisor",
        "com.sk89q.worldedit.util.task.Task",
        "com.sk89q.worldedit.util.task.Task$State",
        "com.sk89q.worldedit.util.task.TaskStateComparator",
        "com.sk89q.worldedit.util.task.progress.Progress",
        "com.sk89q.worldedit.util.task.progress.ProgressIterator",
        "com.sk89q.worldedit.util.task.progress.ProgressObservable",
    ],
    "PatternChecks": [
        "com.sk89q.worldedit.extension.factory.PatternFactory",
        "com.sk89q.worldedit.extension.factory.parser.pattern.BlockCategoryPatternParser",
        "com.sk89q.worldedit.extension.factory.parser.pattern.ClipboardPatternParser",
        "com.sk89q.worldedit.extension.factory.parser.pattern.RandomPatternParser",
        "com.sk89q.worldedit.extension.factory.parser.pattern.RandomStatePatternParser",
        "com.sk89q.worldedit.extension.factory.parser.pattern.SingleBlockPatternParser",
        "com.sk89q.worldedit.extension.factory.parser.pattern.TypeOrStateApplyingPatternParser",
        "com.sk89q.worldedit.extent.buffer.ExtentBuffer",
        "com.sk89q.worldedit.function.pattern.AbstractExtentPattern",
        "com.sk89q.worldedit.function.pattern.AbstractPattern",
        "com.sk89q.worldedit.function.pattern.ClipboardPattern",
        "com.sk89q.worldedit.function.pattern.ExtentBufferedCompositePattern",
        "com.sk89q.worldedit.function.pattern.ExtentPattern",
        "com.sk89q.worldedit.function.pattern.RandomPattern",
        "com.sk89q.worldedit.function.pattern.RandomStatePattern",
        "com.sk89q.worldedit.function.pattern.RepeatingExtentPattern",
        "com.sk89q.worldedit.function.pattern.StateApplyingPattern",
        "com.sk89q.worldedit.function.pattern.TypeApplyingPattern",
    ],
    "ItemParserChecks": [
        "com.sk89q.worldedit.extension.factory.ItemFactory",
        "com.sk89q.worldedit.extension.factory.parser.DefaultItemParser",
    ],
    "ItemNbtChecks": [
        "com.sk89q.worldedit.blocks.BaseItem",
        "com.sk89q.worldedit.blocks.BaseItemStack",
        "com.sk89q.worldedit.entity.BaseEntity",
        "com.sk89q.worldedit.world.entity.EntityType",
        "com.sk89q.worldedit.world.NbtValued",
        "com.sk89q.worldedit.world.block.BlockTypes",
        "com.sk89q.worldedit.world.entity.EntityTypes",
        "com.sk89q.worldedit.world.item.ItemTypes",
    ],
    "SplineChecks": [
        "com.sk89q.worldedit.math.interpolation." + name
        for name in (
            "Interpolation",
            "Node",
            "LinearInterpolation",
            "KochanekBartelsInterpolation",
            "ReparametrisingInterpolation",
        )
    ],
    "ConvolutionChecks": [
        "com.sk89q.worldedit.math.convolution." + name
        for name in ("GaussianKernel", "LinearKernel", "HeightMapFilter", "Kernel")
    ],
    "SnapshotStreamChecks": [
        "com.sk89q.worldedit.util.time.SnapshotDateTimeParser",
        "com.sk89q.worldedit.util.time.FileNameDateTimeParser",
        "com.sk89q.worldedit.util.time.ModificationDateTimeParser",
        "com.sk89q.worldedit.world.snapshot.experimental.fs.FileSystemSnapshotDatabase",
        "com.sk89q.worldedit.util.io.ForwardSeekableInputStream",
        "com.sk89q.worldedit.world.storage.LegacyChunkStore",
        "com.sk89q.worldedit.world.storage.McRegionReader",
        "com.sk89q.worldedit.world.storage.McRegionChunkStore",
        "com.sk89q.worldedit.world.storage.FileMcRegionChunkStore",
        "com.sk89q.worldedit.world.storage.FileLegacyChunkStore",
        "com.sk89q.worldedit.world.storage.ZippedMcRegionChunkStore",
        "com.sk89q.worldedit.world.storage.ZippedLegacyChunkStore",
        "com.sk89q.worldedit.world.storage.MissingWorldException",
        "com.sk89q.worldedit.world.storage.NBTConversions",
        "com.sk89q.worldedit.world.snapshot.SnapshotRepository",
        "com.sk89q.worldedit.world.snapshot.Snapshot",
        "com.sk89q.worldedit.world.snapshot.SnapshotDateParser",
        "com.sk89q.worldedit.world.snapshot.ModificationTimerParser",
        "com.sk89q.worldedit.world.snapshot.YYMMDDHHIISSParser",
        "com.sk89q.worldedit.world.snapshot.InvalidSnapshotException",
        "com.sk89q.worldedit.world.snapshot.experimental.fs.FolderSnapshot",
    ],
    "SideEffectsChecks": [
        "com.sk89q.worldedit.util." + name
        for name in ("SideEffect", "SideEffect$State", "SideEffectSet")
    ],
    "EventBusChecks": [
        "com.sk89q.worldedit.command.util.SuggestionHelper",
        "com.sk89q.worldedit.event.Event",
        "com.sk89q.worldedit.event.AbstractCancellable",
        "com.sk89q.worldedit.event.Cancellable",
        "com.sk89q.worldedit.event.platform.CommandEvent",
        "com.sk89q.worldedit.event.platform.CommandSuggestionEvent",
        "com.sk89q.worldedit.internal.command.FullStringSuggestion",
        "com.sk89q.worldedit.registry.Registry",
        "com.sk89q.worldedit.registry.NamespacedRegistry",
    ]
    + [
        "com.sk89q.worldedit.util.eventbus." + name
        for name in (
            "EventBus",
            "EventHandler",
            "EventHandler$Priority",
            "Subscribe",
            "MethodEventHandler",
            "MethodHandleEventHandler",
        )
    ],
    "SorterChecks": [
        "com.sk89q.worldedit.math.BlockVector3",
        "com.sk89q.worldedit.internal.util.RegionOptimizedVectorSorter",
    ],
    "VectorChecks": [
        "com.sk89q.worldedit.math." + name
        for name in (
            "BitMath",
            "BlockVector2",
            "BlockVector3",
            "MathUtils",
            "RegionOptimizedChunkComparator",
            "RegionOptimizedComparator",
            "Vector2",
            "Vector3",
        )
    ],
    "PackedChunkChecks": ["com.sk89q.worldedit.world.chunk.PackedIntArrayReader"],
    "PathChecks": [
        "com.sk89q.worldedit.util.io.file.MorePaths",
        "com.sk89q.worldedit.util.io.file.SafeFiles",
        "com.sk89q.worldedit.util.io.file.AttributeTarget",
    ],
    "AdapterChecks": [
        "com.sk89q.worldedit.util.Enums",
        "com.sk89q.worldedit.util.GuavaUtil",
        "com.sk89q.worldedit.util.function.IOFunction",
        "com.sk89q.worldedit.util.function.IORunnable",
        "com.sk89q.worldedit.util.collection.MoreStreams",
        "com.sk89q.worldedit.util.collection.DoubleArrayList",
        "com.sk89q.worldedit.util.collection.DoubleArrayList$Entry",
        "com.sk89q.worldedit.util.collection.DoubleArrayList$ForwardEntryIterator",
        "com.sk89q.worldedit.util.collection.DoubleArrayList$ReverseEntryIterator",
        "com.sk89q.worldedit.util.function.LevenshteinDistance",
        "com.sk89q.worldedit.util.WeightedChoice",
        "com.sk89q.worldedit.world.biome.Biomes",
        "com.sk89q.worldedit.util.gson.GsonUtil",
        "com.sk89q.worldedit.util.gson.BlockVectorAdapter",
        "com.sk89q.worldedit.util.gson.VectorAdapter",
        "com.sk89q.worldedit.util.WeightedChoice$Choice",
    ],
    "StringChecks": ["com.sk89q.util.StringUtil"],
    "ContextChecks": ["com.sk89q.worldedit.internal.util.LogManagerCompat"]
    + [
        "com.sk89q.minecraft.util.commands." + name
        for name in (
            "CommandContext",
            "CommandLocals",
            "SuggestionContext",
            "CommandException",
        )
    ],
}


def check_runtime(report, dependencies, game):
    engines = [
        row
        for row in dependencies
        if row[0].startswith(TEST_FAMILIES)
        and not row[0].startswith("error_prone_annotations-")
    ]
    if report.get("candidate_runtime") != engines + game:
        raise ValueError("Candidate replay uses a different runtime")


def read_artifact(directory, pristine, stock, *, game=None, source=False):
    report = json.loads((directory / "tests.json").read_text())
    jar = directory / "worldedit.jar"
    surface = directory / "surface.json"
    if (
        report["source"] != REVISION
        or report["jar"] != digest(jar, "sha512")
        or report["surface"] != digest(surface)
        or any(report[key] != value for key, value in pristine.items())
    ):
        raise ValueError(f"Modified or incompatible replay at {directory}")
    if stock and (report["jar"] != REFERENCE or report["issues"]):
        raise ValueError("Use a passing, pinned stock core replay")
    if source or stock:
        if "candidate_runtime" in report:
            raise ValueError("A Java reference cannot use the candidate runtime")
    else:
        if not game:
            raise ValueError("Missing verified candidate game libraries")
        check_runtime(report, pristine["dependencies"], game)
    return jar, report["jar"], set(json.loads(surface.read_text()))


def verify_manifest(jar, *, stock):
    # The pinned distribution advertises optional scripting and archive
    # libraries in adjacent directories. They must remain absent in this run.
    with zipfile.ZipFile(jar) as archive:
        names = [
            name
            for name in archive.namelist()
            if name.upper() == "META-INF/MANIFEST.MF"
        ]
        if not names and not stock:
            return
        if len(names) != 1:
            raise ValueError("Unexpected distribution manifest")
        manifest = archive.read(names[0]).decode()
    lines = []
    for line in manifest.splitlines():
        if line.startswith(" ") and lines:
            lines[-1] += line[1:]
        else:
            lines.append(line)
    entries = [line for line in lines if line.lower().startswith("class-path:")]
    if not entries and not stock:
        return
    expected = [
        prefix + library + ".jar"
        for library in ("truezip", "truevfs", "js")
        for prefix in ("", "WorldEdit/", "../", "../WorldEdit/")
    ]
    if len(entries) != 1 or entries[0].split()[1:] != expected:
        raise ValueError("Unexpected distribution classpath")
    if any((jar.parent / name).exists() for name in expected):
        raise ValueError("Optional distribution libraries must be absent")


def windows_jvm(java):
    settings = subprocess.run(
        [java / "bin/java", "-XshowSettings:properties", "-version"],
        capture_output=True,
        text=True,
        check=True,
        timeout=30,
    )
    names = [
        line.partition("=")[2].strip()
        for line in settings.stderr.splitlines()
        if line.strip().startswith("os.name =")
    ]
    if len(names) != 1:
        raise ValueError("Missing or ambiguous managed JVM host")
    return names[0].startswith("Windows")


# Check origins for partially implemented owners without claiming their entire public surface.
ORIGINS_ONLY = {
    "ComponentChecks": ["com.sk89q.worldedit.internal.command.CommandUtil"],
    "PlatformChecks": ["com.sk89q.worldedit.extension.platform.PlatformManager"],
    "ConfigurationChecks": ["com.sk89q.worldedit.coremc.internal.CoreMcConfiguration"],
    "SchematicChecks": [
        "com.sk89q.worldedit.WorldEdit",
        "com.sk89q.worldedit.extension.platform.PlatformManager",
    ],
    "AssetChecks": [
        "com.sk89q.worldedit.WorldEdit",
        "com.sk89q.worldedit.extension.platform.PlatformManager",
    ],
    "TranslationChecks": [
        "com.sk89q.worldedit.WorldEdit",
        "com.sk89q.worldedit.extension.platform.Platform",
        "com.sk89q.worldedit.extension.platform.PlatformManager",
        "com.sk89q.worldedit.util.formatting.WorldEditText",
    ],
    "TaskChecks": ["com.sk89q.worldedit.WorldEdit"],
    "FileSelectionChecks": [
        "com.sk89q.worldedit.WorldEdit",
        "com.sk89q.worldedit.LocalConfiguration",
    ],
    "TraceChecks": [
        "com.sk89q.worldedit.util.collection.BlockMap",
        "com.sk89q.worldedit.EditSession",
        "com.sk89q.worldedit.LocalSession",
    ],
    "CommonRegistryChecks": ["com.sk89q.worldedit.extension.platform.PlatformManager"],
    "DefaultSelectorChecks": [
        "com.sk89q.worldedit.LocalSession",
        "com.sk89q.worldedit.world.NullWorld",
    ],
    "SessionStoreChecks": [
        "com.sk89q.worldedit.LocalSession",
        "com.sk89q.worldedit.regions.selector.RegionSelectorType",
    ],
    "LifecycleChecks": ["com.sk89q.worldedit.extension.platform.PlatformManager"],
    "ProxyChecks": [
        "com.sk89q.worldedit.extension.platform.PlatformManager",
        "com.sk89q.worldedit.extension.platform.PlayerProxy",
        "com.sk89q.worldedit.session.SessionManager",
    ],
    "ToolChecks": [
        "com.sk89q.worldedit.LocalSession",
        "com.sk89q.worldedit.WorldEdit",
        "com.sk89q.worldedit.extension.platform.PlatformManager",
        "com.sk89q.worldedit.session.SessionManager",
        "com.sk89q.worldedit.event.platform.ConfigurationLoadEvent",
    ],
    "EventBusChecks": ["com.sk89q.worldedit.internal.command.CommandUtil"],
    "ArgumentChecks": [
        "com.sk89q.worldedit.WorldEdit",
        "com.sk89q.worldedit.LocalConfiguration",
        "com.sk89q.worldedit.util.Direction",
    ],
    "HelpChecks": ["com.sk89q.worldedit.util.formatting.WorldEditText"],
    "ChatChecks": [
        "com.sk89q.worldedit.util.formatting.text.Component",
        "com.sk89q.worldedit.util.formatting.text.format.Style",
    ],
    "BuilderChecks": [
        "com.sk89q.worldedit.util.formatting.text.Component",
        "com.sk89q.worldedit.util.formatting.text.ComponentBuilders",
        "com.sk89q.worldedit.util.formatting.text.format.Style",
        "com.sk89q.worldedit.util.formatting.text.renderer.TranslatableComponentRenderer",
    ],
    "EditSessionChecks": [
        "com.sk89q.worldedit.EditSession",
        "com.sk89q.worldedit.LocalSession",
    ],
}


def check_output(name, lines, loaded, *, windows):
    expected = OBSERVATIONS[name] + (3 if windows and name == "PathChecks" else 0)
    required = set(CHECKS[name]).union(ORIGINS_ONLY.get(name, ()))
    if len(lines) != expected or not required.issubset(loaded):
        raise ValueError(f"Incomplete caller run for {name}")


def check_declarations(name, original, candidate):
    for cls in CHECKS[name]:
        prefix = cls.replace(".", "/") + " "
        expected = {line for line in original if line.startswith(prefix)}
        actual = {line for line in candidate if line.startswith(prefix)}
        if not expected or actual != expected:
            raise ValueError(f"Public declarations differ for {cls}")


# Only API owners whose exercised implementation must delegate to Rust.
# Ordinary record and JNBT view classes may be equivalent JVM bytecode.
EXPORTS = {
    "PlatformChecks": ("PlatformSelection", "PlatformManager"),
    "MaskChecks": ("Splatter", "SplatterMask"),
    "LegacyClipboardChecks": ("LegacyBlocks", "BedBlockCompatibilityHandler"),
    "FileClipboardChecks": ("SchematicStreams", "SpongeSchematicV3Writer"),
    "SchematicChecks": ("SchematicPaths", "SchematicsManager"),
    "AssetChecks": ("AssetColors", "ImageHeightmap"),
    "CommonRegistryChecks": ("PlatformSelection", "PlatformManager"),
    "BundledChecks": ("StateLayout", "BundledRegistries"),
    "LifecycleChecks": ("PlatformSelection", "PlatformManager"),
    "ProxyChecks": ("PlatformSelection", "PlatformManager"),
    "ToolChecks": ("EventDispatch", "PlatformManager"),
    "SelectorChecks": ("SelectionEdges", "ExtendingPolygonal2DRegionSelector"),
    "RoundChecks": ("RoundGeometry", "CylinderRegion"),
    "ConvexChecks": ("HullPlanes", "ConvexPolyhedralRegion"),
    "ChatChecks": ("StyleFormat", "StyleSerializer"),
    "BuilderChecks": ("StyleFormat", "StyleSerializer"),
    "EditSessionChecks": ("RestoreOrder", "experimental.SnapshotRestore"),
    "FileSelectionChecks": ("FileNames", "WorldEdit"),
    "TranslationChecks": ("PlatformSelection", "PlatformManager"),
    "TaskChecks": ("TaskProgress", "progress.Progress"),
    "PatternChecks": ("PatternSampling", "RandomPattern"),
    "ItemParserChecks": ("ItemArguments", "DefaultItemParser"),
    "JnbtTagChecks": ("NbtText", "CompoundTag"),
    "EntityFilterChecks": ("EntityFilters", "EntityRemover$Type"),
    "EntityCopyChecks": ("EntityValues", "ExtentEntityCopy"),
    "AffineChecks": ("AffineValues", "AffineTransform"),
    "BlockTransformChecks": ("AffineValues", "BlockTransformExtent"),
    "PaginationChecks": ("ChatLayout", "MessageBox"),
    "ArgumentChecks": ("CommandArguments", "WorldEdit"),
    "HelpChecks": ("SideEffects", "SideEffectBox"),
    "StyleChecks": ("StyleFormat", "StyleSerializer"),
    "ComponentChecks": ("StyleFormat", "StyleSerializer"),
    "DateChecks": ("DateQuery", "LocalSession"),
    "TraceChecks": ("BlockMapIndex", "BlockMap"),
    "BlockMapChecks": ("BlockMapIndex", "BlockMap"),
    "SplineChecks": ("CurveMath", "KochanekBartelsInterpolation"),
    "ConvolutionChecks": ("Convolution", "Kernel"),
    "SideEffectsChecks": ("SideEffects", "SideEffectSet"),
    "EventBusChecks": ("EventDispatch", "EventBus"),
    "ContextChecks": ("LegacyArguments", "CommandContext"),
    "AdapterChecks": ("Strings", "LevenshteinDistance"),
    "StringChecks": ("Strings", "StringUtil"),
    "SorterChecks": ("VectorSort", "RegionOptimizedVectorSorter"),
    "VectorChecks": ("ScalarMath", "MathUtils"),
    "SnapshotStreamChecks": ("SnapshotStorage", "LegacyChunkStore"),
    "PackedChunkChecks": ("PackedSections", "PackedIntArrayReader"),
}
# The first native call can precede the operation whose export we require.
FIRST_EXPORT = {
    "LegacyClipboardChecks": "PlatformSelection",
    "FileClipboardChecks": "PlatformSelection",
    "SchematicChecks": "PlatformSelection",
    "BundledChecks": "SideEffects",
    "ProxyChecks": "EventDispatch",
    "ToolChecks": "PlatformSelection",
    "SelectorChecks": "RegionGeometry",
    "EditSessionChecks": "SideEffects",
    "EntityCopyChecks": "AffineValues",
}
MOD_ID = "rustedit"
BRIDGE = "dev.rustfabric.examples.rustedit.NativeBridge"


def check_native_owners(name, pair, stock, candidate):
    export, adapter = EXPORTS[name]
    required = {BRIDGE, f"dev.rustfabric.worldedit.{export}"}
    if name == "ToolChecks":
        required.add("dev.rustfabric.worldedit.MiningPlan")
        required.add("dev.rustfabric.worldedit.CycleChoice")
        required.add("dev.rustfabric.worldedit.TreeWalk")
    if name == "AssetChecks":
        required.add("dev.rustfabric.worldedit.FileNames")
        required.add("dev.rustfabric.worldedit.PlatformSelection")
    if name == "EditSessionChecks":
        required.add("dev.rustfabric.worldedit.EditGeometry")
        required.add("dev.rustfabric.worldedit.BlockMapIndex")
        required.add("dev.rustfabric.worldedit.GravityColumns")
        required.add("dev.rustfabric.worldedit.EditPaths")
        required.add("dev.rustfabric.worldedit.ShellProbe")
        required.add("dev.rustfabric.worldedit.SoilLayers")
        required.add("dev.rustfabric.worldedit.FloodTraversal")
        required.add("dev.rustfabric.worldedit.WeatherColumns")
        required.add("dev.rustfabric.worldedit.MorphPlan")
        required.add("dev.rustfabric.worldedit.Expressions")
        required.add("dev.rustfabric.worldedit.FormulaSpace")
        required.add("dev.rustfabric.worldedit.LegacyKeys")
        required.add("dev.rustfabric.worldedit.GenerationRows")
        required.add("dev.rustfabric.worldedit.GardenRows")
        required.add("dev.rustfabric.worldedit.PatternSampling")
        required.add("dev.rustfabric.worldedit.RegionResize")
        required.add("dev.rustfabric.worldedit.ShapePages")
        required.add("dev.rustfabric.worldedit.PlacementOrder")
        required.add("dev.rustfabric.worldedit.VectorSort")
    if name == "PatternChecks":
        required.add("dev.rustfabric.worldedit.PatternTokens")
    if name == "ItemParserChecks":
        required.update(
            ("dev.rustfabric.worldedit.NbtText", "dev.rustfabric.worldedit.LegacyKeys")
        )
    if name == "EventBusChecks":
        required.add("dev.rustfabric.worldedit.SuggestionRanges")
    if name in ("RoundChecks", "ConvexChecks"):
        required.add("dev.rustfabric.worldedit.RegionGeometry")
    if name in FIRST_EXPORT:
        required.add(f"dev.rustfabric.worldedit.{FIRST_EXPORT[name]}")
    if required.intersection(pair["stock"]["loaded"]) or not required.issubset(
        pair["candidate"]["loaded"]
    ):
        raise ValueError(f"Expected candidate-only native export for {name}")
    owners = [*CHECKS[name], *ORIGINS_ONLY.get(name, ())]
    (owner,) = [cls for cls in owners if cls.endswith("." + adapter)]
    path = owner.replace(".", "/") + ".class"
    with zipfile.ZipFile(stock) as old, zipfile.ZipFile(candidate) as new:
        if old.read(path) == new.read(path):
            raise ValueError(f"Candidate retained the stock implementation of {owner}")
    return export


def check_blocked(name, status, output, marker):
    """A broken classpath, unrelated exception or successful fallback must fail."""
    export = "dev.rustfabric.worldedit." + FIRST_EXPORT.get(name, EXPORTS[name][0])
    check_rejection(
        f"dev.rustfabric.worldedit.replay.{name}",
        export,
        status,
        output,
        marker,
        # These first call Rust inside a platform event handler.
        wrapped=name
        in (
            "CommonRegistryChecks",
            "LifecycleChecks",
            "ToolChecks",
            "TranslationChecks",
            "PlatformChecks",
            "LegacyClipboardChecks",
            "FileClipboardChecks",
            "SchematicChecks",
        ),
    )


def check_rejection(main_class, export, status, output, marker, *, wrapped=False):
    lines = output.splitlines()
    frames = [
        line.strip()[3:].partition("(")[0]
        for line in lines
        if line.strip().startswith("at ")
    ]
    prefix = "Caused by: " if wrapped else 'Exception in thread "main" '
    failure = prefix + f"java.lang.LinkageError: Cannot load {MOD_ID} for "
    if (
        status != 1
        or not any(line.startswith(failure) for line in lines)
        or f"Caused by: java.nio.file.FileAlreadyExistsException: {marker}" not in lines
        or f"{BRIDGE}.load" not in frames
        or f"{BRIDGE}$Library.extract" not in frames
        or not any(frame.startswith(export + ".") for frame in frames)
        or f"{main_class}.main" not in frames
    ):
        raise ValueError(f"Expected native cache rejection for {main_class}")


def run(
    java,
    output,
    classes,
    dependencies,
    artifact,
    name,
    windows,
    *,
    cache,
    blocked=False,
):
    main_class = "dev.rustfabric.worldedit.replay." + name
    status, text, loaded = launch(
        java,
        output,
        classes,
        dependencies,
        artifact,
        main_class,
        cache,
        blocked=blocked,
    )
    lines = [line for line in text.splitlines() if line.startswith("RF_RESULT ")]
    if blocked:
        check_blocked(name, status, text, cache / MOD_ID)
    else:
        check_output(name, lines, loaded, windows=windows)
    return {"lines": lines, "jar": artifact[1], "loaded": loaded}


def launch(
    java, output, classes, dependencies, artifact, main_class, cache, *, blocked=False
):
    jar, checksum, _ = artifact
    output.mkdir(parents=True)
    if blocked:
        cache.mkdir()
        marker = cache / MOD_ID
        marker.touch(exist_ok=False)
    log = output / "launch.log"
    with log.open("w") as stream:
        process = subprocess.run(
            [
                java / "bin/java",
                "-ea",
                "-Xcheck:jni",
                "--enable-native-access=ALL-UNNAMED",
                "-Xlog:class+load=info:file=classes-%p.log:level,tags",
                f"-Drustfabric.cache={cache}",
                "-cp",
                classpath([classes, jar, *dependencies]),
                main_class,
            ],
            cwd=output,
            stdin=subprocess.DEVNULL,
            stdout=stream,
            stderr=subprocess.STDOUT,
            check=not blocked,
            timeout=60,
        )
    text = log.read_text()
    loaded = origins(output, jar, [classes], candidate=checksum != REFERENCE)
    if digest(jar, "sha512") != checksum:
        raise ValueError(f"Artifact changed during {main_class}")
    return process.returncode, text, loaded


def selection(check, supplemental):
    if supplemental:
        return SUPPLEMENTAL
    return list(
        dict.fromkeys(check or (name for name in CHECKS if name not in SUPPLEMENTAL))
    )


def compile_callers(java, classes, names, paths):
    root = Path(__file__).resolve().parent / "upstream"
    sources = [
        (root if name in SUPPLEMENTAL or name in ACTORS else root / "callers")
        / (name + ".java")
        for name in names
    ]
    subprocess.run(
        [
            java / "bin/javac",
            "-proc:none",
            "-Xlint:all,-path",
            "-Werror",
            "-cp",
            classpath(paths),
            "-d",
            classes,
            *sources,
        ],
        check=True,
    )
    if "HelpChecks" in names:
        # The panel requests US labels while the process speaks French. Supply
        # a deliberately different ordering so accidental locale fallback fails.
        resources = classes / "com/sk89q/worldedit/util/formatting"
        resources.mkdir(parents=True, exist_ok=True)
        with (resources / "parser_fr_FR.properties").open(
            "x", encoding="utf-8"
        ) as file:
            file.write(
                "worldedit.sideeffect.entity_ai=ZuluFR\nworldedit.sideeffect.lighting=AdaFR\n"
            )
    return directory_manifest(classes)


def execute(args):
    source = checkout(args.source, args.offline)
    _, pristine = source_inventory(args.baseline)
    paths = inputs(source, args.baseline / "worldedit-core/test")
    verify(paths, pristine)
    dependencies = paths[2]
    stock = read_artifact(args.stock.resolve(), pristine, True)
    game = game_classpath(args.shared_server_cache)
    game_inputs = [[path.name, digest(path)] for path in game]
    candidate = read_artifact(
        args.candidate.resolve(), pristine, False, game=game_inputs
    )
    if stock[1] == candidate[1]:
        raise ValueError("Choose a different candidate JAR")
    verify_manifest(stock[0], stock=True)
    require_isolated_manifest(candidate[0])
    java = tool_home("java", args.offline, args.cli)
    windows = windows_jvm(java)
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=False)
    selected = selection(args.check, args.supplemental)
    classes = output / "callers"
    compiled = compile_callers(java, classes, selected, [stock[0], *dependencies])
    results = {}
    for name in selected:
        check_declarations(name, stock[2], candidate[2])
        pair = {}
        for label, artifact in (("stock", stock), ("candidate", candidate)):
            pair[label] = run(
                java,
                output / name / label,
                classes,
                dependencies if label == "stock" else game,
                artifact,
                name,
                windows,
                # NativeBridge verifies the extracted library digest on every load.
                cache=output / "natives" / label,
            )
            if compiled != directory_manifest(classes):
                raise ValueError("Caller bytecode changed")
        if pair["stock"]["lines"] != pair["candidate"]["lines"]:
            raise ValueError(f"Caller output differs for {name}")
        if name in EXPORTS:
            pair["candidate"]["export"] = check_native_owners(
                name, pair, stock[0], candidate[0]
            )
            if args.check_native:
                target = output / name / "blocked"
                run(
                    java,
                    target,
                    classes,
                    game,
                    candidate,
                    name,
                    windows,
                    cache=target / "cache",
                    blocked=True,
                )
                if compiled != directory_manifest(classes):
                    raise ValueError("Caller bytecode changed")
                pair["candidate"]["blocked_native"] = True
        if name == "BuilderChecks":
            # Stock callers prove one direction. A new overload or covariant return
            # can also cause the candidate compiler to emit a stock-incompatible call.
            reverse = output / "reverse-callers"
            bytecode = compile_callers(java, reverse, [name], [candidate[0], *game])
            back = run(
                java,
                output / name / "reverse",
                reverse,
                dependencies,
                stock,
                name,
                windows,
                cache=output / "natives" / "stock",
            )
            if (
                bytecode != directory_manifest(reverse)
                or back["lines"] != pair["stock"]["lines"]
            ):
                raise ValueError(f"Reverse replay differs for {name}")
            pair["reverse"] = {**back, "callers": bytecode}
        results[name] = pair
        print(name, "matched", len(pair["stock"]["lines"]), "observations")
    verify(paths, pristine)
    if game_inputs != [[path.name, digest(path)] for path in game]:
        raise ValueError("Candidate game libraries changed during replay")
    report = {
        "source": REVISION,
        "callers": compiled,
        "results": results,
        "candidate_runtime": game_inputs,
    }
    (output / "callers.json").write_text(json.dumps(report, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    add_cli_option(parser)
    parser.add_argument("--source", type=Path, default=CACHE / REVISION)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--stock", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument(
        "--shared-server-cache",
        type=Path,
        help="Use a prepared private server cache for candidate game libraries",
    )
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--check", action="append", choices=CHECKS)
    group.add_argument(
        "--supplemental",
        action="store_true",
        help="Run the separate override, chat and builder compatibility checks",
    )
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument(
        "--check-native",
        action="store_true",
        help="Replay native callers in a fresh process with a blocked extraction directory",
    )
    parser.add_argument("--offline", action="store_true")
    execute(parser.parse_args())


if __name__ == "__main__":
    main()
