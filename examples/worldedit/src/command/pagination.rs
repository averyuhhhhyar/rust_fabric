// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! MessageBox and PaginationBox. The Java implementation counts UTF-16
//! units against a 47-character line. Only the requested page needs content.
use super::{
    Call,
    feedback::{ACCENT, ERROR, PRIMARY, SOFT, rich, span},
};
use crate::Result;
use fabric::server::chat::{Click, RichSpan};

const BORDER: &str = "-----------------------";
const WIDTH: usize = 47;
// PaginationBox uses the same layout for every actor unless the command
// explicitly calls formatForConsole. BiomeCommands and SnapshotCommands
// keep navigation, whereas SelectionCommands.distr opts into console output.
#[derive(Clone, Copy)]
struct Layout {
    per_page: usize,
    links: bool,
}

impl Layout {
    const STANDARD: Self = Self {
        per_page: 8,
        links: true,
    };

    fn distribution(is_player: bool) -> Self {
        Self {
            per_page: if is_player { 7 } else { 20 },
            links: is_player,
        }
    }

    fn window(self, page: i32, rows: usize) -> Option<Page> {
        let pages = rows.div_ceil(self.per_page);
        let index = usize::try_from(page).ok()?.checked_sub(1)?;
        if index >= pages {
            return None;
        }
        let start = index * self.per_page;
        Some(Page {
            index,
            pages,
            start,
            end: rows.min(start.saturating_add(self.per_page)),
            links: self.links,
            plain: false,
        })
    }
}

pub(super) fn border(len: usize) -> Option<&'static str> {
    let side = WIDTH.saturating_sub(len) / 2;
    (side != 0).then(|| &BORDER[..side - 1])
}

fn side(
    out: &mut Vec<RichSpan<'_>>,
    border: Option<&'static str>,
    left: bool,
    space: RichSpan<'static>,
) {
    let Some(border) = border else {
        return;
    };
    if !left {
        out.push(space);
    }
    if !border.is_empty() {
        out.push(rich(border, SOFT).strikethrough());
    }
    if left {
        out.push(space);
    }
}

fn link<'a>(caption: &'static str, command: &'a str) -> RichSpan<'a> {
    rich(caption, ACCENT)
        .hover("Click to navigate", None)
        .click(Click::Run(command))
}

pub(super) struct Page {
    index: usize,
    pages: usize,
    start: usize,
    end: usize,
    links: bool,
    plain: bool,
}

impl Page {
    /// Choose a window before building any hover text or other per-row data.
    pub fn select(call: &mut Call, page: i32, rows: usize) -> Result<Option<Self>> {
        Self::with_layout(call, page, rows, Layout::STANDARD)
    }

    // SnapshotCommands calls Actor.print directly and lets an invalid
    // page propagate to the command error handler. The ordinary listing
    // commands use Actor.printInfo and prepend their own error message.
    pub fn snapshots(page: i32, rows: usize) -> Result<Self> {
        Self::help(page, rows, true)
    }

    pub fn help(page: i32, rows: usize, player: bool) -> Result<Self> {
        let layout = if player {
            Layout::STANDARD
        } else {
            Layout::distribution(false)
        };
        let mut page = layout
            .window(page, rows)
            .ok_or_else(|| crate::Error::message("Invalid page number"))?;
        page.plain = true;
        Ok(page)
    }

