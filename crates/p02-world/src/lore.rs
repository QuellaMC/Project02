//! What is known about a world: its lore, passages of background that come
//! with its package, each a small text file of its own, `# ` and its title
//! on the first line, the words that bring it to mind on the second, and
//! then the passage, written about the world; and which of them a line
//! brings to mind.

use p02_core::is_one_line;

/// The most characters a passage's title holds, and a word that brings it
/// to mind.
const MOST_TITLE: usize = 64;
const MOST_WORD: usize = 40;

/// The most words that bring a passage to mind.
const MOST_WORDS: usize = 16;

/// The most passages a line brings to mind.
const MOST_BROUGHT: usize = 3;

/// What separates the words that bring a passage to mind: a comma, as
/// English writes it, and as Japanese and Chinese do.
const COMMAS: [char; 3] = [',', '、', '，'];

/// A passage of what is known about a world: its name, its file's without
/// `.md`; its title; the words that bring it to mind; and its text, its own
/// line breaks and blank lines kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Passage {
    name: String,
    title: String,
    words: Vec<String>,
    text: String,
}

/// Why a passage's file is not a passage: the first rule it breaks, in
/// words that read after the file's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PassageError {
    #[error("its first line must be \"# \" and a title of 1 to {MOST_TITLE} characters")]
    Title,
    #[error(
        "its second line must be 1 to {MOST_WORDS} words that bring it to mind, separated by \
         commas, each of 1 to {MOST_WORD} characters"
    )]
    Words,
    #[error("what follows its second line must not be blank")]
    Text,
}

impl Passage {
    /// The passage named `name` that `text`, its file, makes: `# ` and its
    /// title on the first line, the words that bring it to mind on the
    /// second, separated by commas, and the passage after them, without the
    /// white space at its two ends. A line may end as Windows ends one.
    ///
    /// # Errors
    ///
    /// [`PassageError`] naming the first rule `text` breaks.
    pub fn made(name: &str, text: &str) -> Result<Self, PassageError> {
        let text = text.replace("\r\n", "\n");
        let mut lines = text.splitn(3, '\n');
        let title = lines
            .next()
            .and_then(|line| line.strip_prefix("# "))
            .map(str::trim)
            .filter(|title| is_one_line(title, MOST_TITLE))
            .ok_or(PassageError::Title)?;
        let words = lines
            .next()
            .map(|line| line.split(COMMAS).map(str::trim).collect::<Vec<_>>())
            .filter(|words| {
                (1..=MOST_WORDS).contains(&words.len())
                    && words.iter().all(|word| is_one_line(word, MOST_WORD))
            })
            .ok_or(PassageError::Words)?;
        let passage = lines
            .next()
            .map(str::trim)
            .filter(|passage| !passage.is_empty())
            .ok_or(PassageError::Text)?;

        Ok(Self {
            name: name.to_owned(),
            title: title.to_owned(),
            words: words.into_iter().map(str::to_owned).collect(),
            text: passage.to_owned(),
        })
    }

