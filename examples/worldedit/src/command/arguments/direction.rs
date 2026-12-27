// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! WorldEdit.getPlayerDirection and AbstractPlayerActor.getCardinalDirection.
//! Command arguments use compass sectors, not the closest normalized vector.

use crate::{Error, Result, math::BlockVector3 as Point, util::direction::Direction};
use fabric::server::commands::Position;

const FACING: &str = "`me` to use facing direction, or any direction";
const AXIAL: &str = "`me` to use facing direction, or any non-diagonal direction";

fn named(word: &str) -> Option<Direction> {
    use Direction::*;
    if word.is_empty() {
        return None;
    }
    for (name, direction) in [
        ("north", North),
        ("south", South),
        ("east", East),
        ("west", West),
        ("up", Up),
        ("down", Down),
    ] {
        if name.starts_with(word) {
            return Some(direction);
        }
    }

    // Every non-empty prefix pair is valid, e.g. "norw" and "nwe".
    let (vertical, horizontal) = word.split_at(word.find(['w', 'e'])?);
    if vertical.is_empty() {
        return None;
    }
    let north = "north".starts_with(vertical);
    if !north && !"south".starts_with(vertical) {
        return None;
    }
    if "west".starts_with(horizontal) {
        Some(if north { NorthWest } else { SouthWest })
    } else if "east".starts_with(horizontal) {
        Some(if north { NorthEast } else { SouthEast })
    } else {
        None
    }
}

fn relative(pos: Position, offset: f32) -> Direction {
    // Only command "back" flips the vertical aim. The player API's offset
    // changes yaw alone. Keep the command fallback for an undefined heading.
    let pitch = if offset == 180. {
        -pos.pitch
    } else {
        pos.pitch
    };
    Direction::facing(pos.yaw, pitch, offset).unwrap_or(Direction::South)
}

pub(in crate::command) fn relative_offset(word: &str) -> Option<f32> {
    for (short, long, angle) in [
        ("m", "me", 0.),
        ("f", "forward", 0.),
        ("b", "back", 180.),
        ("l", "left", -90.),
        ("r", "right", 90.),
    ] {
        if word.eq_ignore_ascii_case(short) || word.eq_ignore_ascii_case(long) {
            return Some(angle);
        }
    }
    None
}

/// The public API accepts arbitrary Player implementations. Resolve names
/// here, but let the player supply any relative bearing on its own thread.
/// Absolute enum ordinals and yaw offsets biased by 360 occupy disjoint ranges.
#[fabric::java_export(class = "dev.rustfabric.worldedit.CommandArguments", abi = "panama")]
fn bearing(input: &[u16]) -> i32 {
    // The longest possible compass name is "northwest". Keep malformed
    // UTF-16 on the JVM for the translated UnknownDirectionException.
    let mut ascii = [0; 9];
    let Some(word) = ascii.get_mut(..input.len()) else {
        return -1;
    };
    for (byte, &unit) in word.iter_mut().zip(input) {
        if unit > 127 {
            return -1;
        }
        *byte = unit as u8;
    }
    let Ok(word) = str::from_utf8(word) else {
        return -1;
    };
    if let Some(direction) = named(word) {
        return direction as i32;
    }
    relative_offset(word).map_or(-1, |yaw| 360 + yaw as i32)
}

pub(in crate::command) fn heading(
    word: &str,
    player: Option<Position>,
    diagonals: bool,
) -> std::result::Result<Point, String> {
    use Direction::*;
    let folded;
    let word = if word
        .bytes()
        .all(|b| b.is_ascii() && !b.is_ascii_uppercase())
    {
        word
    } else {
        folded = word.to_lowercase();
        &folded
    };
    let direction = if let Some(d) = named(word) {
        d
    } else {
        let offset = relative_offset(word).ok_or_else(|| word.to_owned())?;
        let pos = player.ok_or_else(|| "Only a player can use relative directions".to_owned())?;
        relative(pos, offset)
    };
    if !diagonals && matches!(direction, NorthEast | NorthWest | SouthEast | SouthWest) {
        return Err(format!("{direction:?}").to_ascii_uppercase());
    }
    Ok(direction.block())
}

pub fn parse(word: &str, player: Option<Position>, diagonals: bool) -> Result<Point> {
    if word.is_empty() {
        return Err(Error::usage("Not enough arguments."));
    }
    heading(word, player, diagonals).map_err(|name| {
        Error::bad_value(
            "[direction]",
            format!("Unknown direction: {name}"),
            if diagonals { FACING } else { AXIAL },
        )
    })
}

/// MultiDirection retains duplicates. Resolve the whole word before changing
/// the selection, including empty or malformed components after a comma.
pub fn changes(
    word: &str,
    player: Option<Position>,
    amount: i32,
    reverse: i32,
) -> Result<Vec<[Point; 2]>> {
    if word.is_empty() {
        return Err(Error::usage("Not enough arguments."));
    }
    word.split(',')
        .map(|part| {
            let dir = heading(part, player, false).map_err(|name| {
                Error::invalid(
                    "[direction]",
                    format!("Unknown direction: {name}"),
                    crate::Expected::CommaSeparated(AXIAL),
                )
            })?;
            Ok([
                dir.wrapping_mul(amount),
                dir.wrapping_mul(reverse.wrapping_neg()),
            ])
        })
        .collect()
}

