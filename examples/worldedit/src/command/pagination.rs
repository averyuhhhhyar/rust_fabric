// SPDX-FileCopyrightText: sk89q, WorldEdit team and contributors
// SPDX-License-Identifier: GPL-3.0-or-later
//! MessageBox and PaginationBox. The Java implementation counts UTF-16
//! units against a 47-character line. Only the requested page needs content.
use super::{
    Call,
    feedback::{GOLD, PURPLE, RED, YELLOW, rich, span},
};
use crate::Result;
use fabric::server::chat::{Click, RichSpan};

const BORDER: &str = "-----------------------";
const WIDTH: usize = 47;
const PER_PAGE: usize = 8;

fn border(len: usize) -> Option<&'static str> {
    let side = WIDTH.saturating_sub(len) / 2;
    (side != 0).then(|| &BORDER[..side - 1])
}

fn side(out: &mut Vec<RichSpan<'_>>, border: Option<&'static str>, left: bool) {
    let Some(border) = border else {
        return;
    };
    if !left {
        out.push(rich(" ", PURPLE));
    }
    if !border.is_empty() {
        out.push(rich(border, YELLOW).strikethrough());
    }
    if left {
        out.push(rich(" ", PURPLE));
    }
}

fn link<'a>(caption: &'static str, command: &'a str) -> RichSpan<'a> {
    rich(caption, GOLD)
        .hover("Click to navigate", None)
        .click(Click::Run(command))
}

pub(super) struct Page {
    index: usize,
    pages: usize,
    start: usize,
    end: usize,
}

impl Page {
    /// Choose a window before building any hover text or other per-row data.
    pub fn select(call: &mut Call, page: i32, rows: usize) -> Result<Option<Self>> {
        Self::with_rows(call, page, rows, PER_PAGE)
    }

    pub fn with_rows(
        call: &mut Call,
        page: i32,
        rows: usize,
        per_page: usize,
    ) -> Result<Option<Self>> {
        let per_page = if call.is_player { per_page } else { 20 };
        if page == 1 && rows == 0 {
            call.info("No results found.")?;
            return Ok(None);
        }
        let pages = rows.div_ceil(per_page);
        if page < 1 || page as usize > pages {
            call.source.reply_styled(&[
                span("An error occurred", RED),
                span(": ", RED),
                span("Invalid page number", RED),
            ])?;
            return Ok(None);
        }
        let index = page as usize - 1;
        Ok(Some(Self {
            index,
            pages,
            start: index * per_page,
            end: rows.min((index + 1) * per_page),
        }))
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
        side(&mut out, title_border, true);
        out.push(rich(title, PURPLE));
        side(&mut out, title_border, false);
        for row in rows {
            out.push(rich("\n", PURPLE));
            for part in row {
                out.push(part);
            }
        }
        if pages > 1 {
            let has_prev = index != 0;
            let has_next = index + 1 < pages;
            let length = "Page  of ".len()
                + number.len()
                + count.len()
                + 4 * usize::from(has_prev)
                + 4 * usize::from(has_next);
            let footer_border = border(length);
            out.push(rich("\n", PURPLE));
            side(&mut out, footer_border, true);
            if has_prev {
                out.push(link("<<< ", &previous));
            }
            out.extend([
                rich("Page ", YELLOW),
                rich(&number, GOLD),
                rich(" of ", YELLOW),
                rich(&count, GOLD),
            ]);
            if has_next {
                out.push(link(" >>>", &next));
            }
            side(&mut out, footer_border, false);
        }
        call.source.reply_rich(&out)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