    fn text<'a>(&self, text: &'a str) -> RichSpan<'a> {
        if self.plain {
            RichSpan::new(text)
        } else {
            rich(text, PRIMARY)
        }
    }

    // SchematicCommands passes a null page command to console users,
    // but does not increase the number of entries per page.
    pub fn schematics(call: &mut Call, page: i32, rows: usize) -> Result<Option<Self>> {
        Self::with_layout(
            call,
            page,
            rows,
            Layout {
                links: call.is_player,
                ..Layout::STANDARD
            },
        )
    }

    pub fn distribution(call: &mut Call, page: i32, rows: usize) -> Result<Option<Self>> {
        Self::with_layout(call, page, rows, Layout::distribution(call.is_player))
    }

    fn with_layout(
        call: &mut Call,
        page: i32,
        rows: usize,
        layout: Layout,
    ) -> Result<Option<Self>> {
        if page == 1 && rows == 0 {
            call.info("No results found.")?;
            return Ok(None);
        }
        let window = layout.window(page, rows);
        if window.is_none() {
            call.source.reply_styled(&[
                span("An error occurred", ERROR),
                span(": ", ERROR),
                span("Invalid page number", ERROR),
            ])?;
        }
        Ok(window)
    }

    pub fn range(&self) -> std::ops::Range<usize> {
        self.start..self.end
    }

    pub fn reply<'a, Row: IntoIterator<Item = RichSpan<'a>>>(
        &self,
        call: &mut Call,
        title: &str,
        command: &str,
        rows: impl Iterator<Item = Row>,
    ) -> Result<()> {
        let index = self.index;
        let pages = self.pages;
        let title_border = border(title.encode_utf16().count());
        let number = (index + 1).to_string();
        let count = pages.to_string();
        let previous = command.replace("%page%", &index.to_string());
        let next = command.replace("%page%", &(index + 2).to_string());
        let mut out = Vec::new();
        let space = self.text(" ");
        side(&mut out, title_border, true, space);
        out.push(rich(title, PRIMARY).bold());
        side(&mut out, title_border, false, space);
        for row in rows {
            out.push(self.text("\n"));
            for part in row {
                out.push(part);
            }
        }
        if pages > 1 {
            let has_prev = self.links && index != 0;
            let has_next = self.links && index + 1 < pages;
            let length = "Page  of ".len()
                + number.len()
                + count.len()
                + 4 * usize::from(has_prev)
                + 4 * usize::from(has_next);
            let footer_border = border(length);
            out.push(self.text("\n"));
            side(&mut out, footer_border, true, space);
            if has_prev {
                out.push(link("<<< ", &previous));
            }
            out.extend([
                rich("Page ", SOFT),
                rich(&number, ACCENT),
                rich(" of ", SOFT),
                rich(&count, ACCENT),
            ]);
            if has_next {
                out.push(link(" >>>", &next));
            }
            side(&mut out, footer_border, false, space);
        }
        call.source.reply_rich(&out)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recoloring_navigation_keeps_the_canonical_command() {
        let command = "/rustedit help -s -p 2";
        assert_eq!(
            link(">>>", command),
            RichSpan::new(">>>")
                .color(0xff8080)
                .hover("Click to navigate", None)
                .click(Click::Run(command))
        );
    }

    #[test]
    fn titles_and_page_links_use_java_character_counts() {
        for (text, count) in [
            ("Available Biomes", 14),
            ("Page 1 of 9 >>>", 15),
            ("<<< Page 2 of 9 >>>", 13),
        ] {
            assert_eq!(border(text.encode_utf16().count()).unwrap().len(), count);
        }
        assert_eq!(border(45), Some(""));
        assert_eq!(border(46), None);
        assert_eq!(border(50), None);
    }

    #[test]
    fn registry_lists_keep_eight_rows_and_navigation_for_console() {
        let page = Layout::STANDARD.window(2, 65).unwrap();
        assert_eq!(page.range(), 8..16);
        assert_eq!(page.pages, 9);
        assert!(page.links);
        assert_eq!(Layout::STANDARD.window(9, 65).unwrap().range(), 64..65);
        for invalid in [i32::MIN, 0, 10] {
            assert!(Layout::STANDARD.window(invalid, 65).is_none());
        }
    }

    #[test]
    fn snapshot_separators_inherit_without_changing_links() {
        let page = Page::snapshots(2, 9).unwrap();
        assert_eq!(page.range(), 8..9);
        assert!(page.links);
        assert_eq!(page.text(" "), RichSpan::new(" "));
        assert_eq!(page.text("\n"), RichSpan::new("\n"));
        assert_eq!(
            Layout::STANDARD.window(1, 9).unwrap().text("title"),
            rich("title", PRIMARY)
        );
        assert!(
            matches!(Page::snapshots(0,9),Err(crate::Error::User(text)) if text=="Invalid page number")
        );
        assert!(Page::snapshots(3, 9).is_err());
    }

    #[test]
    fn distribution_console_drops_navigation_and_expands_rows() {
        let console = Layout::distribution(false).window(2, 41).unwrap();
        assert_eq!(console.range(), 20..40);
        assert!(!console.links);
        let player = Layout::distribution(true).window(2, 41).unwrap();
        assert_eq!(player.range(), 7..14);
        assert!(player.links);
    }
}
