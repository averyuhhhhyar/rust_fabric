// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! Layout for command help, page navigation and message borders.

/// One entry per literal node in UTF-16 units, including nested literals.
/// WorldEdit reserves 47 characters and discards an unmatched odd column.
#[fabric::java_export(class = "dev.rustfabric.worldedit.ChatLayout", abi = "panama")]
fn border(lengths: &[i32]) -> i32 {
    let width = lengths.iter().copied().fold(0_i32, i32::wrapping_add);
    47_i32.wrapping_sub(width).max(0) / 2
}

/// Zero means the special empty first page. A negative count means invalid.
/// Preserve the JVM's floating-point ceiling and saturating narrowing even
/// for a custom box that explicitly chooses zero rows per page.
#[fabric::java_export(class = "dev.rustfabric.worldedit.ChatLayout", abi = "panama")]
fn pages(page: i32, size: i32, rows: i32) -> i32 {
    if page == 1 && size == 0 {
        return 0;
    }
    let count = (f64::from(size) / f64::from(rows)).ceil() as i32;
    if (1..=count).contains(&page) {
        count
    } else {
        -1
    }
}

/// Query the live size *after* the subclass observes its new current page.
/// Return the exclusive upper bound and write [start, previous, next].
/// Zero for either neighbor hides the corresponding navigation button.
#[fabric::java_export(class = "dev.rustfabric.worldedit.ChatLayout", abi = "panama")]
fn window(page: i32, count: i32, rows: i32, size: i32, fields: &mut [i32]) -> i32 {
    if fields.len() != 3 || !(1..=count).contains(&page) {
        return -1;
    }
    let previous = page - 1;
    let next = if page < count { page + 1 } else { 0 };
    fields.copy_from_slice(&[previous.wrapping_mul(rows), previous, next]);
    page.wrapping_mul(rows).min(size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_uses_nested_units_and_reserves_space_for_separators() {
        assert_eq!(border(&[]), 23);
        assert_eq!(border(&[40, 2, 1]), 2);
        assert_eq!(border(&[40, 2, 2]), 1);
        assert_eq!(border(&[40, 2, 3]), 1);
        assert_eq!(border(&[46]), 0);
        assert_eq!(border(&[200]), 0);
    }

    #[test]
    fn page_selection_observes_live_size_and_suppresses_invalid_links() {
        assert_eq!(pages(1, 0, 8), 0);
        assert_eq!(pages(2, 0, 8), -1);
        assert_eq!(pages(0, 100, 8), -1);
        assert_eq!(pages(3, 16, 8), -1);
        assert_eq!(pages(1, 1, 0), i32::MAX);
        assert_eq!(pages(1, 20, -1), -1);
        let count = pages(3, 17, 8);
        assert_eq!(count, 3);
        let mut fields = [-1; 3];
        assert_eq!(window(1, count, 8, 17, &mut fields), 8);
        assert_eq!(fields, [0, 0, 2]);
        assert_eq!(window(2, count, 8, 12, &mut fields), 12);
        assert_eq!(fields, [8, 1, 3]);
        assert_eq!(window(3, count, 8, 17, &mut fields), 17);
        assert_eq!(fields, [16, 2, 0]);
        assert_eq!(window(4, count, 8, 17, &mut fields), -1);
        assert_eq!(window(1, count, 8, 17, &mut fields[..2]), -1);
        assert_eq!(fields, [16, 2, 0]);
    }
}
