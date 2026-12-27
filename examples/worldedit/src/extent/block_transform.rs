// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! BlockTransformExtent translates directional properties without a Java
//! reflection call per block. The clipboard memoizes the resulting state IDs.
use crate::{function::split_state, math::transform::Transform};

pub(super) fn direction(name: &str) -> Option<[f64; 3]> {
    Some(match name {
        "east" => [1., 0., 0.],
        "west" => [-1., 0., 0.],
        "up" => [0., 1., 0.],
        "down" => [0., -1., 0.],
        "south" => [0., 0., 1.],
        "north" => [0., 0., -1.],
        _ => return None,
    })
}

fn closest(v: [f64; 3], horizontal: bool) -> &'static str {
    let [x, y, z] = v;
    if !horizontal && y.abs() > x.abs() && y.abs() > z.abs() {
        if y >= 0. { "up" } else { "down" }
    } else if x.abs() > z.abs() {
        if x >= 0. { "east" } else { "west" }
    } else if z >= 0. {
        "south"
    } else {
        "north"
    }
}

pub(super) fn rotate_direction(transform: Transform, name: &str, horizontal: bool) -> &str {
    direction(name).map_or(name, |v| closest(transform.vector(v), horizontal))
}

fn rail(shape: &str, transform: Transform) -> Option<String> {
    let (first, second) = shape.split_once('_')?;
    direction(second)?;
    let a = rotate_direction(transform, first, true);
    let b = rotate_direction(transform, second, true);
    if first == "ascending" {
        let end = if transform.vertical_flip() {
            match b {
                "east" => "west",
                "west" => "east",
                "north" => "south",
                _ => "north",
            }
        } else {
            b
        };
        return Some(format!("ascending_{end}"));
    }
    direction(first)?;
    let swapped = matches!(
        (a, b),
        ("south", "north") | ("west", "east") | ("east" | "west", "north" | "south")
    );
    Some(if swapped {
        format!("{b}_{a}")
    } else {
        format!("{a}_{b}")
    })
}

fn transform_value(key: &str, value: &str, transform: Transform) -> String {
    match key {
        "axis" => {
            let positive = match value {
                "x" => "east",
                "y" => "up",
                "z" => "south",
                _ => return value.to_owned(),
            };
            match rotate_direction(transform, positive, false) {
                "north" | "south" => "z",
                "east" | "west" => "x",
                _ => "y",
            }
            .to_owned()
        }
        "facing" => rotate_direction(transform, value, false).to_owned(),
        "type" | "half" | "hinge" | "shape" => {
            if key == "shape"
                && let Some(result) = rail(value, transform)
            {
                return result;
            }
            let transformed = match value {
                "left" if transform.horizontal_flip() => "right",
                "right" if transform.horizontal_flip() => "left",
                "inner_left" if transform.horizontal_flip() => "inner_right",
                "inner_right" if transform.horizontal_flip() => "inner_left",
                "outer_left" if transform.horizontal_flip() => "outer_right",
                "outer_right" if transform.horizontal_flip() => "outer_left",
                "top" if transform.vertical_flip() => "bottom",
                "bottom" if transform.vertical_flip() => "top",
                "upper" if transform.vertical_flip() => "lower",
                "lower" if transform.vertical_flip() => "upper",
                _ => value,
            };
            transformed.to_owned()
        }
        "rotation" => {
            let Ok(index) = value.parse::<u8>() else {
                return value.to_owned();
            };
            let step = std::f64::consts::TAU / 16.;
            let angle = f64::from(index) * step;
            let [x, _, z] = transform.vector([-angle.sin(), 0., angle.cos()]);
            ((-x).atan2(z) / step).round().rem_euclid(16.).to_string()
        }
        _ => value.to_owned(),
    }
}

pub(super) fn state(input: &str, transform: Transform) -> String {
    let (name, properties) = split_state(input);
    if properties.is_empty() || transform == Transform::default() {
        return input.to_owned();
    }
    let mut values = Vec::new();
    for pair in properties.split(',') {
        let Some((key, value)) = pair.split_once('=') else {
            continue;
        };
        let new_key = if matches!(key, "north" | "south" | "east" | "west") {
            rotate_direction(transform, key, true)
        } else {
            key
        };
        values.push(format!(
            "{new_key}={}",
            transform_value(key, value, transform)
        ));
    }
    values.sort_unstable();
    format!("{name}[{}]", values.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::BlockVector3 as Point;

    #[test]
    fn rotate_properties_and_connection_names() {
        let transform = Transform::default().rotate(90., 0., 0.);
        for (input, output) in [
            ("oak_log[axis=z]", "oak_log[axis=x]"),
            (
                "chest[facing=north,type=left]",
                "chest[facing=east,type=left]",
            ),
            ("rail[shape=north_south]", "rail[shape=east_west]"),
            ("rail[shape=ascending_east]", "rail[shape=ascending_south]"),
            ("vine[east=true,north=false]", "vine[east=false,south=true]"),
            ("oak_sign[rotation=0]", "oak_sign[rotation=4]"),
        ] {
            assert_eq!(state(input, transform), output);
        }
    }

    #[test]
    fn mirror_stair_and_door_states() {
        let flip = Transform::default().flip(Point::EAST).flip(Point::UP);
        assert_eq!(
            state("oak_stairs[facing=east,half=top,shape=outer_left]", flip),
            "oak_stairs[facing=west,half=bottom,shape=outer_right]"
        );
        assert_eq!(state("oak_door[hinge=right]", flip), "oak_door[hinge=left]");
    }
}
