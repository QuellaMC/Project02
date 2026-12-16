//! Her translator, for a character who speaks a language of her own, as
//! her settings have it now: one plain completion of a model puts the
//! person's line into her language, or her message into the person's, as
//! her settings say how, and its answer comes to the translation, the
//! message as it was, or why none came. Words of her world, names and
//! notes, go as one list in one completion, the person's into her language
//! or hers into theirs, and its answer comes to a translation of each, or
//! why none came.

use std::borrow::Cow;
use std::num::NonZeroUsize;
use std::sync::Arc;

use p02_config::{HostSettings, TranslationWord};
use p02_contracts::{RoleModelAdapter, TextCompletion, TextCompletionRequest};
use p02_core::{BlankTextError, LanguageTag, SpeakerName, VisibleMessageRole, VisibleText};
use p02_role_model::Person;
use p02_shared::sentence;
use serde_json::Value;

use crate::character::{plan_sign_in, translator};
use crate::daemon::Daemon;

/// The most a translation is asked to hold.
const MAX_OUTPUT_CHARS: NonZeroUsize = NonZeroUsize::new(16_384).expect("16,384 is not zero");

/// How much of a message the translator reads for context.
const CONTEXT_CHARS: usize = 500;

/// Why a translation came to nothing, when the service answered blank.
const BLANK: &str = "the AI service answered with nothing.";

/// Why a translation came to nothing, when her model has no plain
/// completion.
const UNSUPPORTED: &str = "this AI model cannot translate.";

/// Why words of her world came to nothing, when the service's answer held
/// no list of a translation for each.
const UNLISTED: &str = "the AI service did not answer with a translation for each.";

/// What a request calls a person who has chosen no name: the one they go
/// by until then would read as the translator itself.
const UNNAMED: &str = "User";

/// Her translator as her settings have it now: who it is between, and
/// those settings, which say the model it asks.
#[derive(Debug)]
pub(crate) struct HerTranslator {
    pub(crate) between: Between,
    host: HostSettings,
}

/// A message of a chat as its author wrote it, and whose it is: the
/// person's or hers, whatever name it was said under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Said<'a> {
    pub(crate) role: VisibleMessageRole,
    pub(crate) text: &'a VisibleText,
}

/// What a translator answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Translation {
    /// The message, put into the other language.
    Translated(VisibleText),
    /// The message is in that language already.
    Already,
    /// None came: why, in a sentence.
    Failed(String),
}

/// Who a translation is between, as its request names them, her language
/// by its tag, the language the person reads when they chose one, and her
/// notes: how some of her words are put, and how she sounds.
#[derive(Debug)]
pub(crate) struct Between {
    person: String,
    her: SpeakerName,
    language: LanguageTag,
    theirs: Option<LanguageTag>,
    words: Vec<TranslationWord>,
    tone: Option<String>,
}

impl HerTranslator {
    /// Hers as `host`, her settings, have her, `her` her display name,
    /// while they say someone translates between her and the person, as
    /// [`Between::of`] says.
    pub(crate) fn of(host: &HostSettings, her: SpeakerName) -> Option<Self> {
        Some(Self {
            between: Between::of(host, her)?,
            host: host.clone(),
        })
    }

    /// The model it asks, as her settings have it now, through `daemon`;
    /// or what it needs for one.
    pub(crate) fn model(&self, daemon: &Daemon) -> Result<Arc<dyn RoleModelAdapter>, String> {
        let world = daemon.world();

        translator(
            world,
            &daemon.downgrade(),
            &self.host,
            plan_sign_in(world, &self.host).as_ref(),
        )
    }

