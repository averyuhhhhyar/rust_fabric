// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! ClipboardPatternParser and RepeatingExtentPattern. The world coordinate
//! controls the phase, independent of the paste origin and holder transform.
use super::Sample;
use crate::{Error, Result, extent::clipboard::BlockArrayClipboard, math::BlockVector3 as Point};
use fabric::server::blocks::StateId;
use std::sync::Arc;

pub(crate) struct Repeating {
    pub data: Arc<BlockArrayClipboard>,
    pub offset: Point,
    pub air: StateId,
}

impl std::fmt::Debug for Repeating {
    fn fmt(&self, fmt: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fmt.debug_struct("Repeating")
            .field("offset", &self.offset)
            .field("bounds", &self.data.selection.bounds)
            .finish_non_exhaustive()
    }
}

impl Repeating {
    pub fn sample(&self, at: Point) -> Sample<'_> {
        let region = self.data.selection.bounds;
        let size = region.size();
        let local = Point::new(
            super::sampling::phase(at.x, self.offset.x, size.x),
            super::sampling::phase(at.y, self.offset.y, size.y),
            super::sampling::phase(at.z, self.offset.z, size.z),
        );
        let point = region.min() + local;
        if !self.data.selection.contains(point) {
            return Sample::block(self.air);
        }
        let index = region.index(point).expect("wrapped clipboard index");
        Sample {
            state: self.data.states[index],
            tag: self.data.entities.get(&index),
        }
    }
}

pub(super) fn offset(input: &str, arg: &str) -> Result<Option<Point>> {
    use super::grammar::{OffsetError, clipboard};
    let point = clipboard(input).map_err(|error| match error {
        OffsetError::Brackets => Error::bad_value(
            arg,
            "Offset specified with @ but no offset given. Use '#copy@[x,y,z]'.",
            "any pattern",
        ),
        OffsetError::Coordinates => Error::bad_value(
            arg,
            "Clipboard offset needs x,y,z coordinates.",
            "any pattern",
        ),
        OffsetError::Number(_, value) => Error::NumberExpected(value.to_owned()),
    })?;
    Ok(point.map(|[x, y, z]| Point::new(x, y, z)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regions::CuboidRegion;
    #[test]
    fn clipboard_offsets_match_java_split_and_length_checks() {
        let parse = |input: &str| offset(input, "<pattern>");
        assert_eq!(parse("stone").unwrap(), None);
        assert_eq!(parse("#CoPy").unwrap(), Some(Point::ZERO));
        assert_eq!(
            parse("#Clipboard@[-1,0,+3,]").unwrap(),
            Some(Point::new(-1, 0, 3))
        );
        for suffix in ["", "[]", "[1,0]", "[1,0,2", "1,2,3"] {
            assert!(
                matches!(parse(&format!("#copy@{suffix}")),Err(Error::Invalid{reason,..}) if reason.starts_with("Offset specified"))
            );
        }
        assert!(
            matches!(parse("#copy@[1,0,2,4]"),Err(Error::Invalid{reason,..}) if reason.starts_with("Clipboard offset"))
        );
        assert!(matches!(parse("#copy@[bad,0,2]"),Err(Error::NumberExpected(s)) if s=="bad"));
    }
    #[test]
    fn clipboard_offsets_use_signed_java_decimal_characters() {
        assert_eq!(
            offset("#copy@[+١,０,-३,]", "<pattern>").unwrap(),
            Some(Point::new(1, 0, -3))
        );
        assert_eq!(
            offset("#clipboard@[-2147483648,+2147483647,0,,]", "<pattern>").unwrap(),
            Some(Point::new(i32::MIN, i32::MAX, 0))
        );
        for value in [
            "2147483648",
            "-2147483649",
            "１２３４５６７８９０１",
            "𝟙",
            " 2",
            "0x01",
            "+",
        ] {
            let input = format!("#copy@[{value},0,0]");
            assert!(
                matches!(offset(&input,"<pattern>"),Err(Error::NumberExpected(invalid)) if invalid==value)
            );
        }
    }

    #[test]
    fn repeats_relative_to_minimum_with_wrapping_integer_addition_and_nbt() {
        let start = Point::new(12, -21, 13);
        let bounds = CuboidRegion::new(start, start + Point::new(2, 1, 1));
        let data = Arc::new(BlockArrayClipboard {
            occupants: Vec::new(),
            stored: Vec::new(),
            selection: bounds.into(),
            origin: Point::ZERO,
            biomes: None,
            states: (0..12).map(|n| StateId::from_raw(n).unwrap()).collect(),
            entities: [(0, Arc::from([1, 2, 3]))].into(),
        });
        let pattern = Repeating {
            data,
            offset: Point::new(1, 2, -3),
            air: StateId::from_raw(12).unwrap(),
        };
        for at in [Point::new(-1, 0, 3), Point::new(-4, -2, -1)] {
            let sample = pattern.sample(at);
            assert_eq!(sample.state.raw(), 0);
            assert_eq!(sample.tag.unwrap().as_ref(), [1, 2, 3]);
        }
        let sample = pattern.sample(Point::new(i32::MAX, 0, 3));
        assert_eq!(sample.state.raw(), 1);
        assert!(sample.tag.is_none());
    }
}
