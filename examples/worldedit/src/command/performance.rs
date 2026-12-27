// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! GeneralCommands fast and perf and the interactive SideEffectBox.
use super::{
    Arguments, Call,
    feedback::{GOLD, GRAY, PURPLE, RED, YELLOW, rich, span},
};
use crate::{
    Error, Expected, Result,
    local_session::EffectOrigin,
    util::side_effect_set::{SideEffect, SideEffectSet, State},
};
use fabric::server::{
    chat::{Click, RichSpan},
    commands::{BlockUpdates, Span},
};

// CoreMcPlatform only advertises these five effects. The converter accepts
// all enum names, even those omitted by completion and the all-effects switch.
pub(super) const SUPPORTED: [SideEffect; 5] = [
    SideEffect::EntityAi,
    SideEffect::Lighting,
    SideEffect::Neighbors,
    SideEffect::Update,
    SideEffect::Validation,
];

pub(super) const STATES: [&str; 2] = ["off", "on"];

pub(super) fn suggestions(prefix: &str) -> Vec<String> {
    SUPPORTED
        .into_iter()
        .map(SideEffect::name)
        .chain(STATES.iter().copied())
        .filter(|s| s.starts_with(prefix))
        .map(String::from)
        .collect()
}

pub(super) fn effect(text: &str) -> Option<SideEffect> {
    SideEffect::ALL
        .into_iter()
        .find(|effect| effect.name().eq_ignore_ascii_case(text))
}

pub(super) fn write_policy(
    mode: crate::edit_session::reorder::Reorder,
    set: SideEffectSet,
) -> BlockUpdates {
    if mode == crate::edit_session::reorder::Reorder::Fast {
        // SideEffectExtent.INTERNAL_NONE during placement. The later
        // BlockMap traversal runs the actor's requested effects.
        BlockUpdates {
            neighbors: false,
            on_place: false,
            validate: false,
            entity_ai: false,
            check_light: false,
        }
    } else {
        policy(set)
    }
}

fn policy(set: SideEffectSet) -> BlockUpdates {
    BlockUpdates {
        neighbors: set.should_apply(SideEffect::Neighbors),
        on_place: set.should_apply(SideEffect::Update),
        validate: set.should_apply(SideEffect::Validation),
        entity_ai: set.should_apply(SideEffect::EntityAi),
        check_light: set.state(SideEffect::Lighting) == State::On,
    }
}

fn display(effect: SideEffect) -> &'static str {
    match effect {
        SideEffect::EntityAi => "Entity AI",
        SideEffect::Lighting => "Lighting",
        SideEffect::Neighbors => "Neighbors",
        SideEffect::Update => "Update",
        SideEffect::Validation => "Validation",
        SideEffect::Events => "Mod/Plugin Events",
        SideEffect::Network => "worldedit.sideeffect.network",
        SideEffect::PoiUpdate => "worldedit.sideeffect.poi_update",
    }
}

fn description(effect: SideEffect) -> &'static str {
    match effect {
        SideEffect::EntityAi => "Updates Entity AI paths for the block changes",
        SideEffect::Lighting => "Updates block lighting",
        SideEffect::Neighbors => "Notifies nearby blocks of changes",
        SideEffect::Update => "Notifies the changed block",
        SideEffect::Validation => {
            "Validates and fixes inconsistent world state, such as disconnected blocks"
        }
        _ => unreachable!("only supported effects appear in the box"),
    }
}

fn label(state: State) -> &'static str {
    match state {
        State::Off => "Off",
        State::On => "On",
        State::Delayed => "Delayed",
    }
}

fn state(input: &str) -> Result<State> {
    if input.eq_ignore_ascii_case("on") {
        return Ok(State::On);
    }
    if input.eq_ignore_ascii_case("off") {
        return Ok(State::Off);
    }
    Err(Error::invalid(
        "[newState]",
        format!("Not a valid argument: {input}"),
        Expected::Choices(&STATES),
    ))
}