    /// The person's `line`, after `before`, put into her language by the
    /// model `daemon` builds it now, which fails it saying what it needs
    /// while it has none.
    pub(crate) async fn for_her(
        &self,
        daemon: &Daemon,
        line: &VisibleText,
        before: &[Said<'_>],
    ) -> Translation {
        match self.model(daemon) {
            Ok(model) => self.between.for_her(model.as_ref(), line, before).await,
            Err(needed) => Translation::Failed(needed),
        }
    }

    /// Her `message`, after `before`, put into the person's language, as
    /// [`Between::for_person`] says with `newest`, by the model `daemon`
    /// builds it now, which fails it saying what it needs while it has
    /// none.
    pub(crate) async fn for_person(
        &self,
        daemon: &Daemon,
        message: &VisibleText,
        before: &[Said<'_>],
        newest: Option<&VisibleText>,
    ) -> Translation {
        match self.model(daemon) {
            Ok(model) => {
                self.between
                    .for_person(model.as_ref(), message, before, newest)
                    .await
            }
            Err(needed) => Translation::Failed(needed),
        }
    }
}

impl Between {
    /// Between the person and `her`, by her display name, as `host`, her
    /// settings, have them: her speaking the language they say, the person
    /// by the name they go by, reading the language they chose, if they
    /// did, and her notes. None while her settings say no language of
    /// hers, or the one the person chose is hers, the two tags equal but
    /// for case: nobody translates.
    pub(crate) fn of(host: &HostSettings, her: SpeakerName) -> Option<Self> {
        let language = host.language.clone()?;
        let theirs = host.user_language.clone();

        if theirs
            .as_ref()
            .is_some_and(|theirs| theirs.as_str().eq_ignore_ascii_case(language.as_str()))
        {
            return None;
        }

        Some(Self {
            person: called(&host.user_display_name),
            her,
            language,
            theirs,
            words: host.translation_words.clone(),
            tone: host.translation_tone.clone(),
        })
    }

    /// The person's `line`, after `before`, put into her language by
    /// `model`.
    pub(crate) async fn for_her(
        &self,
        model: &dyn RoleModelAdapter,
        line: &VisibleText,
        before: &[Said<'_>],
    ) -> Translation {
        translation(
            model.complete_text(&self.line_request(line, before)).await,
            line,
        )
    }

    /// Her `message`, after `before`, put by `model` into the language the
    /// person chose, else into that of their newest message as they wrote
    /// it, `newest`, or into English, the app's own, while they never
    /// wrote.
    pub(crate) async fn for_person(
        &self,
        model: &dyn RoleModelAdapter,
        message: &VisibleText,
        before: &[Said<'_>],
        newest: Option<&VisibleText>,
    ) -> Translation {
        translation(
            model
                .complete_text(&self.message_request(message, before, newest))
                .await,
            message,
        )
    }

    /// `words` of her world, names and notes as the person wrote them, put
    /// into her language by `model` in one request: her words for each, in
    /// their order; or why none came, in a sentence.
    pub(crate) async fn words_for_her(
        &self,
        model: &dyn RoleModelAdapter,
        words: &[&str],
    ) -> Result<Vec<String>, String> {
        let Self { person, her, .. } = self;
        let notes = self.words(&format!(
            "Words {her} uses, and how each is put for {person}. Where what {person} wrote means \
             one of them, write her word:"
        ));
        let request = self.words_request(&self.put_in_hers("each of them"), notes, None, words);

        listed(model.complete_text(&request).await, words.len())
    }

    /// `words` of her world, as her words have them, put by `model` in one
    /// request into the language the person chose, else into that of their
    /// newest message as they wrote it, `newest`, or into English while
    /// they never wrote: the person's words for each, in their order; or why
    /// none came, in a sentence.
    pub(crate) async fn words_for_person(
        &self,
        model: &dyn RoleModelAdapter,
        words: &[&str],
        newest: Option<&VisibleText>,
    ) -> Result<Vec<String>, String> {
        let (into, newest) = self.put_in_theirs("each of them", newest);
        let request = self.words_request(&into, self.person_notes(), newest, words);

        listed(model.complete_text(&request).await, words.len())
    }

    /// What the person is told of a message of hers that could not be put
    /// into their language, for `reason`.
    pub(crate) fn untranslated(&self, reason: &str) -> String {
        sentence(&format!(
            "A message of {}'s was not translated: {reason}",
            self.her
        ))
    }

    /// What the person is told of words in her world, its names or what
    /// she says she is doing, that could not be put into their language,
    /// for `reason`.
    pub(crate) fn world_untranslated(&self, reason: &str) -> String {
        sentence(&format!(
            "Words in {}'s world were not translated: {reason}",
            self.her
        ))
    }

    fn line_request(&self, line: &VisibleText, before: &[Said<'_>]) -> TextCompletionRequest {
        let Self { person, her, .. } = self;
        let words = self.words(&format!(
            "Words {her} uses, and how each is put for {person}. Where {person}'s message means \
             one of them, write her word:"
        ));

        self.request(
            &self.put_in_hers(&format!("{person}'s message")),
            words,
            self.input(before, None, VisibleMessageRole::User, line),
        )
    }

    fn message_request(
        &self,
        message: &VisibleText,
        before: &[Said<'_>],
        newest: Option<&VisibleText>,
    ) -> TextCompletionRequest {
        let (into, newest) = self.put_in_theirs(&format!("{}'s message", self.her), newest);

        self.request(
            &into,
            self.person_notes(),
            self.input(before, newest, VisibleMessageRole::Character, message),
        )
    }

    /// What says to put `what` into her language, by its tag.
    fn put_in_hers(&self, what: &str) -> String {
        let Self { her, language, .. } = self;

        format!("Put {what} into {her}'s language, the one with the language tag \"{language}\".")
    }

    /// What says to put `what` into the language the person chose, by its
    /// tag, else into that of their newest message, `newest`, which the
    /// translator then reads too, as they wrote it, or into English while
    /// they never wrote; and that message, when it is read.
    fn put_in_theirs(&self, what: &str, newest: Option<&VisibleText>) -> (String, Option<String>) {
        let Self { person, theirs, .. } = self;

        match (theirs, newest) {
            (Some(theirs), _) => (
                format!(
                    "Put {what} into {person}'s language, the one with the language tag \
                     \"{theirs}\"."
                ),
                None,
            ),
            (None, Some(newest)) => (
                format!(
                    "Put {what} into the language {person} writes in, which {person}'s newest \
                     message shows."
                ),
                Some(format!(
                    "{person}'s newest message:\n\n{}",
                    cut(newest.as_str())
                )),
            ),
            (None, None) => (format!("Put {what} into English."), None),
        }
    }

    /// Her notes for putting her words into the person's language, each a
    /// paragraph: how some of her words are put, and how she sounds.
    fn person_notes(&self) -> impl Iterator<Item = String> {
        let words = self.words(&format!(
            "How some of her words are to be put. On the left what she writes, on the right how \
             {} is to read it, or what it means:",
            self.person
        ));
        let tone = self
            .tone
            .as_ref()
            .map(|tone| format!("How she sounds: {tone}"));

        words.into_iter().chain(tone)
    }

    /// A request to put `words` of her world into another language as
    /// `into` says, after which `notes` say how to put her, each a
    /// paragraph, the translator reading the person's `newest` message when
    /// it is given, then the words, a JSON array of strings.
    fn words_request(
        &self,
        into: &str,
        notes: impl IntoIterator<Item = String>,
        newest: Option<String>,
        words: &[&str],
    ) -> TextCompletionRequest {
        let Self { person, her, .. } = self;
        let paragraphs: Vec<String> = [
            format!(
                "You translate words of the world {her} lives in: names of places and of the \
                 things in them, notes left with things, and what {her} says she is doing. \
                 {person} and {her} write in different languages, and each reads the other's \
                 words through you. Neither of them sees you."
            ),
            into.to_owned(),
            "Translate each of them whole and nothing else: add nothing, leave nothing out, \
             explain nothing. Keep a note's line breaks, its emoji and its tone."
                .to_owned(),
        ]
        .into_iter()
        .chain(notes)
        .chain([
            "They come as a JSON array of strings. Answer with a JSON array of strings alone, the \
             translation of each in the same order. If one is already in that language, give it \
             back unchanged."
                .to_owned(),
        ])
        .collect();
        let listed = serde_json::to_string_pretty(words).expect("strings are JSON");

        TextCompletionRequest {
            instructions: paragraphs.join("\n\n"),
            input: newest
                .into_iter()
                .chain([format!("The words to translate:\n\n{listed}")])
                .collect::<Vec<_>>()
                .join("\n\n"),
            max_output_chars: MAX_OUTPUT_CHARS,
        }
    }

    /// A request to put a message into another language as `into` says,
    /// after which `notes` say how to put her, each a paragraph, the
    /// translator reading `input`.
    fn request(
        &self,
        into: &str,
        notes: impl IntoIterator<Item = String>,
        input: String,
    ) -> TextCompletionRequest {
        let Self { person, her, .. } = self;
        let paragraphs: Vec<String> = [
            format!(
                "You translate one message in a private conversation between two people, \
                 {person} and {her}. They write in different languages, and each reads the other \
                 through you. Neither of them sees you."
            ),
            into.to_owned(),
            "Translate all of it and nothing else: add nothing, leave nothing out, explain \
             nothing, and do not answer it. Keep its line breaks, its emoji and its tone."
                .to_owned(),
        ]
        .into_iter()
        .chain(notes)
        .chain([
            "If the message is already in that language, give it back unchanged. Answer with the \
             translation alone."
                .to_owned(),
        ])
        .collect();

        TextCompletionRequest {
            instructions: paragraphs.join("\n\n"),
            input,
            max_output_chars: MAX_OUTPUT_CHARS,
        }
    }

    /// Her words under `heading`, a line each, what she writes and then how
    /// it is put; none while she has none.
    fn words(&self, heading: &str) -> Option<String> {
        (!self.words.is_empty()).then(|| {
            let lines: Vec<String> = self
                .words
                .iter()
                .map(|word| format!("- {} → {}", word.hers, word.shown))
                .collect();

            format!("{heading}\n{}", lines.join("\n"))
        })
    }

    /// What the translator reads, a part with nothing to say left out: the
    /// conversation `before` the message, each message under the name of
    /// whose it is, then the person's `newest` message, then the message
    /// to translate, whose author is `author`, whole.
    fn input(
        &self,
        before: &[Said<'_>],
        newest: Option<String>,
        author: VisibleMessageRole,
        message: &VisibleText,
    ) -> String {
        let conversation = (!before.is_empty()).then(|| {
            let said: Vec<String> = before
                .iter()
                .map(|said| format!("{}: {}", self.name(said.role), cut(said.text.as_str())))
                .collect();

            format!(
                "The conversation so far, for context only:\n\n{}",
                said.join("\n")
            )
        });
        let translated = format!(
            "The message to translate, from {}:\n\n{message}",
            self.name(author)
        );

        conversation
            .into_iter()
            .chain(newest)
            .chain([translated])
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    /// What the request calls the author of a message of `role`.
    fn name(&self, role: VisibleMessageRole) -> &str {
        match role {
            VisibleMessageRole::User => &self.person,
            VisibleMessageRole::Character => self.her.as_str(),
        }
    }
}

/// What a request calls the person who goes by `name`: [`UNNAMED`] while
/// they have chosen no name.
pub(crate) fn called(name: &SpeakerName) -> String {
    match Person::of(name) {
        Person::Named(name) => name.to_string(),
        Person::Unnamed => UNNAMED.to_owned(),
    }
}

/// `text` whole while it holds at most [`CONTEXT_CHARS`] characters, else
/// its first [`CONTEXT_CHARS`] and an ellipsis.
fn cut(text: &str) -> Cow<'_, str> {
    match text.char_indices().nth(CONTEXT_CHARS) {
        Some((end, _)) => Cow::Owned(format!("{}…", &text[..end])),
        None => Cow::Borrowed(text),
    }
}

/// What `answer` comes to for the message `written`: made into a message's
/// text, the translation, or the message already in that language when it
/// is what was written; or why none came.
fn translation(answer: TextCompletion, written: &VisibleText) -> Translation {
    match answer {
        TextCompletion::Completed { text, .. } => match VisibleText::normalize(&text) {
            Ok(translated) if translated == *written => Translation::Already,
            Ok(translated) => Translation::Translated(translated),
            Err(BlankTextError) => Translation::Failed(BLANK.to_owned()),
        },
        TextCompletion::Failed { reason } => Translation::Failed(reason),
        TextCompletion::Unsupported => Translation::Failed(UNSUPPORTED.to_owned()),
    }
}

/// What `answer` comes to for `count` words of her world put into another
/// language in one request: the translation of each, in their order, made
/// into a text as a person sees one; or why none came. It is the JSON array
/// of strings the answer holds, as [`array_in`] finds it.
fn listed(answer: TextCompletion, count: usize) -> Result<Vec<String>, String> {
    array_in(answer, UNSUPPORTED, UNLISTED)?
        .iter()
        .map(|word| {
            word.as_str()
                .and_then(|word| VisibleText::normalize(word).ok())
                .map(|word| word.as_str().to_owned())
        })
        .collect::<Option<Vec<String>>>()
        .filter(|words| words.len() == count)
        .ok_or_else(|| UNLISTED.to_owned())
}

/// The JSON array a plain completion's `answer` holds, from its first `[`
/// to its last `]`, so a fence or a word around it does not matter; or why
/// none came, in a sentence: the service's failure, a blank answer,
/// `unsupported` for a model with no plain completion, or `unlisted` when
/// it holds no array.
pub(crate) fn array_in(
    answer: TextCompletion,
    unsupported: &str,
    unlisted: &str,
) -> Result<Vec<Value>, String> {
    let text = match answer {
        TextCompletion::Completed { text, .. } => text,
        TextCompletion::Failed { reason } => return Err(reason),
        TextCompletion::Unsupported => return Err(unsupported.to_owned()),
    };

    if text.trim().is_empty() {
        return Err(BLANK.to_owned());
    }

    text.find('[')
        .zip(text.rfind(']'))
        .and_then(|(start, end)| text.get(start..=end))
        .and_then(|array| serde_json::from_str(array).ok())
        .ok_or_else(|| unlisted.to_owned())
}

#[cfg(test)]
mod tests {
    use p02_contracts::ProviderName;

    use super::*;

    fn name(name: &str) -> SpeakerName {
        SpeakerName::new(name).unwrap()
    }

    fn text(text: &str) -> VisibleText {
        VisibleText::normalize(text).unwrap()
    }

    /// Between the person who goes by `person` and Kana, who speaks
    /// Japanese, nothing chosen or noted of how she is put.
    fn between_with(person: &str) -> Between {
        Between {
            person: called(&name(person)),
            her: name("Kana"),
            language: LanguageTag::parse("ja").unwrap(),
            theirs: None,
            words: Vec::new(),
            tone: None,
        }
    }

    /// Between Sam and Kana, as [`between_with`] has them.
    fn between() -> Between {
        between_with("Sam")
    }

    /// A message of the person's, as written.
    fn theirs(text: &VisibleText) -> Said<'_> {
        Said {
            role: VisibleMessageRole::User,
            text,
        }
    }

    /// A message of hers.
    fn hers(text: &VisibleText) -> Said<'_> {
        Said {
            role: VisibleMessageRole::Character,
            text,
        }
    }

    /// The instructions of a request, putting a message into another
    /// language as `into` says, then saying `notes` of how to put her.
    fn instructions(into: &str, notes: &[&str]) -> String {
        [
            "You translate one message in a private conversation between two people, Sam and \
             Kana. They write in different languages, and each reads the other through you. \
             Neither of them sees you.",
            into,
            "Translate all of it and nothing else: add nothing, leave nothing out, explain \
             nothing, and do not answer it. Keep its line breaks, its emoji and its tone.",
        ]
        .into_iter()
        .chain(notes.iter().copied())
        .chain([
            "If the message is already in that language, give it back unchanged. Answer with the \
             translation alone.",
        ])
        .collect::<Vec<_>>()
        .join("\n\n")
    }

    /// A line is asked for in her language by her tag, after the messages
    /// before it, none in a conversation's first; her message in the
    /// language of the person's newest message, which the request quotes,
    /// or in English while they never wrote; each whole, of at most 16,384
    /// characters. Each message is under the name of whose it is, whatever
    /// name it was said under, and a person who has chosen no name is
    /// called User, not the name that would read as the translator itself.
    #[test]
    fn a_request_says_into_which_language_after_what_word_for_word() {
        let (line, answer) = (text("Tea?\nNow?"), text("いただきます。"));
        let before = [theirs(&line), hers(&answer)];
        let first = between().line_request(&line, &[]);
        let answered = between().message_request(&answer, &before, Some(&line));
        let unprompted = between().message_request(&answer, &[], None);
        let unnamed = between_with("You").message_request(&answer, &before, Some(&line));

        assert_eq!(
            first,
            TextCompletionRequest {
                instructions: instructions(
                    "Put Sam's message into Kana's language, the one with the language tag \
                     \"ja\".",
                    &[]
                ),
                input: "The message to translate, from Sam:\n\nTea?\nNow?".to_owned(),
                max_output_chars: NonZeroUsize::new(16_384).unwrap(),
            }
        );
        assert_eq!(
            answered.instructions,
            instructions(
                "Put Kana's message into the language Sam writes in, which Sam's newest message \
                 shows.",
                &[]
            )
        );
        assert_eq!(
            answered.input,
            "The conversation so far, for context only:\n\nSam: Tea?\nNow?\nKana: \
             いただきます。\n\nSam's newest message:\n\nTea?\nNow?\n\nThe message to translate, \
             from Kana:\n\nいただきます。"
        );
        assert_eq!(
            unprompted.instructions,
            instructions("Put Kana's message into English.", &[])
        );
        assert_eq!(
            unprompted.input,
            "The message to translate, from Kana:\n\nいただきます。"
        );
        assert_eq!(
            unnamed.instructions,
            instructions(
                "Put Kana's message into the language User writes in, which User's newest \
                 message shows.",
                &[]
            )
            .replace("Sam and Kana", "User and Kana")
        );
        assert_eq!(
            unnamed.input,
            "The conversation so far, for context only:\n\nUser: Tea?\nNow?\nKana: \
             いただきます。\n\nUser's newest message:\n\nTea?\nNow?\n\nThe message to translate, \
             from Kana:\n\nいただきます。"
        );
    }

    /// With a language chosen, her message is put into it by its tag, and
    /// the person's newest message is not read. Her words go into both
    /// requests after what to translate, a line each, and how she sounds
    /// into her message's alone, after her words: each a paragraph, left
    /// out when there is nothing to say.
    #[test]
    fn her_notes_and_a_language_chosen_are_said_word_for_word() {
        let (line, answer) = (text("Tea?"), text("ダーリン、いただきます。"));
        let word = |hers: &str, shown: &str| TranslationWord {
            hers: hers.to_owned(),
            shown: shown.to_owned(),
        };
        let noted = Between {
            theirs: Some(LanguageTag::parse("de").unwrap()),
            words: vec![word("ダーリン", "Darling"), word("叫竜", "Klaxosaur")],
            tone: Some("Playful and teasing, never formal.".to_owned()),
            ..between()
        };
        let sounding = Between {
            tone: Some("Quiet.".to_owned()),
            ..between()
        };
        let message = noted.message_request(&answer, &[theirs(&line)], Some(&line));

        assert_eq!(
            message.instructions,
            "You translate one message in a private conversation between two people, Sam and \
             Kana. They write in different languages, and each reads the other through you. \
             Neither of them sees you.\n\nPut Kana's message into Sam's language, the one with \
             the language tag \"de\".\n\nTranslate all of it and nothing else: add nothing, leave \
             nothing out, explain nothing, and do not answer it. Keep its line breaks, its emoji \
             and its tone.\n\nHow some of her words are to be put. On the left what she writes, \
             on the right how Sam is to read it, or what it means:\n- ダーリン → Darling\n- 叫竜 \
             → Klaxosaur\n\nHow she sounds: Playful and teasing, never formal.\n\nIf the message \
             is already in that language, give it back unchanged. Answer with the translation \
             alone."
        );
        assert_eq!(
            message.input,
            "The conversation so far, for context only:\n\nSam: Tea?\n\nThe message to \
             translate, from Kana:\n\nダーリン、いただきます。"
        );
        assert_eq!(
            noted.line_request(&line, &[]).instructions,
            instructions(
                "Put Sam's message into Kana's language, the one with the language tag \"ja\".",
                &[
                    "Words Kana uses, and how each is put for Sam. Where Sam's message means one \
                   of them, write her word:\n- ダーリン → Darling\n- 叫竜 → Klaxosaur"
                ]
            )
        );
        assert_eq!(
            sounding.message_request(&answer, &[], None).instructions,
            instructions(
                "Put Kana's message into English.",
                &["How she sounds: Quiet."]
            )
        );
    }

    /// A message of the conversation and the person's newest one are read
    /// for context to their first 500 characters, an ellipsis where one
    /// was cut; the message to translate is given whole.
    #[test]
    fn what_is_read_for_context_is_cut_to_500_characters_and_the_message_is_whole() {
        let (fits, long) = (text(&"茶".repeat(500)), text(&"茶".repeat(501)));
        let before = [theirs(&fits), theirs(&long)];
        let request = between().message_request(&long, &before, Some(&long));
        let kept = format!("{}…", "茶".repeat(500));

        assert_eq!(
            request.input,
            format!(
                "The conversation so far, for context only:\n\nSam: {fits}\nSam: {kept}\n\nSam's \
                 newest message:\n\n{kept}\n\nThe message to translate, from Kana:\n\n{long}"
            )
        );
    }

    /// An answer is made into a message's text: the translation, unless it
    /// is what was written, when the message is in that language already;
    /// a blank answer, a failed request and a model with no plain
    /// completion come to nothing, each saying why, and the person is told
    /// of her message in one sentence.
    #[test]
    fn an_answer_is_the_translation_the_message_already_or_why_none_came() {
        let written = text("お茶？");
        let completed = |text: &str| TextCompletion::Completed {
            text: text.to_owned(),
            provider: ProviderName::Nvidia,
            model: None,
        };

        assert_eq!(
            translation(completed(" Tea?\r\n"), &written),
            Translation::Translated(text("Tea?"))
        );
        assert_eq!(
            translation(completed("お茶？\n"), &written),
            Translation::Already
        );
        assert_eq!(
            translation(completed(" \n"), &written),
            Translation::Failed("the AI service answered with nothing.".to_owned())
        );
        assert_eq!(
            translation(
                TextCompletion::Failed {
                    reason: "NVIDIA provider error: No translations today.".to_owned(),
                },
                &written
            ),
            Translation::Failed("NVIDIA provider error: No translations today.".to_owned())
        );
        assert_eq!(
            translation(TextCompletion::Unsupported, &written),
            Translation::Failed("this AI model cannot translate.".to_owned())
        );
        assert_eq!(
            between().untranslated("this AI model cannot translate."),
            "A message of Kana's was not translated: this AI model cannot translate."
        );
        assert_eq!(
            between().untranslated("NVIDIA provider HTTP 502"),
            "A message of Kana's was not translated: NVIDIA provider HTTP 502."
        );
    }

    /// An answer for words of her world is the JSON array of strings it
    /// holds, fenced or not, a translation of each made into a text as a
    /// person sees one; a list of another length, one that holds what is
    /// no text or is blank, an answer that holds none, a blank answer, a
    /// failed request and a model with no plain completion come to nothing,
    /// each saying why.
    #[test]
    fn an_answer_for_words_is_the_list_it_holds_of_a_translation_of_each() {
        let completed = |text: &str| TextCompletion::Completed {
            text: text.to_owned(),
            provider: ProviderName::Nvidia,
            model: None,
        };
        let answered = |text: &str| listed(completed(text), 2);
        let words = |words: [&str; 2]| Ok(words.map(str::to_owned).to_vec());

        assert_eq!(
            answered("[\" Der Hafen \", \"Für\\r\\ndich.\"]"),
            words(["Der Hafen", "Für\ndich."])
        );
        assert_eq!(
            answered("```json\n[\"Der Hafen\", \"Die Wohnung\"]\n```"),
            words(["Der Hafen", "Die Wohnung"])
        );

        for unlisted in [
            "[\"Der Hafen\"]",
            "[\"Der Hafen\", 3]",
            "[\"Der Hafen\", \" \"]",
            "Der Hafen, Die Wohnung",
            "] [",
        ] {
            assert_eq!(
                answered(unlisted),
                Err("the AI service did not answer with a translation for each.".to_owned()),
                "{unlisted}"
            );
        }

        assert_eq!(
            answered(" \n"),
            Err("the AI service answered with nothing.".to_owned())
        );
        assert_eq!(
            listed(
                TextCompletion::Failed {
                    reason: "NVIDIA provider HTTP 502".to_owned(),
                },
                2
            ),
            Err("NVIDIA provider HTTP 502".to_owned())
        );
        assert_eq!(
            listed(TextCompletion::Unsupported, 2),
            Err("this AI model cannot translate.".to_owned())
        );
    }
}
