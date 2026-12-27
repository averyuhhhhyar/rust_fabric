// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Build the click-field table once, in the running text library's enum
//! order. JVM component conversion never calls Rust per style or action.

const MC_1_21_5: i32 = 4325;

// Indices into StyleSerializer's JSON property names.
const UNSUPPORTED: i32 = 0;
const VALUE: i32 = 1;
const URL: i32 = 2;
const COMMAND: i32 = 3;
const PAGE: i32 = 4;

/// Return 0 for legacy fields, 1 for modern, or -1 for an inconsistent enum.
#[fabric::java_export(class = "dev.rustfabric.worldedit.StyleFormat", abi = "panama")]
fn layout(
    version: i32,
    open: i32,
    page: i32,
    run: i32,
    suggest: i32,
    copy: i32,
    fields: &mut [i32],
) -> i32 {
    let actions = [open, page, run, suggest, copy];
    for (i, &action) in actions.iter().enumerate() {
        if action as usize >= fields.len() || actions[..i].contains(&action) {
            return -1;
        }
    }
    if version < MC_1_21_5 {
        fields.fill(VALUE);
        return 0;
    }
    fields.fill(UNSUPPORTED);
    for (action, key) in actions
        .into_iter()
        .zip([URL, PAGE, COMMAND, COMMAND, VALUE])
    {
        fields[action as usize] = key;
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialect_changes_at_1215_without_assuming_action_order() {
        let mut fields = [-1; 6];
        assert_eq!(layout(4324, 4, 5, 0, 2, 1, &mut fields), 0);
        assert_eq!(fields, [VALUE; 6]);
        for version in [4325, i32::MAX] {
            assert_eq!(layout(version, 4, 5, 0, 2, 1, &mut fields), 1);
            assert_eq!(fields, [COMMAND, VALUE, COMMAND, UNSUPPORTED, URL, PAGE]);
        }
    }

    #[test]
    fn invalid_ordinals_leave_the_output_untouched() {
        let mut fields = [-1; 5];
        for open in [-1, 1, 5] {
            assert_eq!(layout(4325, open, 1, 2, 3, 4, &mut fields), -1);
            assert_eq!(fields, [-1; 5]);
        }
    }
}