pub(super) fn boolean(input: &str, arg: &'static str) -> Result<bool> {
    match input.to_ascii_lowercase().as_str() {
        "off" | "false" | "f" | "n" | "no" => Ok(false),
        "on" | "true" | "t" | "y" | "yes" => Ok(true),
        _ => Err(Error::invalid(
            arg,
            format!("Not a boolean value: {input}"),
            Expected::Choices(&STATES),
        )),
    }
}

fn deprecate(call: &mut Call, arg: Option<&str>) -> Result<()> {
    let warning = rich(
        "//fast duplicates //perf and will be removed in WorldEdit 8. ",
        GOLD,
    );
    match arg.map(str::to_ascii_lowercase).as_deref() {
        None => call.source.reply_rich(&[
            warning,
            rich(
                "There is not yet a replacement for //fast with no arguments",
                GOLD,
            ),
        ])?,
        Some(raw @ ("on" | "off")) => {
            let replacement = if raw == "on" {
                "//perf off"
            } else {
                "//perf on"
            };
            call.source.reply_rich(&[
                warning,
                rich("Please use ", GOLD),
                rich(replacement, GOLD)
                    .underlined()
                    .click(Click::Suggest(replacement)),
                rich(" instead.", GOLD),
            ])?;
        }
        Some(other) => call.source.reply_rich(&[
            warning,
            rich(&format!("There is no replacement for //fast {other}"), GOLD),
        ])?,
    }
    Ok(())
}

pub(super) fn reorder(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let requested = args
        .next()
        .map(crate::edit_session::reorder::Reorder::parse)
        .transpose()?;
    args.finish()?;
    let message = if let Some(mode) = requested {
        let id = call.source.player_id()?.unwrap_or_default();
        crate::local_session::set_command_order(&id, call.state, mode)?;
        "The reorder mode is now "
    } else {
        "The reorder mode is "
    };
    call.source.reply_styled(&[
        span(message, PURPLE),
        span(call.state.reorder.name(), PURPLE),
    ])?;
    Ok(())
}

fn set_effects(call: &mut Call, set: SideEffectSet, origin: EffectOrigin) -> Result<()> {
    let id = call.source.player_id()?.unwrap_or_default();
    crate::local_session::set_command_effects(&id, call.state, set, origin)
}

pub(super) fn fast(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let input = args.next();
    let requested = input.map(|word| boolean(word, "[fastMode]")).transpose()?;
    args.finish()?;
    deprecate(call, input)?;
    // LocalSession.hasFastMode checks *all* flags, including the two
    // non-exposed defaults left enabled by SideEffectSet.none().
    let active = !call.state.effects.does_apply_any();
    if requested == Some(active) {
        return Err(Error::message(if active {
            "Fast mode already enabled."
        } else {
            "Fast mode already disabled."
        }));
    }
    if active {
        set_effects(call, SideEffectSet::defaults(), EffectOrigin::Preset)?;
        call.info("Fast mode disabled.")
    } else {
        set_effects(call, SideEffectSet::none(), EffectOrigin::Preset)?;
        call.info("Fast mode enabled. Lighting in the affected chunks may be wrong and/or you may need to rejoin to see changes.")
    }
}

fn box_message(call: &mut Call) -> Result<()> {
    let commands =
        SUPPORTED.map(|effect| STATES.map(|value| format!("//perf -h {} {value}", effect.name())));
    let hints = [State::Off, State::On].map(|choice| {
        [
            Span {
                text: "Click to set to ",
                color: None,
            },
            Span {
                text: label(choice),
                color: None,
            },
        ]
    });
    let border = rich("----------------", YELLOW).strikethrough();
    let space = RichSpan::new(" ");
    let mut parts = vec![border, space, RichSpan::new("Side Effects"), space, border];
    for (effect, actions) in SUPPORTED.into_iter().zip(&commands) {
        parts.push(RichSpan::new("\n"));
        parts.push(rich(display(effect), YELLOW).hover(description(effect), None));
        for ((choice, command), hint) in
            [State::Off, State::On].into_iter().zip(actions).zip(&hints)
        {
            let button = if call.state.effects.state(effect) == choice {
                rich(label(choice), 0xffffff).hover("Current", None)
            } else {
                rich(label(choice), GRAY).hover_styled(hint)
            };
            parts.push(space);
            parts.push(button.click(Click::Run(command)));
        }
    }
    call.source.reply_rich(&parts)?;
    Ok(())
}

