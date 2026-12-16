const TAG_NAMES: [&str; 2] = ["think", "reasoning"];

enum TagMatch {
    Tag {
        /// Just past the closing `>`.
        end: usize,
        closing: bool,
        name: &'static str,
        /// Only blank space between the name and the `>`: the one shape
        /// that closes a block.
        bare: bool,
    },
    /// A would-be tag cut off by another `<`, at `at`, before it could be
    /// told from text.
    Split {
        at: usize,
    },
    None,
}

enum NameMatch {
    Found(&'static str),
    /// Another `<` begins this far in, where the name had more to match.
    Cut(usize),
    Absent,
}

/// The text with the reasoning a model leaks into it dropped, by one
/// grammar. A block opens on `<think …>` or `<reasoning …>`, in any case
/// and with any blank space and attributes, and closes on the first bare
/// closing tag of the same name; the block is dropped whole, nested tags
/// and all. A block never closed runs to the end of the text, and a closing
/// tag outside any block closes one the text began inside, so what came
/// before it is dropped, all but the would-be tags it cuts off. What is
/// taken out is read as never written: the text on its two sides is read
/// again as one, so no tag is spelled across it, and what is left reads
/// back as itself.
#[must_use]
pub fn scrub_reasoning_blocks(text: &str) -> String {
    let mut text = text.to_owned();
    let mut cursor = 0;

    while let Some(offset) = text[cursor..].find('<') {
        let tag_start = cursor + offset;
        let (start, found) = match match_tag(&text, tag_start) {
            TagMatch::Split { at } => cutting_tag(&text, at),
            found => (tag_start, found),
        };

        match found {
            TagMatch::Tag {
                end, closing: true, ..
            } => {
                text.replace_range(start..end, "");
                text.replace_range(..tag_start, "");
                cursor = 0;
            }
            TagMatch::Tag { end, name, .. } => {
                let Some(close) = block_end(&text, end, name) else {
                    text.truncate(tag_start);
                    break;
                };

                text.replace_range(start..close, "");
                cursor = tag_start;
            }
            TagMatch::Split { .. } | TagMatch::None => cursor = tag_start + 1,
        }
    }

    text
}

/// Inside a block nothing is read but its closing tag, so no would-be tag
/// waits for the tag that cuts it.
fn block_end(text: &str, from: usize, open: &str) -> Option<usize> {
    let mut cursor = from;

    while let Some(offset) = text[cursor..].find('<') {
        let tag_start = cursor + offset;

        cursor = match match_tag(text, tag_start) {
            TagMatch::Tag {
                end,
                closing: true,
                name,
                bare: true,
            } if name == open => return Some(end),
            TagMatch::Tag { end, .. } => end,
            TagMatch::Split { .. } | TagMatch::None => tag_start + 1,
        };
    }

    None
}

fn match_tag(text: &str, start: usize) -> TagMatch {
    let mut index = skip_blank(text, start + 1);
    let closing = text.as_bytes().get(index) == Some(&b'/');

    if closing {
        index = skip_blank(text, index + 1);
    }

    let name = match match_tag_name(&text.as_bytes()[index..]) {
        NameMatch::Found(name) => name,
        NameMatch::Cut(offset) => return TagMatch::Split { at: index + offset },
        NameMatch::Absent => return TagMatch::None,
    };

    index += name.len();

    // Only blank space, `/` or `>` ends a tag's name: `<thinking>` and
    // `<think-aloud>` are other tags.
    match text[index..].chars().next() {
        Some('<') => return TagMatch::Split { at: index },
        Some(next) if next.is_whitespace() || next == '/' || next == '>' => {}
        _ => return TagMatch::None,
    }

    let Some(offset) = text[index..].find('>') else {
        return TagMatch::None;
    };
    let tag_end = index + offset;

    TagMatch::Tag {
        end: tag_end + 1,
        closing,
        name,
        bare: text[index..tag_end].trim().is_empty(),
    }
}

/// The tag that cuts off a run of would-be tags, each cut off by the next,
/// and where it starts.
fn cutting_tag(text: &str, mut at: usize) -> (usize, TagMatch) {
    loop {
        match match_tag(text, at) {
            TagMatch::Split { at: next } => at = next,
            found => return (at, found),
        }
    }
}

fn match_tag_name(available: &[u8]) -> NameMatch {
    for name in TAG_NAMES {
        let matched = available
            .iter()
            .zip(name.as_bytes())
            .take_while(|(byte, expected)| byte.eq_ignore_ascii_case(expected))
            .count();

        if matched == name.len() {
            return NameMatch::Found(name);
        }

        if available.get(matched) == Some(&b'<') {
            return NameMatch::Cut(matched);
        }
    }

    NameMatch::Absent
}

fn skip_blank(text: &str, start: usize) -> usize {
    text[start..]
        .char_indices()
        .find(|(_, character)| !character.is_whitespace())
        .map_or(text.len(), |(offset, _)| start + offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The grammar, whole: what the judge and the adapters rely on.
    const CASES: [(&str, &str); 17] = [
        ("<think>plan</think>Hello", "Hello"),
        ("a <reasoning kind=\"x\">\nplan\n</reasoning> b", "a  b"),
        ("<THINK>plan</Think>Hello", "Hello"),
        ("< think >plan</ think >Hello", "Hello"),
        ("<think>a<think>b</think>c", "c"),
        ("<think>a</reasoning>b</think>c", "c"),
        ("<thinking>x</thinking>", "<thinking>x</thinking>"),
        (
            "<think-aloud>a</think-aloud> <reasoning:note>b</reasoning:note>",
            "<think-aloud>a</think-aloud> <reasoning:note>b</reasoning:note>",
        ),
        ("x < y and a<b", "x < y and a<b"),
        ("3 <<think>check</think> 5", "3 < 5"),
        ("<th<think>a</think>ink>b</think>c", "c"),
        ("<<think>plan</think>think>secret", ""),
        ("<thin", "<thin"),
        ("plain text", "plain text"),
        ("<think>still thinking about it", ""),
        ("<think/>", ""),
        ("<think>a</think foo>b", ""),
    ];

    /// A closing tag outside any block: what came before it was reasoning.
    const STRAY: [(&str, &str); 4] = [
        ("a </think> b", " b"),
        ("<think>a</think>b</think>", ""),
        ("plan it</think>Hello", "Hello"),
        ("a <th</think>ink>secret", ""),
    ];

    #[test]
    fn the_grammar_drops_each_block_and_what_is_left_reads_back_as_itself() {
        for (input, expected) in CASES {
            assert_eq!(scrub_reasoning_blocks(input), expected, "{input:?}");
            assert_eq!(scrub_reasoning_blocks(expected), expected, "{input:?}");
        }

        for (input, expected) in STRAY {
            assert_eq!(scrub_reasoning_blocks(input), expected, "{input:?}");
        }
    }
}