pub fn offset(word: &str, player: Option<Position>) -> Result<Point> {
    if word.is_empty() {
        return Err(Error::usage("Not enough arguments."));
    }
    let invalid = |reason| {
        Error::invalid(
            "[offset]",
            reason,
            crate::Expected::Alternatives(&[FACING, "any block vector in the form x,y,z"]),
        )
    };
    if let Some(raw) = word.strip_prefix('^') {
        let player = player
            .ok_or_else(|| invalid("Only a locatable actor may use relative offsets".to_owned()))?;
        let value = super::vector(raw).map_err(invalid)?;
        // Vector3.round floors after adding 0.5, including negative ties.
        return Ok(
            crate::math::transform::Transform::relative(player.yaw, player.pitch).point(value, 0.5),
        );
    }
    // OffsetConverter tries the direction and vector converters in order.
    // A comma rules out a direction, but a failed vector still reports the
    // first converter's error.
    if word.contains(',')
        && let Ok(point) = super::vector(word)
    {
        return Ok(point);
    }
    heading(word, player, true).map_err(|name| invalid(format!("Unknown direction: {name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(yaw: f32, pitch: f32) -> Position {
        Position {
            x: 0.,
            y: 0.,
            z: 0.,
            yaw,
            pitch,
            min_y: -64,
            max_y: 319,
        }
    }

    #[test]
    fn names_and_relative_player_queries_are_distinct() {
        let code = |word: &str| bearing(&word.encode_utf16().collect::<Vec<_>>());
        assert_eq!(code("northwest"), Direction::NorthWest as i32);
        assert_eq!(code("seas"), Direction::SouthEast as i32);
        assert_eq!(code("me"), 360);
        assert_eq!(code("l"), 270);
        assert_eq!(code("right"), 450);
        assert_eq!(code("back"), 540);
        assert_eq!(bearing(&[0xd800]), -1);
        assert_eq!(code(""), -1);
        assert_eq!(code("northwests"), -1);
    }

    #[test]
    fn names_allow_each_axis_to_be_abbreviated_independently() {
        assert_eq!(heading("dow", None, false).unwrap(), -Point::UP);
        assert_eq!(
            heading("nOrW", None, true).unwrap(),
            -Point::EAST - Point::SOUTH
        );
        assert_eq!(heading("nWE", None, false).unwrap_err(), "NORTHWEST");
        assert_eq!(heading("Wn", None, true).unwrap_err(), "wn");
        assert_eq!(
            heading("M", None, true).unwrap_err(),
            "Only a player can use relative directions"
        );
    }

    #[test]
    fn ties_go_clockwise_and_only_back_reverses_vertical_aim() {
        let before = pose(22.5f32.next_down(), 67.5);
        assert_eq!(heading("m", Some(before), false).unwrap(), Point::SOUTH);
        let tie = pose(22.5, -67.5);
        assert_eq!(heading("me", Some(tie), false).unwrap_err(), "SOUTHWEST");
        assert_eq!(
            heading("r", Some(tie), true).unwrap(),
            -Point::EAST - Point::SOUTH
        );
        let steep = pose(-135., 67.5f32.next_up());
        assert_eq!(heading("left", Some(steep), false).unwrap(), -Point::UP);
        assert_eq!(heading("back", Some(steep), false).unwrap(), Point::UP);
    }

    #[test]
    fn offsets_accept_vectors_or_diagonals_and_report_the_first_converter_failure() {
        assert_eq!(offset("-2,１,3", None).unwrap(), Point::new(-2, 1, 3));
        assert_eq!(offset("nwe", None).unwrap(), -Point::EAST - Point::SOUTH);
        assert!(
            matches!(offset("1,B", None), Err(Error::Invalid{arg,reason,expected:crate::Expected::Alternatives(_)}) if arg=="[offset]" && reason=="Unknown direction: 1,b")
        );
    }

    #[test]
    fn multi_direction_preserves_order_and_validates_every_component() {
        let deltas = changes("n,ea,n", None, 3, 2).unwrap();
        let north = [-Point::SOUTH * 3, Point::SOUTH * 2];
        assert_eq!(deltas, [north, [Point::EAST * 3, -Point::EAST * 2], north]);
        for (word, bad) in [
            ("e,nw", "NORTHWEST"),
            ("e,", ""),
            ("w, n", " n"),
            ("e,,n", ""),
        ] {
            let err = changes(word, None, 1, 0).unwrap_err();
            assert!(
                matches!(err, Error::Invalid { arg, reason, expected: crate::Expected::CommaSeparated(AXIAL) }
                if arg=="[direction]" && reason==format!("Unknown direction: {bad}")),
                "{word}"
            );
        }
    }

    #[test]
    fn relative_offsets_rotate_forward_up_and_sideways_in_player_space() {
        let parse = |yaw, pitch| offset("^1,2,3", Some(pose(yaw, pitch))).unwrap();
        assert_eq!(parse(0., 0.), Point::new(3, 2, 1));
        assert_eq!(parse(90., 0.), Point::new(-1, 2, 3));
        assert_eq!(parse(0., 90.), Point::new(3, -1, 2));
        assert!(
            matches!(offset("^1,2", None), Err(Error::Invalid {reason,..}) if reason=="Only a locatable actor may use relative offsets")
        );
        assert!(
            matches!(offset("^1,2", Some(pose(0.,0.))), Err(Error::Invalid {reason,..}) if reason=="Must have exactly 3 vector components")
        );
    }
}