pub(super) fn perf(call: &mut Call, args: &mut Arguments) -> Result<()> {
    let selected = args.peek().and_then(effect);
    if selected.is_some() {
        args.next();
    }
    let requested = args.next().map(state).transpose()?;
    args.finish()?;
    let show = args.flag('h');
    let mut set = call.state.effects;
    if let Some(effect) = selected {
        let current = set.state(effect);
        let same = requested == Some(current);
        if let Some(next) = requested
            && !same
        {
            set = set.with(effect, next);
            set_effects(call, set, EffectOrigin::Derived)?;
        }
        if !show || requested.is_none() {
            let color = if same { RED } else { PURPLE };
            let action = if same {
                "\" is already "
            } else if requested.is_some() {
                "\" set to "
            } else {
                "\" is set to "
            };
            call.source.reply_styled(&[
                span("Side effect \"", color),
                span(display(effect), color),
                span(action, color),
                span(label(set.state(effect)), color),
            ])?;
        }
        if same {
            return Ok(());
        }
    } else if let Some(next) = requested {
        for effect in SUPPORTED {
            set = set.with(effect, next);
        }
        set_effects(call, set, EffectOrigin::Derived)?;
        if !show {
            call.source.reply_styled(&[
                span("All side effects set to ", PURPLE),
                span(label(next), PURPLE),
            ])?;
        }
    }
    if selected.is_none() || show {
        box_message(call)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_text_matches_the_us_effect_panel() {
        let labels =
            include_str!("../../resources/com/sk89q/worldedit/util/formatting/parser.properties");
        let check = |name: &str, text: &str| {
            let entry = format!("worldedit.sideeffect.{name}={text}");
            assert!(labels.lines().any(|line| line == entry), "{entry}");
        };
        for effect in SideEffect::ALL {
            if effect.exposed() {
                check(effect.name(), display(effect));
            }
        }
        for effect in SUPPORTED {
            check(
                &format!("{}.description", effect.name()),
                description(effect),
            );
        }
        check("state.off", label(State::Off));
        check("state.on", label(State::On));
        check("state.delayed", label(State::Delayed));
    }

    #[test]
    fn fast_accepts_boolean_aliases_but_perf_only_accepts_states() {
        for value in ["off", "f", "false", "n", "NO"] {
            assert!(!boolean(value, "[fastMode]").unwrap());
        }
        for value in ["on", "Y", "yes", "true", "t"] {
            assert!(boolean(value, "[fastMode]").unwrap());
        }
        assert!(state("true").is_err());
        assert!(state("delayed").is_err());
        assert_eq!(state("ON").unwrap(), State::On);
    }

    #[test]
    fn conversion_and_completion_use_different_effect_sets() {
        assert_eq!(effect("POI_UPDATE"), Some(SideEffect::PoiUpdate));
        assert!(suggestions("poi").is_empty());
        assert_eq!(suggestions("n"), ["neighbors"]);
        assert_eq!(suggestions("o"), ["off", "on"]);
        assert_eq!(suggestions("").len(), 7);
    }

    #[test]
    fn toggles_reach_the_block_writer() {
        let defaults = policy(SideEffectSet::defaults());
        assert!(defaults.neighbors && defaults.on_place && defaults.check_light);
        assert!(!defaults.entity_ai && !defaults.validate);
        let quiet = policy(SideEffectSet::none());
        assert!(!quiet.neighbors && !quiet.on_place && !quiet.check_light);
        assert!(!quiet.entity_ai && !quiet.validate);
        assert!(SideEffectSet::none().does_apply_any());
        let custom = policy(SideEffectSet::none().with(SideEffect::Neighbors, State::On));
        assert_eq!(
            custom,
            BlockUpdates {
                neighbors: true,
                ..quiet
            }
        );
    }
}
