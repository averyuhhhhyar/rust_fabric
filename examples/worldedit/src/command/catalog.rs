// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Brigadier strips the first slash. The strings below are Piston literals,
//! which may themselves start with another slash.
use super::{
    Handler, Runner, Spec, clipboard, distribution, generation, history, liquid, navigation,
    nearby, region, schematic, selection, tool, utility,
};

macro_rules! command {
    ([$($literal:literal),+], $permission:literal $(| $alternative:literal)*, $usage:literal, $run:path) => {
        command!([$($literal),+], $permission $(| $alternative)*, $usage, @Parsed($run))
    };
    ([$($literal:literal),+], $permission:literal $(| $alternative:literal)*, $usage:literal, @$mode:ident($run:path)) => {
        Spec {
            literals: &[$($literal),+],
            permissions: if $permission.is_empty() {&[]} else {
                &[concat!("worldedit:",$permission),$(concat!("worldedit:",$alternative)),*]
            },
            usage: $usage,
            flags: super::arguments::FlagRules::from_usage($usage),
            handler: Handler::Run(Runner::$mode($run)),
        }
    }
}

macro_rules! group {
    ([$($literal:literal),+], $permission:literal $(| $alternative:literal)*, $usage:literal, $children:expr) => {
        Spec {
            literals: &[$($literal),+],
            permissions: if $permission.is_empty() {&[]} else {
                &[concat!("worldedit:",$permission),$(concat!("worldedit:",$alternative)),*]
            },
            usage: $usage,
            flags: super::arguments::FlagRules::from_usage($usage),
            handler: Handler::Group($children),
        }
    }
}

const BRUSHES: &[Spec] = &[
    command!(
        ["butcher", "kill"],
        "brush.butcher",
        "[-abfgnprtw] [radius]",
        tool::brush::equip
    ),
    command!(
        ["heightmap"],
        "brush.heightmap",
        "[-efr] <imageName> [radius] [intensity]",
        tool::brush::equip
    ),
    command!(
        ["morph"],
        "brush.morph",
        "[brushSize] [minErodeFaces] [numErodeIterations] [minDilateFaces] [numDilateIterations]",
        tool::brush::equip
    ),
    command!(["erode"], "brush.morph", "[brushSize]", tool::brush::equip),
    command!(["dilate"], "brush.morph", "[brushSize]", tool::brush::equip),
    command!(
        ["raise"],
        "brush.raise",
        "<shape> [radius]",
        tool::brush::equip
    ),
    command!(
        ["lower"],
        "brush.lower",
        "<shape> [radius]",
        tool::brush::equip
    ),
    command!(
        ["deform"],
        "brush.deform",
        "[-or] <shape> [radius] [expression]",
        tool::brush::equip
    ),
    command!(
        ["forest"],
        "brush.forest",
        "<shape> [radius] [density] <type>",
        tool::brush::equip
    ),
    command!(
        ["feature"],
        "brush.feature",
        "<shape> [radius] [density] <type>",
        tool::brush::equip
    ),
    command!(
        ["smooth"],
        "brush.smooth",
        "[radius] [iterations] [mask]",
        tool::brush::equip
    ),
    command!(
        ["snowsmooth"],
        "brush.snowsmooth",
        "[radius] [iterations] [-l <snowBlockCount>] [-m <mask>]",
        tool::brush::equip
    ),
    command!(
        ["snow"],
        "brush.snow",
        "[-s] <shape> [radius]",
        tool::brush::equip
    ),
    command!(
        ["splatter", "splat"],
        "brush.splatter",
        "<pattern> [radius] [decay]",
        tool::brush::equip
    ),
    command!(
        ["clipboard", "copy"],
        "brush.clipboard",
        "[-abeov] [-m <sourceMask>]",
        tool::brush::equip
    ),
    command!(
        ["biome"],
        "brush.biome",
        "[-c] <shape> [radius] <biomeType>",
        tool::brush::equip
    ),
    command!(
        ["set"],
        "brush.set",
        "<shape> [radius] <pattern>",
        tool::brush::equip
    ),
    command!(
        ["apply"],
        "brush.apply",
        "<shape> [radius] set <pattern>",
        tool::brush::equip
    ),
    command!(
        ["paint"],
        "brush.paint",
        "<shape> [radius] [density] set <pattern>",
        tool::brush::equip
    ),
    command!(
        ["cylinder", "cyl", "c"],
        "brush.cylinder",
        "[-h] <pattern> [radius] [height]",
        tool::brush::equip
    ),
    command!(
        ["extinguish", "ex"],
        "brush.ex",
        "[radius]",
        tool::brush::equip
    ),
    command!(
        ["gravity", "grav"],
        "brush.gravity",
        "[radius] [-h <height>]",
        tool::brush::equip
    ),
    command!(["none", "unbind"], "", "", tool::brush::unbind),
    command!(
        ["sphere", "s"],
        "brush.sphere",
        "[-h] <pattern> [radius]",
        tool::brush::equip
    ),
];
const PICKAXES: &[Spec] = &[
    command!(["single"], "superpickaxe", "", tool::pickaxe::select),
    command!(
        ["area"],
        "superpickaxe.area",
        "<range>",
        tool::pickaxe::select
    ),
    command!(
        ["recursive", "recur"],
        "superpickaxe.recursive",
        "<range>",
        tool::pickaxe::select
    ),
];

