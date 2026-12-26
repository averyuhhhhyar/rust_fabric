//! Literal and translatable command feedback with style, hover text and click actions.
//! All runs of a message cross the command bridge together.
use super::commands::{Context, Span, invalid};
use crate::Result;
use jni::{
    JValue, jni_sig, jni_str,
    objects::{Auto, JIntArray},
};

/// An explicit action performed by the client when the user clicks a span.
/// Minecraft still applies its normal chat, command and permission rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Click<'a> {
    Copy(&'a str),
    Suggest(&'a str),
    Run(&'a str),
}

/// One styled span of a message. Unspecified styles inherit the
/// normal chat style. Hover text may have a separate color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RichSpan<'a> {
    body: Span<'a>,
    hover: Option<Span<'a>>,
    click: Option<Click<'a>>,
    flags: i32,
}

impl<'a> RichSpan<'a> {
    pub const fn new(text: &'a str) -> Self {
        Self {
            body: Span { text, color: None },
            hover: None,
            click: None,
            flags: 0,
        }
    }

    /// A translation key without format arguments. The client resolves the
    /// key in its current locale and resource packs. Use `new` for literals.
    pub const fn translatable(key: &'a str) -> Self {
        let mut span = Self::new(key);
        span.flags |= 64;
        span
    }

    pub const fn color(mut self, rgb: u32) -> Self {
        self.body.color = Some(rgb);
        self
    }

    pub const fn hover(mut self, text: &'a str, color: Option<u32>) -> Self {
        self.hover = Some(Span { text, color });
        self
    }

    pub const fn click(mut self, click: Click<'a>) -> Self {
        self.click = Some(click);
        self
    }

    pub const fn bold(mut self) -> Self {
        self.flags |= 4;
        self
    }

    pub const fn italic(mut self) -> Self {
        self.flags |= 8;
        self
    }

    pub const fn underlined(mut self) -> Self {
        self.flags |= 16;
        self
    }

    pub const fn strikethrough(mut self) -> Self {
        self.flags |= 32;
        self
    }
}

fn color(rgb: Option<u32>) -> i32 {
    rgb.map_or(-1, |rgb| (rgb & 0xffffff) as i32)
}

// Java String substring offsets count UTF-16 code units. Keep the optional
// hover and action payload next to each literal to avoid a String[] and a
// JNI local reference per fragment. -1 distinguishes an absent hover from "".
fn encode(spans: &[RichSpan<'_>]) -> Result<(String, Vec<i32>)> {
    let mut text = String::new();
    let mut runs = Vec::with_capacity(spans.len() * 6);
    let mut units = 0usize;
    let mut append = |value: &str| -> Result<i32> {
        units += value.encode_utf16().count();
        let end = i32::try_from(units).map_err(|_| invalid())?;
        text.push_str(value);
        Ok(end)
    };
    for span in spans {
        let end = append(span.body.text)?;
        let (hover, tint) = match span.hover {
            Some(h) => (append(h.text)?, color(h.color)),
            None => (-1, -1),
        };
        let (action, arg) = match span.click {
            Some(Click::Copy(value)) => (1, value),
            Some(Click::Suggest(value)) => (2, value),
            Some(Click::Run(value)) => (3, value),
            None => (0, ""),
        };
        runs.extend([
            end,
            hover,
            append(arg)?,
            color(span.body.color),
            tint,
            span.flags | action,
        ]);
    }
    Ok((text, runs))
}

impl Context<'_, '_> {
    /// Send one message with optional hover text and click actions.
    /// Use `reply` or `reply_styled` for simpler messages.
    pub fn reply_rich(&mut self, spans: &[RichSpan<'_>]) -> Result<()> {
        if !fabric_bindings::SERVER_CHAT {
            return fabric_bindings::omitted("__rustfabric_use_v2[server.chat]__");
        }
        let (text, runs) = encode(spans)?;
        let text = Auto::new(self.env.new_string(text)?);
        let styles = Auto::new(JIntArray::new(self.env, runs.len())?);
        styles.set_region(self.env, 0, &runs)?;
        self.env
            .call_method(
                self.raw,
                jni_str!("replyRich"),
                jni_sig!("(Ljava/lang/String;[I)V"),
                &[JValue::Object(&text), JValue::Object(&styles)],
            )?
            .v()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_keys_remain_distinct_from_equivalent_literals() {
        let (text, runs) = encode(&[
            RichSpan::new("🎨"),
            RichSpan::translatable("a.b").hover("🖌", None).bold(),
            RichSpan::new("a.b"),
        ])
        .unwrap();
        assert_eq!(text, "🎨a.b🖌a.b");
        assert_eq!(
            runs,
            [
                2, -1, 2, -1, -1, 0, 5, 7, 7, -1, -1, 68, 10, -1, 10, -1, -1, 0
            ]
        );
    }

    #[test]
    fn runs_address_utf16_literals_hovers_and_click_actions() {
        let (text, runs) = encode(&[
            RichSpan::new("🪓")
                .color(0xffff55)
                .hover("軸", Some(0x888888))
                .click(Click::Copy("🚀"))
                .bold(),
            RichSpan::new("α")
                .strikethrough()
                .click(Click::Suggest("/a")),
            RichSpan::new("b")
                .hover("", None)
                .italic()
                .underlined()
                .click(Click::Run("/b")),
            RichSpan::new("!"),
        ])
        .unwrap();
        assert_eq!(text, "🪓軸🚀α/ab/b!");
        assert_eq!(
            runs,
            [
                2, 3, 5, 0xffff55, 0x888888, 5, 6, -1, 8, -1, -1, 34, 9, 9, 11, -1, -1, 27, 12, -1,
                12, -1, -1, 0,
            ]
        );
    }
}
