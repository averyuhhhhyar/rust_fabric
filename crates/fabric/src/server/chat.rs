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

/// Maximum number of child spans in a single tooltip.
pub const MAX_HOVER_SPANS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hover<'a> {
    Literal(Span<'a>),
    Translatable(&'a str),
    Styled(&'a [Span<'a>]),
}

/// One styled span of a message. Unspecified styles inherit the
/// normal chat style. Hover text may have a separate color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RichSpan<'a> {
    body: Span<'a>,
    hover: Option<Hover<'a>>,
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
        self.hover = Some(Hover::Literal(Span { text, color }));
        self
    }

    /// Attach a translation key without arguments. The client resolves it
    /// in its own locale independently of the visible span. Each tooltip
    /// setter replaces any previous tooltip.
    pub const fn hover_translatable(mut self, key: &'a str) -> Self {
        self.hover = Some(Hover::Translatable(key));
        self
    }

    /// Attach a tooltip with individually colored text spans.
    /// An empty slice sends an empty tooltip. Each tooltip setter
    /// replaces any previous tooltip. [Context::reply_rich]
    /// rejects a tooltip longer than [MAX_HOVER_SPANS] spans.
    pub const fn hover_styled(mut self, spans: &'a [Span<'a>]) -> Self {
        self.hover = Some(Hover::Styled(spans));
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
    const HEADER: usize = 6;
    const STYLED: i32 = 128;
    const TRANSLATED_HOVER: i32 = 256;
    let capacity = spans
        .len()
        .checked_mul(HEADER)
        .filter(|&n| n <= i32::MAX as usize)
        .ok_or_else(invalid)?;
    let mut runs = Vec::with_capacity(capacity);
    let mut units = 0usize;
    let mut append = |value: &str| -> Result<i32> {
        units = units
            .checked_add(value.encode_utf16().count())
            .ok_or_else(invalid)?;
        let end = i32::try_from(units).map_err(|_| invalid())?;
        text.push_str(value);
        Ok(end)
    };
    for span in spans {
        let end = append(span.body.text)?;
        // Each ordinary run is still six words. For a styled hover,
        // use the tint word as the count, followed by (end, tint) pairs.
        let header = runs.len();
        if header > i32::MAX as usize - HEADER {
            return Err(invalid());
        }
        let mut flags = span.flags;
        let (hover, tint) = match span.hover {
            Some(Hover::Literal(h)) => (append(h.text)?, color(h.color)),
            Some(Hover::Translatable(key)) => {
                flags |= TRANSLATED_HOVER;
                (append(key)?, -1)
            }
            Some(Hover::Styled(children)) => {
                if children.len() > MAX_HOVER_SPANS {
                    return Err(invalid());
                }
                if header + HEADER > i32::MAX as usize - 2 * children.len() {
                    return Err(invalid());
                }
                flags |= STYLED;
                runs.resize(header + HEADER, 0);
                let mut hover_end = end;
                for child in children {
                    hover_end = append(child.text)?;
                    runs.extend([hover_end, color(child.color)]);
                }
                (hover_end, children.len() as i32)
            }
            None => (-1, -1),
        };
        let (action, arg) = match span.click {
            Some(Click::Copy(value)) => (1, value),
            Some(Click::Suggest(value)) => (2, value),
            Some(Click::Run(value)) => (3, value),
            None => (0, ""),
        };
        let words = [
            end,
            hover,
            append(arg)?,
            color(span.body.color),
            tint,
            flags | action,
        ];
        if flags & STYLED == 0 {
            runs.extend(words);
        } else {
            runs[header..header + HEADER].copy_from_slice(&words);
        }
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
    fn translated_hover_preserves_body_kind_and_replacement_order() {
        let (text, words) = encode(&[
            RichSpan::new("🍂")
                .hover_styled(&[])
                .hover_translatable("key")
                .click(Click::Copy("🧭")),
            RichSpan::translatable("a").hover_translatable("b"),
            RichSpan::new("c")
                .hover_translatable("ignored")
                .hover("d", None),
            RichSpan::new("e")
                .hover_translatable("ignored")
                .hover_styled(&[]),
        ])
        .unwrap();
        assert_eq!(text, "🍂key🧭abcde");
        assert_eq!(
            words,
            [
                2, 5, 7, -1, -1, 257, 8, 9, 9, -1, -1, 320, 10, 11, 11, -1, -1, 0, 12, 12, 12, -1,
                0, 128
            ]
        );
    }

    #[test]
    fn hover_children_keep_offsets_for_actions_and_following_spans() {
        let children = [
            Span {
                text: "🔥",
                color: Some(0x55ff55),
            },
            Span {
                text: "軸",
                color: None,
            },
        ];
        let (text, runs) = encode(&[
            RichSpan::new("A")
                .hover_styled(&children)
                .click(Click::Run("/β")),
            RichSpan::new("B").hover_styled(&[]),
            RichSpan::new("C")
                .hover_styled(&children)
                .hover("last", None),
        ])
        .unwrap();
        assert_eq!(text, "A🔥軸/βBClast");
        assert_eq!(
            runs,
            [
                1, 4, 6, -1, 2, 131, 3, 0x55ff55, 4, -1, 7, 7, 7, -1, 0, 128, 8, 12, 12, -1, -1, 0
            ]
        );
    }

    #[test]
    fn hover_child_count_is_bounded_before_encoding() {
        let children = vec![
            Span {
                text: "",
                color: None
            };
            MAX_HOVER_SPANS + 1
        ];
        assert!(encode(&[RichSpan::new("a").hover_styled(&children)]).is_err());
        let (_, runs) =
            encode(&[RichSpan::new("b").hover_styled(&children[..MAX_HOVER_SPANS])]).unwrap();
        assert_eq!(runs.len(), 6 + 2 * MAX_HOVER_SPANS);
    }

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