const TOOLS: &[Spec] = &[
    command!(["info"], "tool.info", "", tool::bind),
    command!(["tree"], "tool.tree", "[type]", tool::bind),
    command!(["deltree"], "tool.deltree", "", tool::bind),
    command!(
        ["lrbuild"],
        "tool.lrbuild",
        "<primary> <secondary>",
        tool::bind
    ),
    command!(["cycler"], "tool.data-cycler", "", tool::bind),
    command!(["farwand"], "tool.farwand", "", tool::bind),
    command!(["repl"], "tool.replacer", "<pattern>", tool::bind),
    command!(["stacker"], "tool.stack", "[range] [mask]", tool::bind),
    command!(
        ["floodfill", "flood"],
        "tool.flood-fill",
        "<pattern> <range>",
        tool::bind
    ),
    command!(["none", "unbind"], "", "", tool::bind),
    command!(["selwand"], "setwand", "", tool::bind),
    command!(["navwand"], "setwand", "", tool::bind),
];

const SNAPSHOTS: &[Spec] = &[
    command!(
        ["after"],
        "snapshots.restore",
        "<date>",
        super::snapshot::by_date
    ),
    command!(
        ["before"],
        "snapshots.restore",
        "<date>",
        super::snapshot::by_date
    ),
    command!(
        ["list"],
        "snapshots.list",
        "[-p <page>]",
        super::snapshot::list
    ),
    command!(
        ["sel"],
        "snapshots.restore",
        "<index>",
        super::snapshot::select
    ),
    command!(
        ["use"],
        "snapshots.restore",
        "<name>",
        super::snapshot::use_name
    ),
];

const SCHEMATIC: &[Spec] = &[
    command!(
        ["delete", "d"],
        "schematic.delete",
        "<schematic>",
        schematic::delete
    ),
    command!(
        ["formats", "listformats", "f"],
        "schematic.formats",
        "",
        schematic::formats
    ),
    command!(
        ["list", "all", "ls"],
        "schematic.list",
        "[-dn] [-p <page>]",
        schematic::list
    ),
    command!(
        ["save"],
        "schematic.save" | "clipboard.save",
        "[-f] <filename> [format]",
        schematic::save
    ),
    command!(
        ["load"],
        "schematic.load" | "clipboard.load",
        "<schematic> [format]",
        schematic::load
    ),
    command!(
        ["share"],
        "schematic.share" | "clipboard.share",
        "[schematicName] [destination] [format]",
        schematic::share
    ),
];