    /// Its file's name without `.md`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub fn words(&self) -> &[String] {
        &self.words
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The passages of a world's `lore` that `line` brings to mind: the first
/// three, in the world's order, of those whose words it holds. Letter case
/// is ignored. A word is found where its characters stand in the line,
/// except that a word beginning with an ASCII letter or digit is not found
/// right after another ASCII letter or digit, and one ending with an ASCII
/// letter or digit is not found right before one. So `lock` is found in
/// "the lock." and in "Lock?" and not in "clock" or "locks", `the sea` is
/// not found in "the seat", and `湖` is found anywhere, because Japanese
/// puts no spaces between words.
#[must_use]
pub fn brought_to_mind<'a>(lore: &'a [Passage], line: &str) -> Vec<&'a Passage> {
    let line = line.to_lowercase();
    let letter_or_digit = |character: Option<char>| {
        character.is_some_and(|character| character.is_ascii_alphanumeric())
    };
    let holds = |word: &str| {
        let word = word.to_lowercase();
        let (first, last) = (word.chars().next(), word.chars().next_back());

        line.char_indices().any(|(at, _)| {
            line[at..].starts_with(&word)
                && !(letter_or_digit(first) && letter_or_digit(line[..at].chars().next_back()))
                && !(letter_or_digit(last)
                    && letter_or_digit(line[at + word.len()..].chars().next()))
        })
    };

    lore.iter()
        .filter(|passage| passage.words.iter().any(|word| holds(word)))
        .take(MOST_BROUGHT)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passage(name: &str, title: &str, words: &[&str], text: &str) -> Passage {
        Passage {
            name: name.to_owned(),
            title: title.to_owned(),
            words: words.iter().map(|word| (*word).to_owned()).collect(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn a_passage_is_its_title_the_words_that_bring_it_to_mind_and_its_text_as_written() {
        let longest_title = "湖".repeat(64);
        let longest_word = "w".repeat(40);
        let most_words = vec![longest_word.as_str(); 16];

        assert_eq!(
            Passage::made(
                "the-heron",
                "# The Heron \r\nheron, packet barge、 the packet，船\r\n\r\nThe Heron is the \
                 packet barge.\r\n\r\n  She leaves Carrow on Tuesday.\r\n\r\n",
            ),
            Ok(passage(
                "the-heron",
                "The Heron",
                &["heron", "packet barge", "the packet", "船"],
                "The Heron is the packet barge.\n\n  She leaves Carrow on Tuesday.",
            ))
        );
        assert_eq!(
            Passage::made(
                "longest",
                &format!("#  {longest_title}\n{}\nA lake.", most_words.join(",")),
            ),
            Ok(passage("longest", &longest_title, &most_words, "A lake."))
        );
    }

    #[test]
    fn a_passage_is_refused_by_the_first_rule_it_breaks_in_its_sentence() {
        let title = "its first line must be \"# \" and a title of 1 to 64 characters";
        let words = "its second line must be 1 to 16 words that bring it to mind, separated by \
                     commas, each of 1 to 40 characters";
        let text = "what follows its second line must not be blank";
        let too_long = format!("# {}\nheron\n\nText.", "湖".repeat(65));
        let too_many = format!("# The Heron\n{}\n\nText.", vec!["heron"; 17].join(", "));
        let too_wide = format!("# The Heron\n{}\n\nText.", "w".repeat(41));

        for (file, refusal) in [
            ("The Heron\nheron\n\nText.", title),
            ("#The Heron\nheron\n\nText.", title),
            ("#  \nheron\n\nText.", title),
            (too_long.as_str(), title),
            ("# The Heron", words),
            ("# The Heron\n\nText.", words),
            ("# The Heron\nheron, , barge\n\nText.", words),
            (too_many.as_str(), words),
            (too_wide.as_str(), words),
            ("# The Heron\nheron\n", text),
            ("# The Heron\r\nheron\r\n \r\n\t\r\n", text),
        ] {
            let refused = Passage::made("the-heron", file).unwrap_err();

            assert_eq!(refused.to_string(), refusal, "{file:?}");
        }
    }

    #[test]
    fn a_line_brings_to_mind_the_first_three_passages_in_the_worlds_order_whose_words_it_holds() {
        let lore = [
            passage("bench", "The Bench", &["Bench"], "Built from a barn door."),
            passage(
                "heron",
                "The Heron",
                &["heron", "packet barge"],
                "The post's barge.",
            ),
            passage("lake", "The Lake", &["湖"], "Above the seventh lock."),
            passage("lock", "The Lock", &["lock"], "The fourth of seven."),
            passage("sea", "The Sea", &["the sea"], "Nobody here has seen it."),
        ];

        for (line, brought) in [
            ("bench", vec!["bench"]),
            ("Is the LOCK open?", vec!["lock"]),
            ("(lock)", vec!["lock"]),
            ("lockが開かない", vec!["lock"]),
            ("門のlock", vec!["lock"]),
            ("a clock", vec![]),
            ("two locks", vec![]),
            ("lock9", vec![]),
            ("Did the packet barge come?", vec!["heron"]),
            ("down to the sea!", vec!["sea"]),
            ("the seat", vec![]),
            ("琵琶湖のほとり", vec!["lake"]),
            (
                "The heron by the lock, the bench and the sea",
                vec!["bench", "heron", "lock"],
            ),
            ("Good morning.", vec![]),
        ] {
            let names: Vec<&str> = brought_to_mind(&lore, line)
                .into_iter()
                .map(Passage::name)
                .collect();

            assert_eq!(names, brought, "{line:?}");
        }
    }
}