const RUST_EDIT: &[Spec] = &[
    command!(
        ["help"],
        "help",
        "[-s] [-p <page>] [command...]",
        super::help::show
    ),
    command!(["version", "ver"], "", "", super::platform::version),
    command!(["trace"], "", "[hookMode]", super::trace::toggle),
    command!(["reload"], "reload", "", super::platform::reload),
    command!(["cui"], "", "", super::cui::setup),
    command!(["tz"], "", "<timezone>", super::snapshot::timezone),
    command!(["report"], "report", "[-p]", super::report::run),
];
pub(super) const COMMANDS: &[Spec] = &[
    command!(
        ["delchunks"],
        "delchunks",
        "[-o <beforeTime>]",
        super::chunks::deletion
    ),
    command!(
        ["/watchdog"],
        "watchdog",
        "[hookMode]",
        super::trace::watchdog
    ),
    command!(
        ["cs"],
        "scripting.execute",
        "<filename> [args...]",
        super::scripting::lookup
    ),
    command!(
        [".s"],
        "scripting.execute",
        "[args...]",
        super::scripting::lookup
    ),
    command!(
        ["/help"],
        "help",
        "[-s] [-p <page>] [command...]",
        super::help::show
    ),
    group!(
        ["brush", "br", "/brush", "/br"],
        "",
        "<apply|biome|butcher|clipboard|cylinder|deform|dilate|erode|extinguish|feature|forest|gravity|heightmap|lower|morph|none|paint|raise|set|smooth|snow|snowsmooth|sphere|splatter>",
        BRUSHES
    ),
    command!(
        ["mask"],
        "brush.options.mask",
        "[mask]",
        tool::brush::option
    ),
    command!(
        ["tracemask"],
        "brush.options.tracemask",
        "[mask]",
        tool::brush::option
    ),
    command!(
        ["material", "/material"],
        "brush.options.material",
        "<pattern>",
        tool::brush::option
    ),
    command!(
        ["size"],
        "brush.options.size",
        "<size>",
        tool::brush::option
    ),
    command!(
        ["range"],
        "brush.options.range",
        "<range>",
        tool::brush::option
    ),
    command!(
        ["searchitem", "/searchitem", "/l", "/search"],
        "searchitem",
        "[-bi] [-p <page>] <query...>",
        super::search::search_item
    ),
    command!(
        ["restore", "/restore"],
        "snapshots.restore",
        "[snapshot]",
        super::snapshot::restore
    ),
    group!(
        ["rustedit", "re", "worldedit", "we"],
        "",
        "<help|version|trace|reload|cui|tz|report>",
        RUST_EDIT
    ),
    group!(
        ["snapshot", "snap"],
        "snapshots.list" | "snapshots.restore",
        "<before|use|sel|after|list>",
        SNAPSHOTS
    ),
    command!(
        ["biomelist", "biomels"],
        "biome.list",
        "[-p <page>]",
        super::biomes::list
    ),
    command!(["biomeinfo"], "biome.info", "[-pt]", super::biomes::info),
    command!(
        ["/generate", "/gen", "/g"],
        "generation.shape",
        "[-chor] <pattern> <expression...>",
        super::formula::generate
    ),
    command!(
        ["/generatebiome", "/genbiome", "/gb"],
        "generation.shape.biome",
        "[-chor] <target> <expression...>",
        super::formula::generate
    ),
    command!(
        ["/setbiome"],
        "biome.set",
        "[-p] <target>",
        super::biomes::edit
    ),
    command!(
        ["/replacebiome"],
        "biome.set",
        "[-p] <from> <target>",
        super::biomes::edit
    ),
    command!(
        ["/timeout"],
        "timeout",
        "[limit]",
        super::calculate::set_timeout
    ),
    command!(
        ["/", ","],
        "superpickaxe",
        "[superPickaxe]",
        tool::pickaxe::toggle
    ),
    group!(
        ["superpickaxe", "pickaxe", "sp"],
        "superpickaxe" | "superpickaxe.area" | "superpickaxe.recursive",
        "<single|area|recursive>",
        PICKAXES
    ),
    command!(["chunkinfo"], "chunkinfo", "", super::chunks::info),
    command!(
        ["listchunks"],
        "listchunks",
        "[-p <page>]",
        super::chunks::list
    ),
    command!(
        ["/drawsel"],
        "drawsel",
        "[drawSelection]",
        super::draw::toggle
    ),
    command!(
        ["/perf"],
        "perf",
        "[-h] [sideEffect] [newState]",
        super::performance::perf
    ),
    command!(["/limit"], "limit", "[limit]", super::limit),
    command!(["/world"], "world", "[world]", super::world::select),
    group!(
        ["tool"],
        "",
        "<floodfill|none|info|navwand|farwand|selwand|cycler|repl|stacker|tree|lrbuild|deltree>",
        TOOLS
    ),
    command!(["/hpos1"], "selection.hpos", "", navigation::hpos),
    command!(["/hpos2"], "selection.hpos", "", navigation::hpos),
    command!(
        ["unstuck", "!"],
        "navigation.unstuck",
        "",
        navigation::unstuck
    ),
    command!(
        ["ascend", "asc"],
        "navigation.ascend",
        "[levels]",
        navigation::levels
    ),
    command!(
        ["descend", "desc"],
        "navigation.descend",
        "[levels]",
        navigation::levels
    ),
    command!(
        ["jumpto", "j"],
        "navigation.jumpto.command",
        "",
        navigation::travel
    ),
    command!(["thru"], "navigation.thru.command", "", navigation::travel),
    command!(
        ["ceil"],
        "navigation.ceiling",
        "[-fg] [clearance]",
        navigation::elevate
    ),
    command!(
        ["up"],
        "navigation.up",
        "[-fg] <distance>",
        navigation::elevate
    ),
    command!(
        ["/calculate", "/calc", "/eval", "/evaluate", "/solve"],
        "calc",
        "<input...>",
        super::calculate::calculate
    ),
    group!(
        ["schematic", "schem", "/schematic", "/schem"],
        "schematic.list"
            | "schematic.formats"
            | "schematic.delete"
            | "schematic.load"
            | "clipboard.load"
            | "schematic.save"
            | "clipboard.save"
            | "schematic.share"
            | "clipboard.share",
        "<list|formats|load|delete|save|share>",
        SCHEMATIC
    ),
    command!(
        ["/copy"],
        "clipboard.copy",
        "[-be] [-m <mask>]",
        @Ordered(clipboard::transfer)
    ),
    command!(
        ["/cut"],
        "clipboard.cut",
        "[-be] [leavePattern] [-m <mask>]",
        @Ordered(clipboard::transfer)
    ),
    command!(
        ["/paste"],
        "clipboard.paste",
        "[-abenosv] [-m <sourceMask>]",
        @Ordered(clipboard::transfer)
    ),
    command!(
        ["/rotate"],
        "clipboard.rotate",
        "<rotateY> [rotateX] [rotateZ]",
        clipboard::rotate
    ),
    command!(
        ["/flip", "/mirror"],
        "clipboard.flip",
        "[direction]",
        clipboard::flip
    ),
    command!(["clearclipboard"], "clipboard.clear", "", clipboard::clear),
    command!(
        ["/move"],
        "region.move",
        "[-abes] [multiplier] [offset] [replace] [-m <mask>]",
        clipboard::move_stack
    ),
    command!(
        ["/stack"],
        "region.stack",
        "[-abers] [count] [offset] [-m <mask>]",
        clipboard::move_stack
    ),
    command!(
        ["/revolve"],
        "revolve",
        "[-ber] <pasteCount> [-m <mask>]",
        clipboard::revolve
    ),
    command!(
        ["/pos"],
        "selection.pos",
        "[pos1] [pos2...] [-s <selectorChoice>]",
        selection::positions::run
    ),
    command!(
        ["/pos1"],
        "selection.pos",
        "[coordinates]",
        selection::position
    ),
    command!(
        ["/pos2"],
        "selection.pos",
        "[coordinates]",
        selection::position
    ),
    command!(
        ["/sel", ";", "/desel", "/deselect"],
        "",
        "[-d] [selectorChoiceOrList]",
        selection::select
    ),
    command!(["/wand"], "wand", "[-n]", tool::wand),
    command!(["toggleeditwand"], "wand.toggle", "", tool::toggle),
    command!(["/size"], "selection.size", "[-c]", selection::size),
    command!(
        ["/chunk"],
        "selection.chunk",
        "[-cs] [coordinates]",
        selection::chunk
    ),
    command!(
        ["/expand"],
        "selection.expand",
        "<vert|<amount> [reverseAmount] [direction]>",
        selection::adjust
    ),
    command!(
        ["/contract"],
        "selection.contract",
        "<amount> [reverseAmount] [direction]",
        selection::adjust
    ),
    command!(
        ["/shift"],
        "selection.shift",
        "<amount> [direction]",
        selection::adjust
    ),
    command!(
        ["/outset"],
        "selection.outset",
        "[-hv] <amount>",
        selection::adjust
    ),
    command!(
        ["/inset"],
        "selection.inset",
        "[-hv] <amount>",
        selection::adjust
    ),
    command!(
        ["/registry"],
        "registry",
        "<registry> [-p <page>] [queryBits...]",
        super::registry::search
    ),
    command!(
        ["/update"],
        "update",
        "[sideEffectSet]",
        super::update::update
    ),
    command!(["/trim"], "selection.trim", "[mask]", selection::trim),
    command!(["/count"], "analysis.count", "<mask>", selection::count),
    command!(
        ["/distr"],
        "analysis.distr",
        "[-cd] [-p <page>] [-m <sourceMask>]",
        distribution::run
    ),
    command!(
        ["gmask", "/gmask"],
        "global-mask",
        "[mask]",
        selection::global_mask
    ),
    command!(
        ["placement", "/placement"],
        "placement",
        "<placementType> [multiplier] [offset]",
        selection::placement
    ),
    command!(
        ["toggleplace", "/toggleplace"],
        "",
        "",
        selection::toggle_place
    ),
    command!(
        ["undo", "/undo"],
        "history.undo" | "history.undo.self",
        "[times] [player]",
        history::undo_redo
    ),
    command!(
        ["redo", "/redo"],
        "history.redo" | "history.redo.self",
        "[times] [player]",
        history::undo_redo
    ),
    command!(
        ["clearhistory", "/clearhistory"],
        "history.clear",
        "",
        history::clear
    ),
    command!(["/set"], "region.set", "<pattern>", region::set),
    command!(
        ["/smooth"],
        "region.smooth",
        "[iterations] [mask]",
        super::smooth::run
    ),
    command!(
        ["/snowsmooth"],
        "region.snowsmooth",
        "[iterations] [-l <snowBlockCount>] [-m <mask>]",
        super::smooth::run
    ),
    command!(
        ["/overlay"],
        "region.overlay",
        "<pattern>",
        super::layers::run
    ),
    command!(
        ["/flora"],
        "region.flora",
        "[density]",
        super::layers::flora
    ),
    command!(
        ["pumpkins"],
        "generation.pumpkins",
        "[size]",
        super::layers::pumpkins::run
    ),
    command!(
        ["/structure"],
        "generation.structure",
        "<feature>",
        super::feature::run
    ),
    command!(
        ["/feature"],
        "generation.feature",
        "<feature>",
        super::feature::run
    ),
    command!(
        ["/forest"],
        "region.forest",
        "[type] [density]",
        super::layers::forest::run
    ),
    command!(
        ["forestgen"],
        "generation.forest",
        "[size] [type] [density]",
        super::layers::forest::run
    ),
    command!(["/naturalize"], "region.naturalize", "", super::layers::run),
    command!(
        ["/replace", "/re", "/rep"],
        "region.replace",
        "[from] <to>",
        region::replace
    ),
    command!(["/walls"], "region.walls", "<pattern>", region::walls_faces),
    command!(
        ["/faces", "/outline"],
        "region.faces",
        "<pattern>",
        region::walls_faces
    ),
    command!(
        ["/center", "/middle"],
        "region.center",
        "<pattern>",
        region::center
    ),
    command!(["/regen"], "regen", "[-bc] [seed]", super::regen::run),
    command!(
        ["/deform"],
        "region.deform",
        "[-clor] <expression...>",
        super::formula::deform
    ),
    command!(
        ["/hollow"],
        "region.hollow",
        "[thickness] [pattern]",
        region::hollow
    ),
    command!(
        ["/curve"],
        "region.curve",
        "[-h] <pattern> [thickness]",
        region::line
    ),
    command!(
        ["/line"],
        "region.line",
        "[-h] <pattern> [thickness]",
        region::line
    ),
    command!(
        ["/sphere"],
        "generation.sphere",
        "[-hr] <pattern> <radii>",
        generation::sphere
    ),
    command!(
        ["/hsphere"],
        "generation.sphere",
        "[-r] <pattern> <radii>",
        generation::sphere
    ),
    command!(
        ["/cone"],
        "generation.cone",
        "[-h] <pattern> <radii> [height] [thickness]",
        generation::cone
    ),
    command!(
        ["/cyl"],
        "generation.cylinder",
        "[-h] <pattern> <radii> [height]",
        generation::cylinder
    ),
    command!(
        ["/hcyl"],
        "generation.cylinder",
        "<pattern> <radii> [height]",
        generation::cylinder
    ),
    command!(
        ["/pyramid"],
        "generation.pyramid",
        "[-h] <pattern> <size>",
        generation::pyramid
    ),
    command!(
        ["/hpyramid"],
        "generation.pyramid",
        "<pattern> <size>",
        generation::pyramid
    ),
    command!(
        ["snow", "/snow"],
        "snow",
        "[-s] [size] [height]",
        super::weather::snow::run
    ),
    command!(
        ["green", "/green"],
        "green",
        "[-f] [size] [height]",
        super::weather::run
    ),
    command!(
        ["thaw", "/thaw"],
        "thaw",
        "[size] [height]",
        super::weather::run
    ),
    command!(
        ["butcher"],
        "butcher",
        "[-abfgnprtw] [radius]",
        super::entities::run
    ),
    command!(
        ["remove", "rem", "rement"],
        "remove",
        "<remover> <radius>",
        super::entities::run
    ),
    command!(
        ["removeabove", "/removeabove"],
        "removeabove",
        "[size] [height]",
        nearby::remove_vertical
    ),
    command!(
        ["removebelow", "/removebelow"],
        "removebelow",
        "[size] [height]",
        nearby::remove_vertical
    ),
    command!(
        ["removenear", "/removenear"],
        "removenear",
        "<mask> [radius]",
        nearby::remove
    ),
    command!(
        ["extinguish", "/ex", "/ext", "/extinguish", "ex", "ext"],
        "extinguish",
        "[radius]",
        nearby::remove
    ),
    command!(
        ["replacenear", "/replacenear"],
        "replacenear",
        "<radius> [from] <to>",
        nearby::replace
    ),
    command!(["/drain"], "drain", "[-w] <radius>", liquid::run),
    command!(["fixlava", "/fixlava"], "fixlava", "<radius>", liquid::run),
    command!(
        ["fixwater", "/fixwater"],
        "fixwater",
        "<radius>",
        liquid::run
    ),
    command!(
        ["/fill"],
        "fill",
        "<pattern> <radius> [depth]",
        utility::fill
    ),
    command!(
        ["/fillr"],
        "fill.recursive",
        "<pattern> <radius> [depth]",
        utility::fill
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::permissions::identifier;
    use std::collections::HashSet;

    #[test]
    fn restricted_groups_accept_each_childs_permission_aliases() {
        for name in ["schem", "sp", "snap"] {
            let root = COMMANDS
                .iter()
                .find(|spec| spec.literals.contains(&name))
                .unwrap();
            let Handler::Group(children) = root.handler else {
                panic!("expected a command group");
            };
            let expected: HashSet<_> = children
                .iter()
                .flat_map(|child| child.permissions)
                .collect();
            assert_eq!(
                root.permissions.iter().collect::<HashSet<_>>(),
                expected,
                "{name}"
            );
        }
    }

    #[test]
    fn history_allows_self_but_never_treats_other_as_a_root_permission() {
        for name in ["undo", "redo"] {
            let spec = COMMANDS
                .iter()
                .find(|spec| spec.literals.contains(&name))
                .unwrap();
            assert_eq!(
                spec.permissions,
                &[
                    format!("worldedit:history.{name}"),
                    format!("worldedit:history.{name}.self")
                ]
            );
        }
    }

    #[test]
    fn region_usage_lists_the_mask_after_the_positional_arguments() {
        for name in ["/move", "/stack", "/revolve"] {
            let spec = COMMANDS
                .iter()
                .find(|spec| spec.literals.contains(&name))
                .unwrap();
            assert!(spec.usage.ends_with(" [-m <mask>]"), "{name}");
            assert_eq!(
                spec.flags.kind('m'),
                Some(fabric::server::brigadier::FlagKind::Value)
            );
        }
    }

    #[test]
    fn piston_permissions_and_literals_are_unambiguous() {
        let mut entries = HashSet::new();
        for spec in COMMANDS {
            for name in spec.literals {
                assert!(entries.insert(name), "duplicate alias {name}");
            }
            for &node in spec.permissions {
                let dotted = node.replace(':', ".");
                assert_eq!(identifier(&dotted).as_deref(), Some(node));
            }
        }
    }

    #[test]
    fn deprecated_roots_and_aliases_are_not_registered() {
        use super::super::lookup;
        for name in [
            "/fast",
            "/reorder",
            "none",
            "selwand",
            "/selwand",
            "navwand",
            "/navwand",
            "info",
            "tree",
            "repl",
            "cycler",
            "floodfill",
            "flood",
            "deltree",
            "farwand",
            "lrbuild",
            "/lrbuild",
        ] {
            assert!(lookup(name).is_none(), "{name}");
        }
        let Handler::Group(children) = lookup("tool").unwrap().handler else {
            panic!()
        };
        for name in [
            "none",
            "unbind",
            "selwand",
            "navwand",
            "info",
            "tree",
            "repl",
            "cycler",
            "floodfill",
            "flood",
            "deltree",
            "farwand",
            "lrbuild",
            "stacker",
        ] {
            assert!(
                children.iter().any(|entry| entry.literals.contains(&name)),
                "{name}"
            );
        }
        assert!(lookup("/perf").is_some());
        for name in ["rustedit", "re", "worldedit", "we"] {
            let root = lookup(name).unwrap();
            assert_eq!(root.literals[0], "rustedit");
            assert!(matches!(root.handler, Handler::Group(_)));
        }
        assert_eq!(lookup("/re").unwrap().literals[0], "/replace");
    }
}
