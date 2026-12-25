//! `lex`: sentences, words and terms, by lists and rules the caller hands in, the hashing trick,
//! the abbreviations a text's own counts give, the likelihood ratio that compares two counts, and
//! what those counts say of each full stop.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - LEX-SPLIT sentences and words by fixed rules over delivered lists: [`Splitter`], [`Pieces`], implemented
//! - LEX-PORTER suffix stripping by rules in Porter's notation: [`SuffixRules`], [`TermMap`], implemented
//! - LEX-HASHING the hashing trick, on FNV-1a: [`hashed_counts`], [`fnv1a64`], [`Vocabulary`], implemented
//! - LEX-TEXTTILING TextTiling's block comparison, gap scores in fixed point: [`block_scores`], implemented
//! - LEX-TEXTTILING-DEPTH TextTiling's depths and boundaries, on any exact gap scores: [`tile`], [`Tiling`], [`Cutoff`], implemented
//! - LEX-PUNKT Punkt's type stage, abbreviation types learnt from a text's counts: [`PunktFold`], [`PunktTypes`], [`PunktType`], [`PunktVerdict`], [`punkt_types`], implemented
//! - LEX-DUNNING Dunning's log-likelihood ratio of two binomials, enclosed: [`log_likelihood`], [`pair_likelihood`], [`LogLikelihood`], implemented
//! - LEX-PUNKT-TOKEN Punkt's token stage, each full stop decided from the token after it: [`PunktContextFold`], [`PunktContext`], [`PunktMark`], [`PunktTag`], [`PunktReason`], [`punkt_marks`], implemented
//! - LEX-FOLD-BYTES the two Punkt folds as ledger fields: [`PunktFold::bytes`], [`PunktFold::read`], [`PunktContextFold::bytes`], [`PunktContextFold::read`], [`PunktFold::digest`], [`PunktContextFold::digest`], [`punkt_fold_bytes`], [`punkt_fold_digest`], [`punkt_fold_read`], [`punkt_context_fold_bytes`], [`punkt_context_fold_digest`], [`punkt_context_fold_read`], implemented
//!
//! **Nothing here knows a language.** The terminators, abbreviations and list markers of a
//! [`Splitter`], the alphabet and suffix rules of [`SuffixRules`], a [`TermMap`] and a
//! [`Vocabulary`] are values the caller hands in, as a network is: each is read from a closed
//! text form, refused whole when one line is wrong (every wrong line is named), and named by the
//! SHA-256 digest of its bytes, so a run that used one can record which. What the crate keeps is
//! the rules that read them, and what a character is: a letter, a digit, an upper-case letter
//! and a space are what the Unicode tables of the Rust that built the crate say they are. A test
//! names the versions the module has been checked under, 17.0.0 and 18.0.0, and fails on any
//! other until it is checked and named.
//! Lower case is taken character by character, so it never depends on a character's neighbours:
//! `Σ` becomes `σ` at the end of a word too, and `ς` stays `ς`.
//! [`PunktFold`] learns a list instead of being handed one, and from counts alone: which types
//! take a full stop, how often, and how long they are. The full stop is the splitter's.
//!
//! A text value's lines are separated by line breaks; a final line break is optional on reading
//! and always written. Items on a line are separated by spaces, and extra spaces are allowed on
//! reading; [`Splitter::bytes`] and the others write the one canonical form, so a value's digest
//! does not depend on how it was spaced.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::ground::num::{
    log2_fixed, next_down, next_up, Interval, Rational, Scalar, LOG2_FRAC_BITS,
};
use crate::ground::seed::fnv1a;
use crate::ground::text::{field, hex, sha256, truth, Fields};
use crate::Error;

const OP_HASH: &str = "the hashing trick";
const OP_PIECES: &str = "pieces";
const OP_VOCABULARY: &str = "a vocabulary";
const OP_TILING: &str = "text tiling";
const OP_SPLITTER: &str = "a splitter's abbreviations";
const OP_PUNKT: &str = "Punkt's type stage";
const OP_DUNNING: &str = "the log-likelihood ratio";
const OP_PUNKT_TOKEN: &str = "Punkt's token stage";
const OP_PUNKT_BYTES: &str = "a Punkt fold read from bytes";
const OP_PUNKT_TOKEN_BYTES: &str = "a Punkt context fold read from bytes";

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// A value's lines after its header, numbered from 1 as the text is: the header is line 1.
fn body<'a>(text: &'a str, header: &str) -> Result<Vec<(usize, &'a str)>, Error> {
    let text = text.strip_suffix('\n').unwrap_or(text);
    let mut lines = text.split('\n');
    let first = lines.next().unwrap_or("");
    if first.contains('\r') {
        return Err(Error::GrammarError {
            errors: vec![(1, "lines end with a line feed alone".into())],
        });
    }
    if first.trim_matches(' ') != header {
        return Err(Error::GrammarError {
            errors: vec![(1, format!("the first line is `{header}`"))],
        });
    }
    let mut out = Vec::new();
    for (i, line) in lines.enumerate() {
        out.push((i + 2, line));
    }
    if let Some((n, _)) = out.iter().find(|(_, l)| l.contains('\r')) {
        return Err(Error::GrammarError {
            errors: vec![(*n, "lines end with a line feed alone".into())],
        });
    }
    Ok(out)
}

fn grammar(mut errors: Vec<(usize, String)>) -> Result<(), Error> {
    if errors.is_empty() {
        Ok(())
    } else {
        errors.sort();
        Err(Error::GrammarError { errors })
    }
}

/// A line `name item item …`: its items, or why not.
fn items<'a>(line: &'a str, name: &str) -> Result<Vec<&'a str>, String> {
    let mut words = line.split(' ').filter(|w| !w.is_empty());
    match words.next() {
        Some(w) if w == name => Ok(words.collect()),
        _ => Err(format!("this line is `{name}` and its items")),
    }
}

/// Items that are one character each, distinct and not spaces. A repeat is found in a set, so
/// reading `k` items takes time in `k log k`, never `k²`.
fn chars(items: &[&str], what: &str) -> Result<Vec<char>, String> {
    let mut out = Vec::with_capacity(items.len());
    let mut seen = BTreeSet::new();
    for item in items {
        let mut cs = item.chars();
        match (cs.next(), cs.next()) {
            (Some(c), None) if !c.is_whitespace() => {
                if !seen.insert(c) {
                    return Err(format!("{what}: `{c}` is listed twice"));
                }
                out.push(c);
            }
            _ => return Err(format!("{what}: `{item}` is not one character")),
        }
    }
    Ok(out)
}

fn distinct<'a>(items: &[&'a str], what: &str) -> Result<Vec<&'a str>, String> {
    let mut seen = BTreeSet::new();
    for item in items {
        if !seen.insert(*item) {
            return Err(format!("{what}: `{item}` is listed twice"));
        }
    }
    Ok(items.to_vec())
}

fn joined(cs: &[char]) -> String {
    cs.iter().map(char::to_string).collect::<Vec<_>>().join(" ")
}

fn line(name: &str, items: &str) -> String {
    if items.is_empty() {
        format!("{name}\n")
    } else {
        format!("{name} {items}\n")
    }
}

/// A text lower-cased character by character, so that a character's lower case never depends on
/// its neighbours: `Σ` becomes `σ` at the end of a word too, and `ς` stays `ς`.
fn lower(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// A term as a value's line holds it: not empty, no tab or line break, and no space at either
/// end.
fn term_ok(term: &str) -> bool {
    sentence_ok(term) && !term.contains('\t')
}

/// A sentence as pieces hold it: not empty, no line break, and no space at either end.
fn sentence_ok(sentence: &str) -> bool {
    !sentence.is_empty() && !sentence.contains(['\n', '\r']) && sentence.trim() == sentence
}

// ---------------------------------------------------------------------------------------------
// LEX-SPLIT
// ---------------------------------------------------------------------------------------------

/// How a text is cut into paragraphs, sentences and words (LEX-SPLIT): the rules are fixed, the
/// lists they use are this value.
///
/// The rules:
/// - **Paragraphs.** A line of spaces alone, or no characters, ends a paragraph.
/// - **List items.** Inside a paragraph, a line that starts with a list marker followed by a
///   space is a run of its own; the other lines are joined, each trimmed, by one space.
/// - **Sentences.** Inside a run, a sentence ends after a run of terminators, then any closers,
///   then at least one space, when the next character is an upper-case letter, a digit or an
///   opener. A single terminator that is the first one listed (the full stop) does not end a
///   sentence when the word before it, with openers taken off both ends and lower-cased, is an
///   abbreviation, or, if initials are on, one letter.
/// - **Words.** A word is a run of letters, with an apostrophe inside it between two letters, or
///   a run of digits with a joiner inside it between two digits. Words are lower-cased, and an
///   apostrophe becomes the first one listed.
///
/// Its text, one line each, in this order:
///
/// ```text
/// splitter
/// terminators . ! ?
/// closers " ' ) ]
/// openers " ' ( [
/// abbreviations dr e.g etc i.e mr mrs
/// initials yes
/// list-markers A) 9. 9) - *
/// apostrophes ' ’
/// joiners . ,
/// ```
///
/// A list marker is a pattern: `A` stands for one letter, `9` for one or more digits, and any
/// other character for itself. Abbreviations are written lower-cased and without their final
/// full stop (the first terminator). Every list but the terminators may be empty; nothing may be
/// listed twice; the terminators, closers, openers, apostrophes and joiners are neither letters
/// nor digits; and no character may be both a terminator and a closer, or both an apostrophe and
/// a joiner.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::Splitter;
///
/// let splitter = Splitter::read(
///     "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations dr\ninitials yes\n\
///      list-markers -\napostrophes '\njoiners . ,",
/// )?;
/// let pieces = splitter.split("Dr. Lee came. It rained! Did it?");
/// assert_eq!(pieces.sentences(), ["Dr. Lee came.", "It rained!", "Did it?"]);
/// assert_eq!(splitter.words("It's 2.5 m."), ["it's", "2.5", "m"]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Splitter {
    terminators: Vec<char>,
    /// The terminators in code-point order, sorted once when read. Every character of a run is
    /// looked for in them by a binary search; a search of the list as written cost each character
    /// the length of the list (0.8.7).
    sorted_terminators: Vec<char>,
    closers: Vec<char>,
    openers: Vec<char>,
    abbreviations: Vec<String>,
    initials: bool,
    list_markers: Vec<String>,
    apostrophes: Vec<char>,
    joiners: Vec<char>,
}

const SPLITTER_LINES: [&str; 8] = [
    "terminators",
    "closers",
    "openers",
    "abbreviations",
    "initials",
    "list-markers",
    "apostrophes",
    "joiners",
];

impl Splitter {
    /// Read a splitter from its text, refusing it whole, with every wrong line named, when one
    /// line is wrong.
    pub fn read(text: &str) -> Result<Self, Error> {
        let lines = body(text, "splitter")?;
        let mut errors = Vec::new();
        if lines.len() != SPLITTER_LINES.len() {
            return Err(Error::GrammarError {
                errors: vec![(
                    lines.last().map_or(1, |(n, _)| *n),
                    format!(
                        "a splitter has {} lines after its first: {}",
                        SPLITTER_LINES.len(),
                        SPLITTER_LINES.join(", ")
                    ),
                )],
            });
        }
        let mut s = Self {
            terminators: Vec::new(),
            sorted_terminators: Vec::new(),
            closers: Vec::new(),
            openers: Vec::new(),
            abbreviations: Vec::new(),
            initials: false,
            list_markers: Vec::new(),
            apostrophes: Vec::new(),
            joiners: Vec::new(),
        };
        for ((n, text), name) in lines.iter().zip(SPLITTER_LINES) {
            let read = items(text, name).and_then(|it| match name {
                "terminators" => chars(&it, name).and_then(|cs| {
                    if cs.is_empty() {
                        Err("at least one terminator is listed".into())
                    } else {
                        s.sorted_terminators = cs.clone();
                        s.sorted_terminators.sort_unstable();
                        s.terminators = cs;
                        Ok(())
                    }
                }),
                "closers" => chars(&it, name).map(|cs| s.closers = cs),
                "openers" => chars(&it, name).map(|cs| s.openers = cs),
                "abbreviations" => distinct(&it, name).and_then(|ws| {
                    if let Some(w) = ws.iter().find(|w| lower(w) != **w) {
                        return Err(format!("abbreviations are lower-cased: `{w}`"));
                    }
                    s.abbreviations = ws.iter().map(|w| (*w).to_string()).collect();
                    Ok(())
                }),
                "initials" => match it.as_slice() {
                    ["yes"] => {
                        s.initials = true;
                        Ok(())
                    }
                    ["no"] => Ok(()),
                    _ => Err("initials is `yes` or `no`".into()),
                },
                "list-markers" => distinct(&it, name).map(|ws| {
                    s.list_markers = ws.iter().map(|w| (*w).to_string()).collect();
                }),
                "apostrophes" => chars(&it, name).map(|cs| s.apostrophes = cs),
                _ => chars(&it, name).map(|cs| s.joiners = cs),
            });
            if let Err(reason) = read {
                errors.push((*n, reason));
            }
        }
        if errors.is_empty() {
            let marks = [
                (1, "terminators", &s.terminators),
                (2, "closers", &s.closers),
                (3, "openers", &s.openers),
                (7, "apostrophes", &s.apostrophes),
                (8, "joiners", &s.joiners),
            ];
            for (at, name, cs) in marks {
                if let Some(c) = cs.iter().find(|c| c.is_alphanumeric()) {
                    errors.push((
                        lines[at - 1].0,
                        format!("{name}: `{c}` is a letter or a digit"),
                    ));
                }
            }
            if let Some(c) = s.terminators.iter().find(|c| s.closers.contains(c)) {
                errors.push((
                    lines[1].0,
                    format!("`{c}` is both a terminator and a closer"),
                ));
            }
            if let Some(c) = s.apostrophes.iter().find(|c| s.joiners.contains(c)) {
                errors.push((
                    lines[7].0,
                    format!("`{c}` is both an apostrophe and a joiner"),
                ));
            }
            let stop = s.terminators[0];
            if let Some(w) = s.abbreviations.iter().find(|w| w.ends_with(stop)) {
                errors.push((
                    lines[3].0,
                    format!("an abbreviation is written without its final `{stop}`: `{w}`"),
                ));
            }
        }
        grammar(errors)?;
        Ok(s)
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        let mut out = String::from("splitter\n");
        out += &line("terminators", &joined(&self.terminators));
        out += &line("closers", &joined(&self.closers));
        out += &line("openers", &joined(&self.openers));
        out += &line("abbreviations", &self.abbreviations.join(" "));
        out += &line("initials", if self.initials { "yes" } else { "no" });
        out += &line("list-markers", &self.list_markers.join(" "));
        out += &line("apostrophes", &joined(&self.apostrophes));
        out += &line("joiners", &joined(&self.joiners));
        out
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// This splitter with more abbreviations: its own list, then each of `more` it does not hold
    /// yet, in the order given. That is the union the paper of [`PunktFold`] makes of a delivered
    /// list and a learnt one (Kiss & Strunk 2006, §6.4.4). Each is checked as
    /// [`read`](Self::read) checks it, lower-cased and without its final full stop, and refused
    /// with [`Error::GrammarError`] where it is not; one that is empty or holds a space is
    /// refused with [`Error::OutsideDomain`]. The new splitter's text and digest hold the list it
    /// uses.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::lex::Splitter;
    ///
    /// let splitter = Splitter::read(
    ///     "splitter\nterminators . ! ?\nclosers\nopeners\nabbreviations dr\ninitials no\n\
    ///      list-markers\napostrophes\njoiners",
    /// )?;
    /// let more = splitter.with_abbreviations(&["prof", "dr"])?;
    /// assert!(more.text().contains("abbreviations dr prof\n"));
    /// assert_eq!(more.split("Prof. Lee came. It rained.").sentences().len(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn with_abbreviations<S: AsRef<str>>(&self, more: &[S]) -> Result<Self, Error> {
        let mut out = self.clone();
        let mut held: BTreeSet<&str> = self.abbreviations.iter().map(String::as_str).collect();
        for word in more {
            let word = word.as_ref();
            if word.is_empty() || word.chars().any(char::is_whitespace) {
                return Err(refuse(
                    OP_SPLITTER,
                    format!("`{word}` is empty or holds a space"),
                ));
            }
            if held.insert(word) {
                out.abbreviations.push(word.to_string());
            }
        }
        Self::read(&out.text())
    }

    /// A text cut into paragraphs of sentences. A text with nothing but spaces gives no
    /// paragraph.
    pub fn split(&self, text: &str) -> Pieces {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut paragraphs = Vec::new();
        let mut lines: Vec<&str> = Vec::new();
        for l in text.split('\n') {
            let l = l.trim();
            if l.is_empty() {
                if !lines.is_empty() {
                    paragraphs.push(self.paragraph(&lines));
                    lines.clear();
                }
            } else {
                lines.push(l);
            }
        }
        if !lines.is_empty() {
            paragraphs.push(self.paragraph(&lines));
        }
        Pieces { paragraphs }
    }

    fn paragraph(&self, lines: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        let mut joined: Vec<&str> = Vec::new();
        for l in lines {
            match self.list_marker(l) {
                Some(k) => {
                    if !joined.is_empty() {
                        out.extend(self.sentences(&joined.join(" ")));
                        joined.clear();
                    }
                    // The marker and the spaces after it open the item's first sentence, and
                    // never end one.
                    let at = l.char_indices().nth(k).map_or(l.len(), |(b, _)| b);
                    let mut item = self.sentences(&l[at..]);
                    if let Some(first) = item.first_mut() {
                        first.insert_str(0, &l[..at]);
                    }
                    out.extend(item);
                }
                None => joined.push(l),
            }
        }
        if !joined.is_empty() {
            out.extend(self.sentences(&joined.join(" ")));
        }
        out
    }

    /// The characters a line's list marker and the spaces after it take, if it starts with one.
    fn list_marker(&self, line: &str) -> Option<usize> {
        let cs: Vec<char> = line.chars().collect();
        self.list_markers.iter().find_map(|pattern| {
            let mut i = 0;
            for p in pattern.chars() {
                match p {
                    'A' if i < cs.len() && cs[i].is_alphabetic() => i += 1,
                    '9' if i < cs.len() && cs[i].is_numeric() => {
                        while i < cs.len() && cs[i].is_numeric() {
                            i += 1;
                        }
                    }
                    'A' | '9' => return None,
                    c if i < cs.len() && cs[i] == c => i += 1,
                    _ => return None,
                }
            }
            if i >= cs.len() || !cs[i].is_whitespace() {
                return None;
            }
            while i < cs.len() && cs[i].is_whitespace() {
                i += 1;
            }
            Some(i)
        })
    }

    fn sentences(&self, run: &str) -> Vec<String> {
        let cs: Vec<char> = run.chars().collect();
        let piece = |a: usize, b: usize| cs[a..b].iter().collect::<String>().trim().to_string();
        let mut out = Vec::new();
        let (mut start, mut i) = (0, 0);
        while i < cs.len() {
            if self.sorted_terminators.binary_search(&cs[i]).is_err() {
                i += 1;
                continue;
            }
            let t = i;
            while i < cs.len() && self.sorted_terminators.binary_search(&cs[i]).is_ok() {
                i += 1;
            }
            let single = i - t == 1 && cs[t] == self.terminators[0];
            while i < cs.len() && self.closers.contains(&cs[i]) {
                i += 1;
            }
            let end = i;
            while i < cs.len() && cs[i].is_whitespace() {
                i += 1;
            }
            if i == end || i == cs.len() {
                continue;
            }
            let next = cs[i];
            if !(next.is_uppercase() || next.is_numeric() || self.openers.contains(&next)) {
                continue;
            }
            let mut w = t;
            while w > start && !cs[w - 1].is_whitespace() {
                w -= 1;
            }
            if single && self.holds_back(&cs[w..t]) {
                continue;
            }
            out.push(piece(start, end));
            start = i;
        }
        let tail = piece(start, cs.len());
        if !tail.is_empty() {
            out.push(tail);
        }
        out
    }

    /// Whether the word before a full stop keeps the sentence going: an abbreviation, or an
    /// initial. Only that word is read, so a run of them is still one pass.
    fn holds_back(&self, word: &[char]) -> bool {
        let text: String = word.iter().collect();
        let word = lower(text.trim_matches(|c| self.openers.contains(&c)));
        let mut cs = word.chars();
        let initial = matches!((cs.next(), cs.next()), (Some(c), None) if c.is_alphabetic());
        self.abbreviations.contains(&word) || (self.initials && initial)
    }

    /// The words of a text, in order, lower-cased.
    pub fn words(&self, text: &str) -> Vec<String> {
        let cs: Vec<char> = text.chars().collect();
        let letter = |c: char| c.is_alphabetic() && !c.is_numeric();
        let digit = |c: char| c.is_numeric();
        let mut out = Vec::new();
        let mut i = 0;
        while i < cs.len() {
            let start = i;
            let (inside, joins): (&dyn Fn(char) -> bool, &[char]) = if cs[i].is_numeric() {
                (&digit, &self.joiners)
            } else if letter(cs[i]) {
                (&letter, &self.apostrophes)
            } else {
                i += 1;
                continue;
            };
            loop {
                while i < cs.len() && inside(cs[i]) {
                    i += 1;
                }
                if i + 1 < cs.len() && joins.contains(&cs[i]) && inside(cs[i + 1]) {
                    i += 1;
                    continue;
                }
                break;
            }
            let word: String = cs[start..i]
                .iter()
                .map(|c| {
                    if self.apostrophes.contains(c) {
                        self.apostrophes[0]
                    } else {
                        *c
                    }
                })
                .collect();
            out.push(lower(&word));
        }
        out
    }
}

/// A text already cut into paragraphs of sentences (LEX-SPLIT): what [`Splitter::split`] gives,
/// or what a splitter outside fastwsp gave, handed in.
///
/// Every paragraph has at least one sentence; a sentence is not empty, has no line break and no
/// space at either end. Its text is the line `pieces`, then each sentence on a line, with an
/// empty line between paragraphs.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pieces {
    paragraphs: Vec<Vec<String>>,
}

impl Pieces {
    /// Pieces from paragraphs of sentences, refused when one is not as the type says.
    pub fn new(paragraphs: Vec<Vec<String>>) -> Result<Self, Error> {
        for (p, sentences) in paragraphs.iter().enumerate() {
            if sentences.is_empty() {
                return Err(refuse(OP_PIECES, format!("paragraph {p} has no sentence")));
            }
            if let Some(s) = sentences.iter().position(|s| !sentence_ok(s)) {
                return Err(refuse(
                    OP_PIECES,
                    format!(
                        "sentence {s} of paragraph {p} is empty, has a line break, or starts or \
                         ends with a space"
                    ),
                ));
            }
        }
        Ok(Self { paragraphs })
    }

    /// The paragraphs, each its sentences.
    pub fn paragraphs(&self) -> &[Vec<String>] {
        &self.paragraphs
    }

    /// Every sentence, in order.
    pub fn sentences(&self) -> Vec<&str> {
        self.paragraphs
            .iter()
            .flatten()
            .map(String::as_str)
            .collect()
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        let mut out = String::from("pieces\n");
        for (i, p) in self.paragraphs.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            for s in p {
                out += s;
                out.push('\n');
            }
        }
        out
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// Read pieces from their text, refusing them whole, with every wrong line named, when one
    /// line is wrong.
    pub fn read(text: &str) -> Result<Self, Error> {
        let lines = body(text, "pieces")?;
        let mut errors = Vec::new();
        let mut paragraphs: Vec<Vec<String>> = Vec::new();
        let mut current: Vec<String> = Vec::new();
        for (i, (n, l)) in lines.iter().enumerate() {
            if l.is_empty() {
                if current.is_empty() {
                    errors.push((*n, "an empty line comes only between two paragraphs".into()));
                } else {
                    paragraphs.push(std::mem::take(&mut current));
                }
                if i + 1 == lines.len() {
                    errors.push((*n, "the text ends with a sentence".into()));
                }
            } else if !sentence_ok(l) {
                errors.push((*n, "a sentence has no space at either end".into()));
            } else {
                current.push((*l).to_string());
            }
        }
        if !current.is_empty() {
            paragraphs.push(current);
        }
        grammar(errors)?;
        Ok(Self { paragraphs })
    }
}

// ---------------------------------------------------------------------------------------------
// LEX-PORTER
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Cond {
    Measure(std::cmp::Ordering, usize),
    Vowel,
    Double,
    Cvc,
    Ends(char, char),
    Not(Box<Cond>),
    And(Vec<Cond>),
    Or(Vec<Cond>),
}

impl Cond {
    fn compound(&self) -> bool {
        matches!(self, Self::And(_) | Self::Or(_))
    }

    fn write(&self) -> String {
        let part = |c: &Self| {
            if c.compound() {
                format!("({})", c.write())
            } else {
                c.write()
            }
        };
        match self {
            Self::Measure(o, n) => {
                let op = match o {
                    std::cmp::Ordering::Less => '<',
                    std::cmp::Ordering::Equal => '=',
                    std::cmp::Ordering::Greater => '>',
                };
                format!("m{op}{n}")
            }
            Self::Vowel => "*v*".into(),
            Self::Double => "*d".into(),
            Self::Cvc => "*o".into(),
            Self::Ends(written, _) => format!("*{written}"),
            Self::Not(c) => format!("not {}", part(c)),
            Self::And(cs) => cs.iter().map(part).collect::<Vec<_>>().join(" and "),
            Self::Or(cs) => cs.iter().map(part).collect::<Vec<_>>().join(" or "),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Action {
    Replace(String, Vec<char>),
    SingleLetter,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Rule {
    cond: Option<Cond>,
    suffix: String,
    matched: Vec<char>,
    action: Action,
    then: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Step {
    name: String,
    follow_up: bool,
    rules: Vec<Rule>,
}

/// Suffix rules in Porter's notation, and the alphabet they read (LEX-PORTER).
///
/// The crate interprets the rules; the rules are this value. A word is seen as consonants and
/// vowels: a vowel is a letter listed as one, a semivowel is a vowel after a consonant and a
/// consonant elsewhere, and every other letter is a consonant. Its **measure** m counts the
/// changes from a vowel to a consonant, as in Porter's `[C](VC)^m[V]`. The steps run in order.
/// In a step, the rules whose suffix is the longest one the word ends with are tried in order,
/// and the first whose condition holds on the stem (the word without that suffix) replaces the
/// suffix; if none holds, the step does nothing. A rule may then run a follow-up step, which
/// runs only so.
///
/// A word is lower-cased first. A word shorter than `shortest`, or with a character that is not
/// one of the letters, comes back lower-cased and otherwise unchanged.
///
/// Its text, with Porter's English rules as the example (the tests carry his table of 1980):
///
/// ```text
/// suffix-rules
/// letters a b c d e f g h i j k l m n o p q r s t u v w x y z
/// vowels a e i o u
/// semivowels y
/// cvc-not w x y
/// shortest 3
/// step 1a
/// SSES -> SS
/// S ->
/// step 1b
/// (m>0) EED -> EE
/// (*v*) ED -> then 1b+
/// step 1b+ follow-up
/// AT -> ATE
/// (*d and not (*L or *S or *Z)) -> single letter
/// (m=1 and *o) -> E
/// ```
///
/// A rule is `(condition) S1 -> S2`, the condition optional, S1 or S2 possibly empty, `single
/// letter` in place of S2 to drop the last letter of the stem, and `then <step>` after it to run
/// a follow-up step. Conditions are Porter's: `m>n`, `m=n` and `m<n`; `*v*` (the stem has a
/// vowel); `*d` (it ends with a double consonant); `*o` (it ends consonant, vowel, consonant,
/// the last not one of `cvc-not`); `*X` (it ends with the letter X, written in upper case);
/// joined by `and`, `or`, `not` and parentheses. Suffixes are written in upper case, as Porter
/// writes them, and match the lower-cased word.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::SuffixRules;
///
/// let rules = SuffixRules::read(
///     "suffix-rules\nletters a b c d e f g h i j k l m n o p q r s t u v w x y z\nvowels a e i o u\n\
///      semivowels y\ncvc-not w x y\nshortest 3\nstep 1a\nSSES -> SS\nIES -> I\nSS -> SS\nS ->",
/// )?;
/// assert_eq!(rules.stem("caresses"), "caress");
/// assert_eq!(rules.stem("ponies"), "poni");
/// assert_eq!(rules.stem("cats"), "cat");
/// assert_eq!(rules.measure("trouble"), 1);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SuffixRules {
    letters: Vec<char>,
    vowels: Vec<char>,
    semivowels: Vec<char>,
    cvc_not: Vec<char>,
    shortest: usize,
    steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Token {
    Open,
    Close,
    Arrow,
    Cmp(std::cmp::Ordering),
    Word(String),
}

fn tokens(line: &str) -> Vec<Token> {
    let cs: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        let tok = match c {
            ' ' => None,
            '(' => Some(Token::Open),
            ')' => Some(Token::Close),
            '-' if cs.get(i + 1) == Some(&'>') => {
                i += 1;
                Some(Token::Arrow)
            }
            '>' => Some(Token::Cmp(std::cmp::Ordering::Greater)),
            '=' => Some(Token::Cmp(std::cmp::Ordering::Equal)),
            '<' => Some(Token::Cmp(std::cmp::Ordering::Less)),
            _ => {
                let start = i;
                while i < cs.len() && !matches!(cs[i], ' ' | '(' | ')' | '>' | '=' | '<') {
                    if cs[i] == '-' && cs.get(i + 1) == Some(&'>') {
                        break;
                    }
                    i += 1;
                }
                out.push(Token::Word(cs[start..i].iter().collect()));
                continue;
            }
        };
        if let Some(t) = tok {
            out.push(t);
        }
        i += 1;
    }
    out
}

/// How deep a condition may nest, by `not` and parentheses: deep enough for any rule, and shallow
/// enough that reading, writing and testing one never runs out of stack.
const NESTING: usize = 32;

struct CondReader<'a> {
    toks: &'a [Token],
    at: usize,
    depth: usize,
    lower: &'a dyn Fn(&str) -> Result<Vec<char>, String>,
}

impl CondReader<'_> {
    fn word(&self, w: &str) -> bool {
        matches!(self.toks.get(self.at), Some(Token::Word(x)) if x == w)
    }

    fn or(&mut self) -> Result<Cond, String> {
        let mut parts = vec![self.and()?];
        while self.word("or") {
            self.at += 1;
            parts.push(self.and()?);
        }
        Ok(if parts.len() == 1 {
            parts.remove(0)
        } else {
            Cond::Or(parts)
        })
    }

    fn and(&mut self) -> Result<Cond, String> {
        let mut parts = vec![self.unary()?];
        while self.word("and") {
            self.at += 1;
            parts.push(self.unary()?);
        }
        Ok(if parts.len() == 1 {
            parts.remove(0)
        } else {
            Cond::And(parts)
        })
    }

    fn unary(&mut self) -> Result<Cond, String> {
        if self.depth == NESTING {
            return Err(format!(
                "a condition nests at most {NESTING} deep, by not and parentheses"
            ));
        }
        self.depth += 1;
        let c = self.term();
        self.depth -= 1;
        c
    }

    fn term(&mut self) -> Result<Cond, String> {
        if self.word("not") {
            self.at += 1;
            return Ok(Cond::Not(Box::new(self.unary()?)));
        }
        let tok = self.toks.get(self.at).cloned();
        self.at += 1;
        match tok {
            Some(Token::Open) => {
                let c = self.or()?;
                if self.toks.get(self.at) != Some(&Token::Close) {
                    return Err("a parenthesis is not closed".into());
                }
                self.at += 1;
                Ok(c)
            }
            Some(Token::Word(w)) if w == "m" => {
                let (Some(Token::Cmp(o)), Some(Token::Word(n))) =
                    (self.toks.get(self.at), self.toks.get(self.at + 1))
                else {
                    return Err("a measure is written m>n, m=n or m<n".into());
                };
                let n: usize = n
                    .parse()
                    .map_err(|_| format!("`{n}` is not a whole number"))?;
                self.at += 2;
                Ok(Cond::Measure(*o, n))
            }
            Some(Token::Word(w)) if w == "*v*" => Ok(Cond::Vowel),
            Some(Token::Word(w)) if w == "*d" => Ok(Cond::Double),
            Some(Token::Word(w)) if w == "*o" => Ok(Cond::Cvc),
            Some(Token::Word(w)) if w.starts_with('*') && w.chars().count() == 2 => {
                let written = w.chars().nth(1).unwrap_or(' ');
                let lower = (self.lower)(&written.to_string())?;
                let first = lower.first().copied().ok_or("*X names one letter")?;
                Ok(Cond::Ends(written, first))
            }
            _ => Err(
                "a condition is m>n, m=n, m<n, *v*, *d, *o or *X, with and, or, not and \
                      parentheses"
                    .into(),
            ),
        }
    }
}

impl SuffixRules {
    /// Read suffix rules from their text, refusing them whole, with every wrong line named, when
    /// one line is wrong. The rules are read over the alphabet, so the five lines before the
    /// first step are read first: when one of them is wrong, those are the lines named.
    pub fn read(text: &str) -> Result<Self, Error> {
        let lines = body(text, "suffix-rules")?;
        let mut errors: Vec<(usize, String)> = Vec::new();
        let names = ["letters", "vowels", "semivowels", "cvc-not", "shortest"];
        if lines.len() < names.len() + 2 {
            return Err(Error::GrammarError {
                errors: vec![(
                    lines.last().map_or(1, |(n, _)| *n),
                    "suffix rules have the lines letters, vowels, semivowels, cvc-not and \
                     shortest, then at least one step with a rule"
                        .into(),
                )],
            });
        }
        let mut sets: Vec<Vec<char>> = Vec::new();
        let mut shortest = 0;
        for ((n, text), name) in lines.iter().zip(names) {
            let read = items(text, name).and_then(|it| {
                if name == "shortest" {
                    match it.as_slice() {
                        [k] => k
                            .parse::<usize>()
                            .map(|k| shortest = k)
                            .map_err(|_| format!("`{k}` is not a whole number")),
                        _ => Err("shortest is one whole number".into()),
                    }
                } else {
                    chars(&it, name).map(|cs| sets.push(cs))
                }
            });
            if let Err(reason) = read {
                errors.push((*n, reason));
            }
        }
        grammar(errors)?;
        let mut errors: Vec<(usize, String)> = Vec::new();
        let (letters, vowels, semivowels, cvc_not) = (
            sets[0].clone(),
            sets[1].clone(),
            sets[2].clone(),
            sets[3].clone(),
        );
        let lower_letter = |c: char| -> Option<char> {
            let mut l = c.to_lowercase();
            match (l.next(), l.next()) {
                (Some(x), None) if letters.contains(&x) => Some(x),
                _ => None,
            }
        };
        let check = |set: &[char], name: &str, n: usize, errors: &mut Vec<(usize, String)>| {
            if let Some(c) = set.iter().find(|c| !letters.contains(c)) {
                errors.push((n, format!("{name}: `{c}` is not one of the letters")));
            }
        };
        if letters.is_empty() {
            errors.push((lines[0].0, "at least one letter is listed".into()));
        }
        if vowels.is_empty() {
            errors.push((lines[1].0, "at least one vowel is listed".into()));
        }
        check(&vowels, "vowels", lines[1].0, &mut errors);
        check(&semivowels, "semivowels", lines[2].0, &mut errors);
        check(&cvc_not, "cvc-not", lines[3].0, &mut errors);
        if let Some(c) = semivowels.iter().find(|c| vowels.contains(c)) {
            errors.push((lines[2].0, format!("`{c}` is both a vowel and a semivowel")));
        }
        grammar(errors)?;

        let lower = |w: &str| -> Result<Vec<char>, String> {
            w.chars()
                .map(|c| lower_letter(c).ok_or_else(|| format!("`{c}` is not one of the letters")))
                .collect()
        };
        // First the steps' names, so that a rule may name a follow-up step written after it.
        let mut steps: Vec<Step> = Vec::new();
        let mut step_lines: Vec<usize> = Vec::new();
        let mut step_of_line: Vec<Option<usize>> = Vec::new();
        let mut errors: Vec<(usize, String)> = Vec::new();
        for (n, l) in &lines[names.len()..] {
            let ws: Vec<&str> = l.split(' ').filter(|w| !w.is_empty()).collect();
            if ws.first() == Some(&"step") {
                match ws.as_slice() {
                    [_, name] | [_, name, "follow-up"] => {
                        if steps.iter().any(|s| s.name == *name) {
                            errors.push((*n, format!("step `{name}` is written twice")));
                        }
                        steps.push(Step {
                            name: (*name).to_string(),
                            follow_up: ws.len() == 3,
                            rules: Vec::new(),
                        });
                        step_lines.push(*n);
                    }
                    _ => errors.push((
                        *n,
                        "a step line is `step <name>`, or with `follow-up`".into(),
                    )),
                }
            }
            step_of_line.push(steps.len().checked_sub(1));
        }
        for ((n, l), step) in lines[names.len()..].iter().zip(&step_of_line) {
            let ws: Vec<&str> = l.split(' ').filter(|w| !w.is_empty()).collect();
            if ws.first() == Some(&"step") {
                continue;
            }
            let Some(step) = *step else {
                errors.push((*n, "a rule comes after a step line".into()));
                continue;
            };
            match Self::rule(l, &lower, &steps) {
                Ok(rule) => {
                    if steps[step].follow_up && rule.then.is_some() {
                        errors.push((*n, "a follow-up step's rules run no further step".into()));
                    } else if steps[step].rules.contains(&rule) {
                        errors.push((*n, "the same rule is written twice in this step".into()));
                    } else {
                        steps[step].rules.push(rule);
                    }
                }
                Err(reason) => errors.push((*n, reason)),
            }
        }
        let written: BTreeSet<usize> = step_of_line
            .iter()
            .zip(&lines[names.len()..])
            .filter(|(_, (_, l))| l.split(' ').find(|w| !w.is_empty()) != Some("step"))
            .filter_map(|(s, _)| *s)
            .collect();
        for i in (0..steps.len()).filter(|i| !written.contains(i)) {
            errors.push((
                step_lines[i],
                format!("step `{}` has no rule", steps[i].name),
            ));
        }
        if !steps.iter().any(|s| !s.follow_up) {
            errors.push((
                lines.last().map_or(1, |(n, _)| *n),
                "at least one step is not a follow-up".into(),
            ));
        }
        grammar(errors)?;
        Ok(Self {
            letters,
            vowels,
            semivowels,
            cvc_not,
            shortest,
            steps,
        })
    }

    fn rule(
        line: &str,
        lower: &dyn Fn(&str) -> Result<Vec<char>, String>,
        steps: &[Step],
    ) -> Result<Rule, String> {
        let toks = tokens(line);
        let mut at = 0;
        let mut cond = None;
        if toks.first() == Some(&Token::Open) {
            let mut r = CondReader {
                toks: &toks,
                at: 1,
                depth: 0,
                lower,
            };
            let c = r.or()?;
            if toks.get(r.at) != Some(&Token::Close) {
                return Err("a condition is closed by its parenthesis before the suffix".into());
            }
            cond = Some(c);
            at = r.at + 1;
        }
        let mut suffix = String::new();
        if let Some(Token::Word(w)) = toks.get(at) {
            suffix = w.clone();
            at += 1;
        }
        if toks.get(at) != Some(&Token::Arrow) {
            return Err("a rule is `(condition) S1 -> S2`".into());
        }
        at += 1;
        let rest: Vec<&str> = toks[at..]
            .iter()
            .map(|t| match t {
                Token::Word(w) => Ok(w.as_str()),
                _ => Err(()),
            })
            .collect::<Result<_, _>>()
            .map_err(|()| "after `->` come S2, `single letter` and `then <step>`".to_string())?;
        let (action, then) = match rest.as_slice() {
            [] => (Action::Replace(String::new(), Vec::new()), None),
            ["single", "letter"] => (Action::SingleLetter, None),
            ["single", "letter", "then", s] => (Action::SingleLetter, Some(*s)),
            ["then", s] => (Action::Replace(String::new(), Vec::new()), Some(*s)),
            [r] => (Action::Replace((*r).to_string(), lower(r)?), None),
            [r, "then", s] => (Action::Replace((*r).to_string(), lower(r)?), Some(*s)),
            _ => return Err("after `->` come S2, `single letter` and `then <step>`".into()),
        };
        let then = match then {
            None => None,
            Some(name) => match steps.iter().position(|s| s.name == name) {
                Some(i) if steps[i].follow_up => Some(i),
                Some(_) => return Err(format!("step `{name}` is not a follow-up")),
                None => return Err(format!("there is no step `{name}`")),
            },
        };
        Ok(Rule {
            cond,
            matched: lower(&suffix)?,
            suffix,
            action,
            then,
        })
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        let mut out = String::from("suffix-rules\n");
        out += &line("letters", &joined(&self.letters));
        out += &line("vowels", &joined(&self.vowels));
        out += &line("semivowels", &joined(&self.semivowels));
        out += &line("cvc-not", &joined(&self.cvc_not));
        out += &line("shortest", &self.shortest.to_string());
        for step in &self.steps {
            out += &format!(
                "step {}{}\n",
                step.name,
                if step.follow_up { " follow-up" } else { "" }
            );
            for r in &step.rules {
                let mut l = String::new();
                if let Some(c) = &r.cond {
                    l += &format!("({}) ", c.write());
                }
                if !r.suffix.is_empty() {
                    l += &r.suffix;
                    l.push(' ');
                }
                l += "->";
                match &r.action {
                    Action::Replace(s, _) if s.is_empty() => {}
                    Action::Replace(s, _) => l += &format!(" {s}"),
                    Action::SingleLetter => l += " single letter",
                }
                if let Some(t) = r.then {
                    l += &format!(" then {}", self.steps[t].name);
                }
                out += &l;
                out.push('\n');
            }
        }
        out
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// Whether each letter of a word is a consonant, read from the left: a semivowel is a
    /// consonant first or after a vowel.
    fn consonants(&self, w: &[char]) -> Vec<bool> {
        let mut out: Vec<bool> = Vec::with_capacity(w.len());
        for (i, c) in w.iter().enumerate() {
            let k = if self.vowels.contains(c) {
                false
            } else if self.semivowels.contains(c) {
                i == 0 || !out[i - 1]
            } else {
                true
            };
            out.push(k);
        }
        out
    }

    fn measure_of(&self, w: &[char]) -> usize {
        let k = self.consonants(w);
        k.windows(2).filter(|p| !p[0] && p[1]).count()
    }

    /// The measure m of a word, lower-cased: the number of changes from a vowel to a consonant.
    pub fn measure(&self, word: &str) -> usize {
        let w: Vec<char> = lower(word).chars().collect();
        self.measure_of(&w)
    }

    fn holds(&self, c: &Cond, stem: &[char]) -> bool {
        match c {
            Cond::Measure(o, n) => self.measure_of(stem).cmp(n) == *o,
            Cond::Vowel => self.consonants(stem).iter().any(|k| !k),
            Cond::Double => {
                let k = self.consonants(stem);
                let n = stem.len();
                n >= 2 && stem[n - 1] == stem[n - 2] && k[n - 1]
            }
            Cond::Cvc => {
                let k = self.consonants(stem);
                let n = stem.len();
                n >= 3 && k[n - 3] && !k[n - 2] && k[n - 1] && !self.cvc_not.contains(&stem[n - 1])
            }
            Cond::Ends(_, x) => stem.last() == Some(x),
            Cond::Not(c) => !self.holds(c, stem),
            Cond::And(cs) => cs.iter().all(|c| self.holds(c, stem)),
            Cond::Or(cs) => cs.iter().any(|c| self.holds(c, stem)),
        }
    }

    fn run(&self, step: &Step, w: Vec<char>) -> Vec<char> {
        let Some(n) = step
            .rules
            .iter()
            .filter(|r| w.ends_with(&r.matched))
            .map(|r| r.matched.len())
            .max()
        else {
            return w;
        };
        let stem = &w[..w.len() - n];
        for r in step
            .rules
            .iter()
            .filter(|r| r.matched.len() == n && w.ends_with(&r.matched))
        {
            if r.cond.as_ref().is_none_or(|c| self.holds(c, stem)) {
                let mut out = stem.to_vec();
                match &r.action {
                    Action::Replace(_, s) => out.extend(s),
                    Action::SingleLetter => {
                        out.pop();
                    }
                }
                return match r.then {
                    Some(t) => self.run(&self.steps[t], out),
                    None => out,
                };
            }
        }
        w
    }

    /// The stem of a word: lower-cased, then every step that is not a follow-up, in order.
    pub fn stem(&self, word: &str) -> String {
        let w: Vec<char> = lower(word).chars().collect();
        if w.len() < self.shortest || w.iter().any(|c| !self.letters.contains(c)) {
            return w.into_iter().collect();
        }
        self.steps
            .iter()
            .filter(|s| !s.follow_up)
            .fold(w, |w, s| self.run(s, w))
            .into_iter()
            .collect()
    }
}

/// A finite map from term to term (LEX-PORTER): a stemmer's, a lemmatiser's or any normaliser's
/// output over a vocabulary, run once outside fastwsp and handed in.
///
/// Its text is the line `term-map`, then one line a term: the term, a tab, what it maps to. A
/// term is listed once; neither side is empty, has a tab, or a space at either end.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TermMap {
    pairs: Vec<(String, String)>,
    index: BTreeMap<String, usize>,
}

impl TermMap {
    /// Read a term map from its text, refusing it whole, with every wrong line named, when one
    /// line is wrong.
    pub fn read(text: &str) -> Result<Self, Error> {
        let lines = body(text, "term-map")?;
        let mut errors = Vec::new();
        let mut pairs = Vec::new();
        let mut index = BTreeMap::new();
        for (n, l) in lines {
            match l.split_once('\t') {
                Some((from, to)) if term_ok(from) && term_ok(to) => {
                    if index.insert(from.to_string(), pairs.len()).is_some() {
                        errors.push((n, format!("`{from}` is mapped twice")));
                    }
                    pairs.push((from.to_string(), to.to_string()));
                }
                _ => errors.push((
                    n,
                    "a line is a term, a tab and what it maps to, neither empty".into(),
                )),
            }
        }
        if pairs.is_empty() && errors.is_empty() {
            errors.push((1, "a term map maps at least one term".into()));
        }
        grammar(errors)?;
        Ok(Self { pairs, index })
    }

    /// The pairs, in the order the text lists them.
    pub fn pairs(&self) -> &[(String, String)] {
        &self.pairs
    }

    /// What a term maps to, if the map has it.
    pub fn get(&self, term: &str) -> Option<&str> {
        self.index.get(term).map(|&i| self.pairs[i].1.as_str())
    }

    /// Terms mapped, in order, and how many were not in the map: those pass unchanged and are
    /// counted, never dropped.
    pub fn map<S: AsRef<str>>(&self, terms: &[S]) -> (Vec<String>, usize) {
        let mut outside = 0;
        let out = terms
            .iter()
            .map(|t| {
                let t = t.as_ref();
                self.get(t).map_or_else(
                    || {
                        outside += 1;
                        t.to_string()
                    },
                    str::to_string,
                )
            })
            .collect();
        (out, outside)
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        let mut out = String::from("term-map\n");
        for (a, b) in &self.pairs {
            out += &format!("{a}\t{b}\n");
        }
        out
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

// ---------------------------------------------------------------------------------------------
// LEX-HASHING
// ---------------------------------------------------------------------------------------------

/// The 64-bit FNV-1a hash of some bytes (Fowler, Noll and Vo): the one [`crate::ground::seed`] keys its
/// streams with.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    fnv1a(bytes)
}

/// The hashing trick (LEX-HASHING): each token adds its sign to slot `h mod slots`, where `h` is
/// the 64-bit FNV-1a hash of its UTF-8 bytes and the sign is −1 when `h`'s top bit is set (+1
/// when `signed` is false). One hash gives both the slot and the sign, where Weinberger and
/// others use two. No vocabulary is kept.
///
/// The slots that are not 0, in increasing order, each with its count. Refused when `slots` is
/// 0.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::{fnv1a64, hashed_counts};
///
/// let counts = hashed_counts(&["to", "be", "or", "not", "to", "be"], 1024, false)?;
/// // Each token adds 1 to its slot, the FNV-1a hash of its bytes modulo the slots.
/// assert_eq!(counts.iter().map(|&(_, n)| n).sum::<i64>(), 6);
/// // "to" and "or" fall in one slot of the 1024: a collision, counted together.
/// assert_eq!(fnv1a64(b"to") % 1024, fnv1a64(b"or") % 1024);
/// assert!(counts.contains(&(fnv1a64(b"to") % 1024, 3)));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn hashed_counts<S: AsRef<str>>(
    tokens: &[S],
    slots: u64,
    signed: bool,
) -> Result<Vec<(u64, i64)>, Error> {
    if slots == 0 {
        return Err(refuse(OP_HASH, "there are no slots; at least one"));
    }
    let mut counts: BTreeMap<u64, i64> = BTreeMap::new();
    for t in tokens {
        let h = fnv1a(t.as_ref().as_bytes());
        let sign = if signed && h >> 63 == 1 { -1 } else { 1 };
        let c = counts.entry(h % slots).or_insert(0);
        *c = c
            .checked_add(sign)
            .ok_or(Error::Overflow { operation: OP_HASH })?;
    }
    Ok(counts.into_iter().filter(|(_, c)| *c != 0).collect())
}

/// An ordered list of distinct terms (LEX-HASHING's other path): a term's index is its place.
///
/// Its text is the line `vocabulary`, then one term a line; a term is not empty, has no tab and
/// no space at either end, and is listed once. A vocabulary has at least one term.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Vocabulary {
    terms: Vec<String>,
    index: BTreeMap<String, usize>,
}

impl Vocabulary {
    /// A vocabulary of these terms, in this order.
    pub fn new(terms: Vec<String>) -> Result<Self, Error> {
        if terms.is_empty() {
            return Err(refuse(OP_VOCABULARY, "it has no term; at least one"));
        }
        let mut index = BTreeMap::new();
        for (i, t) in terms.iter().enumerate() {
            if !term_ok(t) {
                return Err(refuse(
                    OP_VOCABULARY,
                    format!("term {i} is empty, has a tab or a line break, or starts or ends with a space"),
                ));
            }
            if index.insert(t.clone(), i).is_some() {
                return Err(refuse(OP_VOCABULARY, format!("`{t}` is listed twice")));
            }
        }
        Ok(Self { terms, index })
    }

    /// Read a vocabulary from its text, refusing it whole, with every wrong line named, when one
    /// line is wrong.
    pub fn read(text: &str) -> Result<Self, Error> {
        let lines = body(text, "vocabulary")?;
        let mut errors = Vec::new();
        let mut seen = BTreeSet::new();
        for (n, l) in &lines {
            if !term_ok(l) {
                errors.push((
                    *n,
                    "a term is not empty, has no tab and no space at either end".into(),
                ));
            } else if !seen.insert(*l) {
                errors.push((*n, format!("`{l}` is listed twice")));
            }
        }
        if lines.is_empty() {
            errors.push((1, "a vocabulary has at least one term".into()));
        }
        grammar(errors)?;
        Self::new(lines.iter().map(|(_, l)| (*l).to_string()).collect())
    }

    /// The terms, in order.
    pub fn terms(&self) -> &[String] {
        &self.terms
    }

    /// The number of terms.
    pub fn len(&self) -> usize {
        self.terms.len()
    }

    /// Never: a vocabulary has at least one term.
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty()
    }

    /// A term's place, if the vocabulary has it.
    pub fn index(&self, term: &str) -> Option<usize> {
        self.index.get(term).copied()
    }

    /// How many times each term occurs among the tokens, in the vocabulary's order, and how many
    /// tokens are not in it: those are counted, never dropped.
    pub fn counts<S: AsRef<str>>(&self, tokens: &[S]) -> (Vec<u64>, u64) {
        let mut counts = vec![0u64; self.terms.len()];
        let mut outside = 0u64;
        for t in tokens {
            match self.index(t.as_ref()) {
                Some(i) => counts[i] += 1,
                None => outside += 1,
            }
        }
        (counts, outside)
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        let mut out = String::from("vocabulary\n");
        for t in &self.terms {
            out += t;
            out.push('\n');
        }
        out
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The scores of TextTiling's block comparison (LEX-TEXTTILING, Hearst 1997 §5.2.1), one a gap
/// between token-sequences, each the cosine of the two blocks' term counts in fixed point with
/// `frac_bits` binary places: exactly `⌊cos · 2^f⌋`, by [`crate::ground::num::cos_fixed`].
///
/// The tokens are the text's, in order, each the index of its term or `None`. A `None` is a
/// token that counts towards the size of its token-sequence and not towards the similarity:
/// Hearst's stop words, or any token the caller leaves out. Which words are stop words, and how a
/// word becomes a term (lower case, a [`SuffixRules`] stem, a [`Vocabulary`] place, a hashed
/// slot), is the caller's, so the same counting serves every language.
///
/// The tokens are cut into token-sequences of `w` tokens, the last holding what is left. Gap `i`
/// lies between sequences `i` and `i + 1`, after token `(i + 1) · w`. Its two blocks are the `k`
/// sequences that end at sequence `i` and the `k` that start at sequence `i + 1`, as the paper's
/// prose has them, each cut short at the text's start or end. A block's weight for a term is its
/// count there, as in the paper. A gap where either block holds no term, so has no direction,
/// scores 0: the blocks share nothing. The distinct terms are numbered by their order, and then
/// each token enters and leaves each block once, finding its number by a search, so the scores
/// take time linear in the tokens but for that order, and memory in the distinct terms and the
/// gaps. A `k` past the text's sequences is the whole text on each side.
///
/// Refused with [`Error::OutsideDomain`] when `w` or `k` is 0, or `frac_bits` passes
/// [`crate::ground::num::COS_FRAC_BITS`], and with [`Error::Overflow`] when the product of a
/// gap's two squared norms passes 128 bits (blocks of about 2^32 tokens of one term). A text of
/// one token-sequence has no gap: no scores.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::block_scores;
///
/// // Four token-sequences of 4 tokens: the first two use terms 0 and 1, the last two terms 2 and 3.
/// let tokens: Vec<Option<usize>> =
///     [0, 0, 1, 1, 0, 0, 1, 1, 2, 2, 3, 3, 2, 2, 3, 3].into_iter().map(Some).collect();
/// // One block a side: the same terms give cosine 1 (256 with 8 binary places), different terms 0.
/// assert_eq!(block_scores(&tokens, 4, 1, 8)?, [256, 0, 256]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn block_scores(
    tokens: &[Option<usize>],
    w: usize,
    k: usize,
    frac_bits: u32,
) -> Result<Vec<i128>, Error> {
    if w == 0 || k == 0 {
        return Err(refuse(
            OP_TILING,
            format!("a token-sequence of {w} tokens and a block of {k}; each at least 1"),
        ));
    }
    if frac_bits > crate::ground::num::COS_FRAC_BITS {
        return Err(refuse(
            OP_TILING,
            format!(
                "{frac_bits} binary places; at most {}",
                crate::ground::num::COS_FRAC_BITS
            ),
        ));
    }
    let sequences = tokens.len().div_ceil(w);
    if sequences < 2 {
        return Ok(Vec::new());
    }
    // The distinct terms, numbered densely by their order, so the counts take memory in the number
    // of distinct terms alone, and each token finds its number as it enters or leaves a block.
    // Inserted one at a time: a set collected from an iterator first gathers and sorts every token.
    let mut distinct = BTreeSet::new();
    for t in tokens.iter().flatten() {
        distinct.insert(*t);
    }
    let terms: Vec<usize> = distinct.into_iter().collect();
    let number = |t: &usize| terms.binary_search(t).unwrap_or_default();
    let sequence = |j: usize| {
        tokens[j * w..((j + 1) * w).min(tokens.len())]
            .iter()
            .flatten()
            .map(number)
    };
    let mut blocks = Blocks {
        left: vec![0; terms.len()],
        right: vec![0; terms.len()],
        dot: 0,
        norm2_left: 0,
        norm2_right: 0,
    };
    blocks.enter_left(sequence(0));
    for j in 1..=k.min(sequences - 1) {
        blocks.enter_right(sequence(j));
    }
    let mut scores = Vec::with_capacity(sequences - 1);
    for i in 0..sequences - 1 {
        if i > 0 {
            // Sequence i crosses from the right block to the left; one may leave the left at
            // its start and one join the right at its end.
            blocks.leave_right(sequence(i));
            blocks.enter_left(sequence(i));
            if i >= k {
                blocks.leave_left(sequence(i - k));
            }
            if k < sequences - i {
                blocks.enter_right(sequence(i + k));
            }
        }
        scores.push(if blocks.norm2_left == 0 || blocks.norm2_right == 0 {
            0
        } else {
            crate::ground::num::cos_fixed(
                blocks.dot,
                blocks.norm2_left,
                blocks.norm2_right,
                frac_bits,
            )?
        });
    }
    Ok(scores)
}

/// The two blocks' term counts, their dot product and their squared norms, kept as tokens enter
/// and leave: each count moves by one, and the sums by what that changes.
struct Blocks {
    left: Vec<i128>,
    right: Vec<i128>,
    dot: i128,
    norm2_left: i128,
    norm2_right: i128,
}

impl Blocks {
    fn enter_left(&mut self, ids: impl Iterator<Item = usize>) {
        for t in ids {
            self.dot += self.right[t];
            self.norm2_left += 2 * self.left[t] + 1;
            self.left[t] += 1;
        }
    }

    fn leave_left(&mut self, ids: impl Iterator<Item = usize>) {
        for t in ids {
            self.left[t] -= 1;
            self.norm2_left -= 2 * self.left[t] + 1;
            self.dot -= self.right[t];
        }
    }

    fn enter_right(&mut self, ids: impl Iterator<Item = usize>) {
        for t in ids {
            self.dot += self.left[t];
            self.norm2_right += 2 * self.right[t] + 1;
            self.right[t] += 1;
        }
    }

    fn leave_right(&mut self, ids: impl Iterator<Item = usize>) {
        for t in ids {
            self.right[t] -= 1;
            self.norm2_right -= 2 * self.right[t] + 1;
            self.dot -= self.left[t];
        }
    }
}

/// The cutoff a depth must exceed to mark a boundary (Hearst 1997 §5.5): with `s̄` and `σ` the
/// mean and the standard deviation of the depths, `Liberal` is `s̄ − σ` and `Conservative`
/// `s̄ − σ/2`; `Above` is a fixed exact depth, for scores whose `s̄` and `σ` are not yet known,
/// such as a text still being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Cutoff {
    /// `s̄ − σ` (LC): more boundaries.
    Liberal,
    /// `s̄ − σ/2` (HC): fewer, more precise.
    Conservative,
    /// This depth, exactly.
    Above(Rational),
}

/// TextTiling's boundaries from gap scores: the smoothed scores, each gap's depth, and the gaps
/// that are boundaries, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tiling {
    /// The scores after smoothing.
    pub smoothed: Vec<Rational>,
    /// Each gap's depth: how far the scores climb on both sides before they fall.
    pub depths: Vec<Rational>,
    /// The gaps that are boundaries, in increasing order.
    pub boundaries: Vec<usize>,
}

/// TextTiling's depth stage (LEX-TEXTTILING-DEPTH, Hearst 1997 §5.3–5.5), on any gap scores:
/// [`block_scores`]'s, or any other exact score of the gaps between units (sentences, a cosine of
/// two block sums), so every kind of unit tiles through the same stage. Every step is exact.
///
/// 1. **Smoothing** (§5.4): `rounds` times, each score becomes the mean of the scores of the
///    `width / 2` gaps on each side of it and its own, taken from the round before; at the ends,
///    of the gaps there are. A `width` of 0 or no rounds leave the scores as they are.
/// 2. **Depth** (§5.3): from each gap the scores are climbed to the left while the next is not
///    smaller, and to the right the same way, and the depth is the two climbs' heights summed:
///    `(s_l − s_i) + (s_r − s_i)`. A gap on a slope climbs on one side only, and its depth is that
///    climb's height, but no valley lies there; nor at a step of equal scores on a slope. It is 0
///    at a peak, where the scores climb no higher on either side. Every gap of a flat floor
///    between two higher scores has the same depth, and each lies in the valley.
/// 3. **The cutoff** (§5.5): a gap is a boundary candidate where a valley occurs — the scores climb
///    on both sides of it, or on its one side at the first or the last gap, which is half a
///    valley — and its depth exceeds the cutoff: `s̄ − σ` ([`Cutoff::Liberal`]),
///    `s̄ − σ/2` ([`Cutoff::Conservative`]), `s̄` and `σ` the mean and the population standard
///    deviation of all the gaps' depths, or a fixed depth ([`Cutoff::Above`]). `σ` is irrational
///    in general, so Hearst's two are decided by squares: with `n` gaps, `S = Σd` and
///    `V = nΣd² − S²`, a depth `d` exceeds `s̄ − cσ` exactly when `S − nd < 0` or
///    `(S − nd)² < c²V`.
/// 4. **Spacing** (§5.3): the candidates are taken deepest first, the earlier gap first among
///    equal depths, each only if it lies at least `min_apart` gaps from every boundary taken.
///    Hearst requires at least three intervening token-sequences: `min_apart` 3.
///
/// Refused with [`Error::OutsideDomain`] when `width` is odd or `min_apart` is 0, and with
/// [`Error::Overflow`] where a sum, a mean or a square leaves the rationals of `i128`. Block
/// scores of 16 binary places stay far inside them; of 62, the squares of their depths do not,
/// though a fixed cutoff forms no square, and each round of smoothing can multiply the
/// denominators by up to `width + 1`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::{tile, Cutoff};
/// use fastwsp::ground::num::Rational;
///
/// // The gaps' scores dip at gap 2: the one boundary.
/// let scores: Vec<Rational> = [4, 4, 0, 4, 4].into_iter().map(Rational::integer).collect();
/// let tiling = tile(&scores, 2, 0, Cutoff::Liberal, 1)?;
/// assert_eq!(tiling.boundaries, [2]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn tile(
    scores: &[Rational],
    width: usize,
    rounds: usize,
    cutoff: Cutoff,
    min_apart: usize,
) -> Result<Tiling, Error> {
    if width % 2 == 1 {
        return Err(refuse(
            OP_TILING,
            format!("a smoothing width of {width}; it is even"),
        ));
    }
    if min_apart == 0 {
        return Err(refuse(
            OP_TILING,
            "boundaries at least 0 gaps apart; at least 1",
        ));
    }
    let n = scores.len();
    let mut smoothed = scores.to_vec();
    if width > 0 {
        for _ in 0..rounds {
            let before = smoothed.clone();
            for (g, out) in smoothed.iter_mut().enumerate() {
                let window = &before[g.saturating_sub(width / 2)..(g + width / 2 + 1).min(n)];
                let mut sum = Rational::ZERO;
                for s in window {
                    sum = sum.checked_add(s)?;
                }
                *out = sum.checked_div(&Rational::integer(window.len() as i128))?;
            }
            if smoothed == before {
                break;
            }
        }
    }
    // The climb from a gap goes where the climb from its neighbour goes, once it steps there.
    let mut left_peak: Vec<usize> = (0..n).collect();
    for i in 1..n {
        if smoothed[i - 1] >= smoothed[i] {
            left_peak[i] = left_peak[i - 1];
        }
    }
    let mut right_peak: Vec<usize> = (0..n).collect();
    for i in (0..n.saturating_sub(1)).rev() {
        if smoothed[i + 1] >= smoothed[i] {
            right_peak[i] = right_peak[i + 1];
        }
    }
    let mut depths = Vec::with_capacity(n);
    for i in 0..n {
        let up_left = smoothed[left_peak[i]].checked_sub(&smoothed[i])?;
        let up_right = smoothed[right_peak[i]].checked_sub(&smoothed[i])?;
        depths.push(up_left.checked_add(&up_right)?);
    }
    // Hearst's two cutoffs need the depths' sum and spread; a fixed depth needs neither.
    let count = Rational::integer(n as i128);
    let spread = match cutoff {
        Cutoff::Liberal | Cutoff::Conservative => {
            let (mut sum, mut squares) = (Rational::ZERO, Rational::ZERO);
            for d in &depths {
                sum = sum.checked_add(d)?;
                squares = squares.checked_add(&d.checked_mul(d)?)?;
            }
            let spread = count
                .checked_mul(&squares)?
                .checked_sub(&sum.checked_mul(&sum)?)?;
            Some((sum, spread))
        }
        Cutoff::Above(_) => None,
    };
    let mut candidates = Vec::new();
    for (i, d) in depths.iter().enumerate() {
        // A valley: the scores climb on both sides of the gap, or on its one side at an end.
        let valley = (i == 0 || smoothed[left_peak[i]] > smoothed[i])
            && (i + 1 == n || smoothed[right_peak[i]] > smoothed[i]);
        if *d <= Rational::ZERO || !valley {
            continue;
        }
        let exceeds = match (cutoff, spread) {
            (Cutoff::Above(at), _) => *d > at,
            (_, Some((sum, spread))) => {
                let scale = Rational::integer(if cutoff == Cutoff::Liberal { 1 } else { 4 });
                let x = sum.checked_sub(&count.checked_mul(d)?)?;
                x < Rational::ZERO || scale.checked_mul(&x.checked_mul(&x)?)? < spread
            }
            (_, None) => false,
        };
        if exceeds {
            candidates.push(i);
        }
    }
    candidates.sort_by(|a, b| depths[*b].cmp(&depths[*a]).then(a.cmp(b)));
    let mut taken = BTreeSet::new();
    for g in candidates {
        let near = taken
            .range(g.saturating_sub(min_apart - 1)..=g.saturating_add(min_apart - 1))
            .next()
            .is_some();
        if !near {
            taken.insert(g);
        }
    }
    Ok(Tiling {
        smoothed,
        depths,
        boundaries: taken.into_iter().collect(),
    })
}

// ---------------------------------------------------------------------------------------------
// LEX-PUNKT
// ---------------------------------------------------------------------------------------------

/// `ln 2` lies strictly between this double, the standard library's, and the next one up. A
/// test holds its bits and proves it with whole numbers.
const LN_2_BELOW: f64 = std::f64::consts::LN_2;

/// `1/e` lies strictly between this double and the next one up. A test proves it with whole
/// numbers.
const INV_E_BELOW: f64 = 0.367_879_441_171_442_3;

fn punkt_overflow() -> Error {
    Error::Overflow {
        operation: OP_PUNKT,
    }
}

/// `count` binary logarithms of `q`, in units of `2^-48`: their sum lies in
/// `[sum, sum + slack]`. [`log2_fixed`] puts one logarithm in `[r, r + 2)` units, and gives it
/// exactly where `q` is a power of two, which then adds no slack.
fn log_units(count: u64, q: &Rational, overflow: fn() -> Error) -> Result<(i128, i128), Error> {
    let r = log2_fixed(q, LOG2_FRAC_BITS)?;
    let exact = q.numerator().unsigned_abs().is_power_of_two()
        && q.denominator().unsigned_abs().is_power_of_two();
    let count = i128::from(count);
    let sum = count.checked_mul(r).ok_or_else(overflow)?;
    Ok((sum, if exact { 0 } else { 2 * count }))
}

/// A whole number between two doubles: itself where it is one, else the doubles either side of
/// the nearest.
fn whole(n: u128) -> (f64, f64) {
    let f = n as f64;
    if n < 1 << 53 {
        (f, f)
    } else {
        (next_down(f), next_up(f))
    }
}

/// The product of two enclosures of values that are not negative, stepped outward, the low end
/// never below 0. A factor that is exactly 1 changes nothing.
fn times((a_lo, a_hi): (f64, f64), (b_lo, b_hi): (f64, f64)) -> (f64, f64) {
    if (b_lo, b_hi) == (1.0, 1.0) {
        (a_lo, a_hi)
    } else if (a_lo, a_hi) == (1.0, 1.0) {
        (b_lo, b_hi)
    } else {
        (next_down(a_lo * b_lo).max(0.0), next_up(a_hi * b_hi))
    }
}

/// An enclosure of a value in `(0, 1]` raised to a whole power, by squaring: past the doubles'
/// range it is `[0, the least double above 0]`.
fn power(base: (f64, f64), mut n: u64) -> (f64, f64) {
    let (mut out, mut square) = ((1.0, 1.0), base);
    while n > 0 && base != (1.0, 1.0) {
        if n & 1 == 1 {
            out = times(out, square);
        }
        n >>= 1;
        if n > 0 {
            square = times(square, square);
        }
    }
    out
}

/// What Punkt's type stage says of a type (LEX-PUNKT).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PunktVerdict {
    /// Its score is at least the threshold: an abbreviation.
    Abbreviation,
    /// Its score is below the threshold: an ordinary word.
    Ordinary,
    /// The enclosure of its score holds the threshold, so neither is proved. It is not in the
    /// learnt list.
    Undecided,
}

impl PunktVerdict {
    /// Its name in lower case: `abbreviation`, `ordinary` or `undecided`.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Abbreviation => "abbreviation",
            Self::Ordinary => "ordinary",
            Self::Undecided => "undecided",
        }
    }
}

/// One candidate of Punkt's type stage (LEX-PUNKT): a type that occurs with a final full stop,
/// its counts, its score and what the score says.
#[derive(Clone, Debug, PartialEq)]
pub struct PunktType {
    word: String,
    with_period: u64,
    without_period: u64,
    length: u64,
    internal: u64,
    log_lambda: Interval,
    score: Interval,
    verdict: PunktVerdict,
}

impl PunktType {
    /// The type: lower-cased, without its final full stop.
    pub fn word(&self) -> &str {
        &self.word
    }

    /// How many of its tokens end in one full stop: `C(w, •)`.
    pub const fn with_period(&self) -> u64 {
        self.with_period
    }

    /// How many of its tokens end in none: `C(w, ¬•)`.
    pub const fn without_period(&self) -> u64 {
        self.without_period
    }

    /// Its characters, less its internal full stops (the paper's eq. 8).
    pub const fn length(&self) -> u64 {
        self.length
    }

    /// Its internal full stops.
    pub const fn internal(&self) -> u64 {
        self.internal
    }

    /// The revised log-likelihood ratio (the paper's eq. 3 to 5), enclosed.
    pub const fn log_lambda(&self) -> Interval {
        self.log_lambda
    }

    /// The ratio times the three factors (eq. 9 to 11), enclosed: what eq. 12 compares with the
    /// threshold.
    pub const fn score(&self) -> Interval {
        self.score
    }

    /// What the score says against the threshold.
    pub const fn verdict(&self) -> PunktVerdict {
        self.verdict
    }
}

/// What Punkt's type stage found in the texts counted (LEX-PUNKT): the counts, and every
/// candidate with its score and verdict.
#[derive(Clone, Debug, PartialEq)]
pub struct PunktTypes {
    tokens: u64,
    periods: u64,
    alternative: Rational,
    threshold: Rational,
    types: Vec<PunktType>,
}

impl PunktTypes {
    /// The tokens counted: `N`.
    pub const fn tokens(&self) -> u64 {
        self.tokens
    }

    /// The tokens that end in one full stop: `C(•)`.
    pub const fn periods(&self) -> u64 {
        self.periods
    }

    /// The alternative hypothesis's probability that a full stop follows an abbreviation.
    pub const fn alternative(&self) -> Rational {
        self.alternative
    }

    /// The threshold a score must reach.
    pub const fn threshold(&self) -> Rational {
        self.threshold
    }

    /// Every candidate, a type that occurs with a final full stop, in the order of the types'
    /// code points.
    pub fn types(&self) -> &[PunktType] {
        &self.types
    }

    /// The learnt list: the types whose verdict is [`PunktVerdict::Abbreviation`], in the same
    /// order, written as a [`Splitter`] lists abbreviations.
    pub fn abbreviations(&self) -> Vec<String> {
        self.types
            .iter()
            .filter(|t| t.verdict == PunktVerdict::Abbreviation)
            .map(|t| t.word.clone())
            .collect()
    }

    /// How many candidates are [`PunktVerdict::Undecided`].
    pub fn undecided(&self) -> usize {
        self.types
            .iter()
            .filter(|t| t.verdict == PunktVerdict::Undecided)
            .count()
    }
}

/// Punkt's type stage (LEX-PUNKT; Kiss & Strunk 2006, §2.1 and §3): which word types of a text
/// are abbreviations, learnt from the text's own counts, with no list and no language.
///
/// **The counts.** A token is a run of characters that are not spaces. Its core runs from its
/// first alphanumeric character to its last (a letter or a numeral of any script, as Unicode
/// classes them), with the full stops that follow that last one directly; what lies outside
/// (quotation marks, brackets, commas, a question mark) is not part of it, and a token with no
/// such character is not counted. The full stop is the first terminator of the
/// [`Splitter`] the fold was made with. A core that ends in exactly one full stop is a
/// **candidate**: its type is the rest, lower-cased. A core that ends in none is a token of its
/// type without a full stop. A core that ends in two or more is an ellipsis, counted among the
/// tokens and nowhere else. The paper takes its corpora already cut into tokens and gives no
/// rule, so this one is the crate's reading; [`add_counts`](Self::add_counts) takes the counts of
/// any other.
///
/// **The score.** With `N` the tokens, `C(•)` those that end in one full stop, and for a type
/// `w`, `k` its tokens with a full stop and `c` those without:
///
/// - the revised log-likelihood ratio (eq. 3 to 5) compares "a full stop follows `w` as often as
///   it follows any token", `p0 = C(•)/N`, with "it almost always does", `pA = 99/100`:
///   `log λ = −2·(k·ln(p0/pA) + c·ln((1 − p0)/(1 − pA)))`;
/// - it is scaled by three factors: `e^(−length)`, the length being the type's characters less
///   its internal full stops (eq. 8, 9); the internal full stops plus 1 (eq. 10); and
///   `length^(−c)` (eq. 11);
/// - `w` is an abbreviation where the product is at least `3/10` (eq. 12).
///
/// **Exact where it can be, enclosed where it cannot.** The counts and the two probabilities are
/// exact. Each logarithm is [`log2_fixed`] at 48 binary places times `ln 2`; `ln 2` and `1/e` are
/// each held between two adjacent doubles; the powers are taken by squaring; and every product is
/// stepped outward. So [`PunktType::log_lambda`] and [`PunktType::score`] are intervals that hold
/// the real values, the same on every platform. Each logarithm is held to `2^-47`, so the ratio's
/// interval is about `(k + c)·10^-14` wide whatever the ratio's size, and widest relative to a
/// ratio near 0; a logarithm of a power of two is exact and adds nothing, so a ratio that is 0
/// because `p0` is the alternative itself is given as 0. The verdict compares the score's ends with the threshold exactly: an abbreviation when the low end
/// reaches it, ordinary when the high end is below it, and [`PunktVerdict::Undecided`] when the
/// interval holds it. Whether a score can equal the threshold is not known, so that third answer
/// is kept, and never guessed.
///
/// **What it is for.** [`PunktTypes::abbreviations`] is a list a [`Splitter`] takes
/// ([`Splitter::with_abbreviations`]), beside any list delivered, as the paper's §6.4.4 adds one
/// to the other. The splitter's own rules then apply; they are not the paper's second stage,
/// which decides each full stop from the token after it: that is [`PunktContextFold`].
///
/// The fold keeps two counts for every type it has seen, since a type may take its first full
/// stop late: its memory grows with the distinct types, not with the text.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::{PunktFold, PunktVerdict, Splitter};
///
/// let splitter = Splitter::read(
///     "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n\
///      list-markers\napostrophes '\njoiners . ,",
/// )?;
/// let mut fold = PunktFold::new(&splitter);
/// for _ in 0..4 {
///     fold.add("We met Dr. Lee and Dr. Kay at noon. The talk ran late, the room was full.")?;
/// }
/// let types = fold.result()?;
/// // `dr` always takes a full stop and is short: an abbreviation. `noon` and `full` take one
/// // too, but they are long, so their scores stay under 3/10.
/// assert_eq!(types.abbreviations(), ["dr"]);
/// let noon = types.types().iter().find(|t| t.word() == "noon").expect("a candidate");
/// assert_eq!(noon.verdict(), PunktVerdict::Ordinary);
/// // The learnt list goes into the splitter, and "Dr." no longer ends a sentence.
/// let learnt = splitter.with_abbreviations(&types.abbreviations())?;
/// assert_eq!(learnt.split("Dr. Lee came. It rained.").sentences().len(), 2);
/// assert_eq!(splitter.split("Dr. Lee came. It rained.").sentences().len(), 3);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PunktFold {
    stop: char,
    alternative: Rational,
    threshold: Rational,
    tokens: u64,
    periods: u64,
    /// Each type's tokens with one final full stop, and without one.
    types: BTreeMap<String, (u64, u64)>,
}

impl PunktFold {
    /// A fold with nothing counted, the paper's values (`pA = 99/100`, the threshold `3/10`), and
    /// the splitter's first terminator as the full stop.
    pub fn new(splitter: &Splitter) -> Self {
        Self {
            stop: splitter.terminators[0],
            alternative: Rational::new(99, 100).expect("99/100"),
            threshold: Rational::new(3, 10).expect("3/10"),
            tokens: 0,
            periods: 0,
            types: BTreeMap::new(),
        }
    }

    /// A fold with another alternative probability and threshold. Refused with
    /// [`Error::OutsideDomain`] unless `0 < alternative < 1`. The threshold is any exact number,
    /// of either sign.
    pub fn with(
        splitter: &Splitter,
        alternative: Rational,
        threshold: Rational,
    ) -> Result<Self, Error> {
        if alternative <= Rational::ZERO || alternative >= Rational::ONE {
            return Err(refuse(
                OP_PUNKT,
                format!("the alternative probability {alternative} is not between 0 and 1"),
            ));
        }
        Ok(Self {
            alternative,
            threshold,
            ..Self::new(splitter)
        })
    }

    /// Count a text's tokens, by the rule above. Refused with [`Error::Overflow`] where a count
    /// would leave `u64`, and then nothing is counted.
    pub fn add(&mut self, text: &str) -> Result<(), Error> {
        let stop = self.stop;
        let cores = || {
            text.split(char::is_whitespace)
                .filter_map(move |t| punkt_core(t, stop))
        };
        // No count passes the tokens', so only that one can overflow. A text has no more tokens
        // than bytes, so only a fold that close to the end counts the text twice.
        let bytes = u64::try_from(text.len()).unwrap_or(u64::MAX);
        if self.tokens.checked_add(bytes).is_none() {
            let n = u64::try_from(cores().count()).map_err(|_| punkt_overflow())?;
            self.tokens.checked_add(n).ok_or_else(punkt_overflow)?;
        }
        for (word, stops) in cores() {
            self.tokens += 1;
            match stops {
                0 => self.types.entry(word).or_insert((0, 0)).1 += 1,
                1 => {
                    self.types.entry(word).or_insert((0, 0)).0 += 1;
                    self.periods += 1;
                }
                // An ellipsis: among the tokens, and nowhere else.
                _ => {}
            }
        }
        Ok(())
    }

    /// Count a type by numbers a caller's own tokens gave: `with_period` of its tokens ending in
    /// one full stop and `without_period` ending in none. The type is written lower-cased and
    /// without its final full stop, and holds at least one character that is not a full stop.
    /// Refused with [`Error::OutsideDomain`] where it is not, and with [`Error::Overflow`] where
    /// a count would leave `u64`; then nothing is counted.
    pub fn add_counts(
        &mut self,
        word: &str,
        with_period: u64,
        without_period: u64,
    ) -> Result<(), Error> {
        punkt_written(OP_PUNKT, "type", word, self.stop)?;
        let both = with_period
            .checked_add(without_period)
            .ok_or_else(punkt_overflow)?;
        let tokens = self.tokens.checked_add(both).ok_or_else(punkt_overflow)?;
        // No count passes the tokens', which did not overflow.
        let counts = self.types.entry(word.to_string()).or_insert((0, 0));
        counts.0 += with_period;
        counts.1 += without_period;
        self.periods += with_period;
        self.tokens = tokens;
        Ok(())
    }

    /// Count tokens that are no type's: ellipses, and any other token a caller's own rule counts
    /// among `N` alone. Refused with [`Error::Overflow`] where the count would leave `u64`.
    pub fn add_tokens(&mut self, tokens: u64) -> Result<(), Error> {
        self.tokens = self.tokens.checked_add(tokens).ok_or_else(punkt_overflow)?;
        Ok(())
    }

    /// Merge another fold into this one: the fold of both's texts. Refused with
    /// [`Error::OutsideDomain`] where the two differ in their full stop, alternative or
    /// threshold, and with [`Error::Overflow`] where a count would leave `u64`; then this one is
    /// unchanged.
    pub fn merge(&mut self, other: &PunktFold) -> Result<(), Error> {
        if (self.stop, self.alternative, self.threshold)
            != (other.stop, other.alternative, other.threshold)
        {
            return Err(refuse(
                OP_PUNKT,
                "the two folds differ in their full stop, alternative or threshold",
            ));
        }
        let tokens = self
            .tokens
            .checked_add(other.tokens)
            .ok_or_else(punkt_overflow)?;
        // No count passes the tokens', which did not overflow.
        for (word, (with, without)) in &other.types {
            let counts = self.types.entry(word.clone()).or_insert((0, 0));
            counts.0 += with;
            counts.1 += without;
        }
        self.periods += other.periods;
        self.tokens = tokens;
        Ok(())
    }

    /// The alternative hypothesis's probability that a full stop follows an abbreviation.
    pub const fn alternative(&self) -> Rational {
        self.alternative
    }

    /// The threshold a score must reach.
    pub const fn threshold(&self) -> Rational {
        self.threshold
    }

    /// The tokens counted so far: `N`.
    pub const fn tokens(&self) -> u64 {
        self.tokens
    }

    /// The distinct types held so far, candidates or not: what the fold's memory grows with.
    pub fn distinct(&self) -> usize {
        self.types.len()
    }

    /// Every candidate with its score and verdict. Refused with [`Error::Overflow`] where the
    /// alternative's fraction, divided into the counts', leaves the rationals of `i128`; the
    /// paper's `99/100` never does.
    pub fn result(&self) -> Result<PunktTypes, Error> {
        // Sized once: a list grown as it fills would hold up to twice the candidates.
        let candidates = self.types.values().filter(|counts| counts.0 > 0).count();
        let mut types = Vec::with_capacity(candidates);
        for (word, &(with_period, without_period)) in &self.types {
            if with_period == 0 {
                continue;
            }
            let internal = word.chars().filter(|c| *c == self.stop).count();
            let length = word.chars().count() - internal;
            let (internal, length) = (
                u64::try_from(internal).map_err(|_| punkt_overflow())?,
                u64::try_from(length).map_err(|_| punkt_overflow())?,
            );
            let log_lambda = self.log_lambda(with_period, without_period)?;
            let score = punkt_scaled(log_lambda, length, internal, without_period)?;
            types.push(PunktType {
                word: word.clone(),
                with_period,
                without_period,
                length,
                internal,
                log_lambda,
                score,
                verdict: self.verdict(score),
            });
        }
        Ok(PunktTypes {
            tokens: self.tokens,
            periods: self.periods,
            alternative: self.alternative,
            threshold: self.threshold,
            types,
        })
    }

    /// `−2·(k·ln(p0/pA) + c·ln((1 − p0)/(1 − pA)))`, enclosed, for a candidate: `k ≥ 1`, so
    /// `p0 > 0`; and where `c ≥ 1` those tokens are among `N` and not among `C(•)`, so `p0 < 1`.
    fn log_lambda(&self, k: u64, c: u64) -> Result<Interval, Error> {
        let p0 = Rational::new(i128::from(self.periods), i128::from(self.tokens))?;
        let term = |count: u64, q: Rational| log_units(count, &q, punkt_overflow);
        let (mut sum, mut slack) = term(k, p0.checked_div(&self.alternative)?)?;
        if c > 0 {
            let rest = Rational::ONE.checked_sub(&p0)?;
            let against = Rational::ONE.checked_sub(&self.alternative)?;
            let (more, loose) = term(c, rest.checked_div(&against)?)?;
            sum = sum.checked_add(more).ok_or_else(punkt_overflow)?;
            slack += loose;
        }
        if (sum, slack) == (0, 0) {
            // Every logarithm is of 1: the ratio is 0, and is given as 0.
            return Interval::new(0.0, 0.0);
        }
        let top = sum.checked_add(slack).ok_or_else(punkt_overflow)?;
        // −2·ln 2·[sum, top]/2^48 is −ln 2·[sum, top]/2^47.
        let unit = 1i128 << (LOG2_FRAC_BITS - 1);
        let sum_in_bits = Interval::new(
            Rational::new(sum, unit)?.enclose().0,
            Rational::new(top, unit)?.enclose().1,
        )?;
        let minus_ln_2 = Interval::new(-next_up(LN_2_BELOW), -LN_2_BELOW)?;
        sum_in_bits.mul(&minus_ln_2)
    }

    /// What a score says against the threshold, exactly: the threshold lies between two adjacent
    /// doubles or is one ([`Rational::enclose`]), so a double reaches it exactly when it reaches
    /// the upper of the two.
    fn verdict(&self, score: Interval) -> PunktVerdict {
        let reached = self.threshold.enclose().1;
        if score.lo() >= reached {
            PunktVerdict::Abbreviation
        } else if score.hi() < reached {
            PunktVerdict::Ordinary
        } else {
            PunktVerdict::Undecided
        }
    }
}

/// A ratio times the three factors: `e^(−length)`, the internal full stops plus 1, and
/// `length^(−c)`. The three are enclosed and multiplied first, none of them negative, and the
/// signs of the ratio's ends then pick the score's: where the ratio's low end is not below 0
/// neither is the score's, and a ratio of exactly 0 gives a score of exactly 0.
fn punkt_scaled(
    log_lambda: Interval,
    length: u64,
    internal: u64,
    without_period: u64,
) -> Result<Interval, Error> {
    let by_length = power((INV_E_BELOW, next_up(INV_E_BELOW)), length);
    let by_periods = whole(u128::from(internal) + 1);
    let (lo, hi) = whole(u128::from(length));
    let one_over = if length == 1 {
        (1.0, 1.0)
    } else {
        (next_down(1.0 / hi), next_up(1.0 / lo))
    };
    let (f_lo, f_hi) = times(
        times(by_length, by_periods),
        power(one_over, without_period),
    );
    let (l_lo, l_hi) = (log_lambda.lo(), log_lambda.hi());
    let lo = if l_lo >= 0.0 {
        next_down(l_lo * f_lo).max(0.0)
    } else {
        next_down(l_lo * f_hi)
    };
    let hi = if l_hi <= 0.0 {
        next_up(l_hi * f_lo).min(0.0)
    } else {
        next_up(l_hi * f_hi)
    };
    Interval::new(lo, hi)
}

/// A token's core by the rule of [`PunktFold`]: its type, lower-cased, and how many full stops
/// follow its last alphanumeric character directly. `None` when it holds none.
/// How a type is written, for both stages: not empty, with no space, lower-cased and without its
/// final full stop. `what` is the word's name to the caller: a type, or an abbreviation.
fn punkt_written(operation: &'static str, what: &str, word: &str, stop: char) -> Result<(), Error> {
    let bad = |reason: &str| refuse(operation, format!("the {what} `{word}` {reason}"));
    if word.is_empty() || word.chars().any(char::is_whitespace) {
        return Err(bad("is empty or holds a space"));
    }
    if lower(word) != word {
        return Err(bad("is not lower-cased"));
    }
    if word.ends_with(stop) {
        return Err(bad("is written without its final full stop"));
    }
    Ok(())
}

fn punkt_core(token: &str, stop: char) -> Option<(String, usize)> {
    let first = token.char_indices().find(|(_, c)| c.is_alphanumeric())?.0;
    let (last, c) = token
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_alphanumeric())?;
    let end = last + c.len_utf8();
    let stops = token[end..].chars().take_while(|c| *c == stop).count();
    Some((lower(&token[first..end]), stops))
}

/// Punkt's type stage over one text (LEX-PUNKT): [`PunktFold::new`], [`PunktFold::add`] and
/// [`PunktFold::result`] in one call.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::{punkt_types, Splitter};
///
/// let splitter = Splitter::read(
///     "splitter\nterminators .\nclosers\nopeners\nabbreviations\ninitials no\nlist-markers\n\
///      apostrophes\njoiners",
/// )?;
/// let text = "It was 5 p.m. there. At 6 p.m. we left. By 7 p.m. it was dark there";
/// let types = punkt_types(&splitter, text)?;
/// assert_eq!((types.tokens(), types.periods()), (17, 5));
/// // `p.m` has an internal full stop and never lacks its final one; `there` once does.
/// assert_eq!(types.abbreviations(), ["p.m"]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn punkt_types(splitter: &Splitter, text: &str) -> Result<PunktTypes, Error> {
    let mut fold = PunktFold::new(splitter);
    fold.add(text)?;
    fold.result()
}

// ---------------------------------------------------------------------------------------------
// LEX-DUNNING
// ---------------------------------------------------------------------------------------------

fn dunning_overflow() -> Error {
    Error::Overflow {
        operation: OP_DUNNING,
    }
}

/// Dunning's log-likelihood ratio of two binomials (LEX-DUNNING), as [`log_likelihood`] and
/// [`pair_likelihood`] give it: the four counts, an interval that holds `−2 log λ`, and which of
/// the two proportions is the larger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LogLikelihood {
    counts: (u64, u64, u64, u64),
    ratio: Interval,
    ordering: Ordering,
}

impl LogLikelihood {
    /// The two binomials it compares: `(k1, n1, k2, n2)`, `k1` of `n1` and `k2` of `n2`. From
    /// [`pair_likelihood`] they are the counts its four were mapped to.
    pub const fn counts(&self) -> (u64, u64, u64, u64) {
        self.counts
    }

    /// An interval of doubles that holds `−2 log λ`, its low end never below 0. It is `[0, 0]`
    /// exactly where the two proportions are equal, and nowhere else is its high end 0.
    pub const fn ratio(&self) -> Interval {
        self.ratio
    }

    /// The first proportion against the second, exactly: `k1/n1` compared with `k2/n2` by whole
    /// numbers. The ratio is large when the two differ either way, so this says which way.
    pub const fn ordering(&self) -> Ordering {
        self.ordering
    }

    /// Whether `−2 log λ` is at least `threshold`: `Some(true)` where the interval's low end
    /// reaches it, `Some(false)` where its high end is below it, and `None` where the interval
    /// holds the threshold, so that neither is proved. The threshold is any exact number: it
    /// lies between two adjacent doubles or is one ([`Rational::enclose`]), so a double reaches
    /// it exactly when it reaches the upper of the two.
    pub fn reaches(&self, threshold: &Rational) -> Option<bool> {
        let reached = threshold.enclose().1;
        if self.ratio.lo() >= reached {
            Some(true)
        } else if self.ratio.hi() < reached {
            Some(false)
        } else {
            None
        }
    }
}

/// Dunning's log-likelihood ratio of two binomials (LEX-DUNNING; Dunning 1993, §5.3): `k1`
/// successes of `n1` trials against `k2` of `n2`, and how far the two proportions are from being
/// one.
///
/// With `p1 = k1/n1`, `p2 = k2/n2`, `p = (k1 + k2)/(n1 + n2)` and `L(p, k, n) = p^k (1 − p)^(n − k)`,
/// `−2 log λ = 2·[log L(p1, k1, n1) + log L(p2, k2, n2) − log L(p, k1, n1) − log L(p, k2, n2)]`.
/// It is computed as
/// `2·[k1·ln(p1/p) + (n1 − k1)·ln((1 − p1)/(1 − p)) + k2·ln(p2/p) + (n2 − k2)·ln((1 − p2)/(1 − p))]`,
/// a term whose count is 0 left out, since `0 · ln 0` is 0 in a likelihood.
///
/// **Exact, then enclosed.** The three proportions and their four quotients are exact rationals.
/// Each logarithm is `log₂ q · ln 2`, `log₂ q` from [`log2_fixed`] at 48 binary places and
/// `ln 2` held between two adjacent doubles, so the answer calls nothing of a platform's
/// mathematical library and is the same interval everywhere. It is about `(n1 + n2)·10^-14`
/// wide: each logarithm is held to `2^-47`, whatever the ratio's size, and a logarithm of a
/// power of two is exact and adds nothing. Where `k1·n2 = k2·n1` the proportions are equal, the
/// ratio is 0, and `[0, 0]` is given without a logarithm taken.
///
/// **Which way.** The ratio is as large for a proportion far below the other as for one far
/// above it. [`LogLikelihood::ordering`] says which, by whole numbers, and
/// [`LogLikelihood::reaches`] reads a threshold only where the interval's ends clear it.
///
/// # Errors
///
/// [`Error::OutsideDomain`] where a total is 0 or a count is larger than its total.
/// [`Error::Overflow`] where a quotient of two proportions, in lowest terms, leaves `i128`:
/// never while the four counts are below `2^63`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::log_likelihood;
/// use fastwsp::ground::num::Rational;
/// use std::cmp::Ordering;
///
/// // 30 of 100 against 10 of 100.
/// let found = log_likelihood(30, 100, 10, 100)?;
/// let ratio = found.ratio();
/// assert!(12.97 < ratio.lo() && ratio.hi() < 12.98 && ratio.hi() - ratio.lo() < 1e-11);
/// assert_eq!(found.ordering(), Ordering::Greater);
/// // Above 7.88, the 99.5% point of χ² with one degree of freedom, and proved so.
/// assert_eq!(found.reaches(&Rational::new(788, 100)?), Some(true));
/// // Equal proportions: exactly 0.
/// assert_eq!(log_likelihood(3, 10, 30, 100)?.ratio().hi(), 0.0);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn log_likelihood(k1: u64, n1: u64, k2: u64, n2: u64) -> Result<LogLikelihood, Error> {
    if n1 == 0 || n2 == 0 {
        return Err(refuse(
            OP_DUNNING,
            format!("a total is 0, so it has no proportion: {k1} of {n1} against {k2} of {n2}"),
        ));
    }
    if k1 > n1 || k2 > n2 {
        return Err(refuse(
            OP_DUNNING,
            format!("a count is larger than its total: {k1} of {n1} against {k2} of {n2}"),
        ));
    }
    let counts = (k1, n1, k2, n2);
    let ordering = (u128::from(k1) * u128::from(n2)).cmp(&(u128::from(k2) * u128::from(n1)));
    if ordering == Ordering::Equal {
        return Ok(LogLikelihood {
            counts,
            ratio: Interval::new(0.0, 0.0)?,
            ordering,
        });
    }
    // The proportions differ, so the pooled one is strictly between 0 and 1.
    let pooled = Rational::new(
        i128::from(k1) + i128::from(k2),
        i128::from(n1) + i128::from(n2),
    )?;
    let pooled_rest = Rational::ONE.checked_sub(&pooled)?;
    let (mut sum, mut slack) = (0i128, 0i128);
    for (k, n) in [(k1, n1), (k2, n2)] {
        let own = Rational::new(i128::from(k), i128::from(n))?;
        let own_rest = Rational::ONE.checked_sub(&own)?;
        for (count, top, bottom) in [(k, own, pooled), (n - k, own_rest, pooled_rest)] {
            if count == 0 {
                continue;
            }
            let q = top.checked_div(&bottom).map_err(|_| dunning_overflow())?;
            let (more, loose) = log_units(count, &q, dunning_overflow)?;
            sum = sum.checked_add(more).ok_or_else(dunning_overflow)?;
            slack += loose;
        }
    }
    let top = sum.checked_add(slack).ok_or_else(dunning_overflow)?;
    // 2·ln 2·[sum, top]/2^48 is ln 2·[sum, top]/2^47. The ratio is above 0 here, so `top` is.
    let unit = 1i128 << (LOG2_FRAC_BITS - 1);
    let in_bits = Interval::new(
        Rational::new(sum, unit)?.enclose().0,
        Rational::new(top, unit)?.enclose().1,
    )?;
    let ratio = in_bits.mul(&Interval::new(LN_2_BELOW, next_up(LN_2_BELOW))?)?;
    Ok(LogLikelihood {
        counts,
        ratio: Interval::new(ratio.lo().max(0.0), ratio.hi())?,
        ordering,
    })
}

/// The log-likelihood ratio of a pair of words from its four counts (LEX-DUNNING): does the
/// second follow the first more or less often than it follows anything else?
///
/// `pair` is how often the second follows the first, `first` and `second` how often each occurs,
/// and `tokens` how many tokens were counted. The two binomials are the second word after the
/// first, `pair` of `first`, and the second word after any other token, `second − pair` of
/// `tokens − first`; [`log_likelihood`] compares them, and [`LogLikelihood::counts`] gives the
/// four. The ordering is `Greater` exactly where `pair/first > second/tokens`: the second word
/// follows the first more often than it follows a token at large, the condition Kiss & Strunk
/// (2006, eq. 7) add to the ratio before they call a pair a collocation.
///
/// # Errors
///
/// [`Error::OutsideDomain`] where the pair is counted more often than one of its words; the
/// two words, the pair counted once, more often than there are tokens (`first + second − pair`
/// past `tokens`); the first word never occurs, or is every token.
/// [`Error::Overflow`] as [`log_likelihood`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::pair_likelihood;
/// use std::cmp::Ordering;
///
/// // Of 1,000 tokens, 20 are "new" and 12 are "york"; "york" follows "new" 9 times.
/// let found = pair_likelihood(9, 20, 12, 1000)?;
/// assert_eq!(found.counts(), (9, 20, 3, 980));
/// assert_eq!(found.ordering(), Ordering::Greater);
/// assert!(found.ratio().lo() > 60.0);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn pair_likelihood(
    pair: u64,
    first: u64,
    second: u64,
    tokens: u64,
) -> Result<LogLikelihood, Error> {
    let counted = || format!("pair {pair}, first {first}, second {second}, tokens {tokens}");
    if pair > first || pair > second {
        return Err(refuse(
            OP_DUNNING,
            format!(
                "the pair is counted more often than one of its words: {}",
                counted()
            ),
        ));
    }
    if first == 0 {
        return Err(refuse(
            OP_DUNNING,
            format!(
                "the first word never occurs, so nothing follows it: {}",
                counted()
            ),
        ));
    }
    if first > tokens || second - pair > tokens - first {
        return Err(refuse(
            OP_DUNNING,
            format!(
                "the two words are counted more often than there are tokens: {}",
                counted()
            ),
        ));
    }
    if first == tokens {
        return Err(refuse(
            OP_DUNNING,
            format!(
                "every token is the first word, so no other is left to compare with: {}",
                counted()
            ),
        ));
    }
    log_likelihood(pair, first, second - pair, tokens - first)
}

// ---------------------------------------------------------------------------------------------
// LEX-PUNKT-TOKEN
// ---------------------------------------------------------------------------------------------

/// The one type every number is counted as in a pair and among the starters (Kiss & Strunk 2006,
/// footnote 7). A type starts with a letter or a numeral, so no type is spelt this way.
const PUNKT_NUMBER: &str = "##number##";

/// The type occurs with an upper-case first letter somewhere.
const SEEN_UPPER: u8 = 1;
/// The type occurs with a lower-case first letter somewhere.
const SEEN_LOWER: u8 = 2;
/// The type occurs with an upper-case first letter clearly inside a sentence.
const SEEN_UPPER_INSIDE: u8 = 4;
/// The type occurs with a lower-case first letter after a sure sentence boundary.
const SEEN_LOWER_AFTER: u8 = 8;
/// The type is a frequent sentence starter. Set by [`PunktContextFold::result`] alone.
const SEEN_STARTER: u8 = 16;

fn punkt_token_overflow() -> Error {
    Error::Overflow {
        operation: OP_PUNKT_TOKEN,
    }
}

/// What Punkt says of one token-final full stop (LEX-PUNKT-TOKEN): the paper's five tags.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PunktTag {
    /// `<A>`: the full stop of an abbreviation, and no sentence ends.
    Abbreviation,
    /// `<E>`: an ellipsis, and no sentence ends.
    Ellipsis,
    /// `<S>`: the end of a sentence.
    Sentence,
    /// `<A><S>`: the full stop of an abbreviation that also ends its sentence.
    AbbreviationSentence,
    /// `<E><S>`: an ellipsis that also ends its sentence.
    EllipsisSentence,
}

impl PunktTag {
    /// Whether a sentence ends here: `<S>`, `<A><S>` and `<E><S>`.
    pub const fn ends_sentence(self) -> bool {
        matches!(
            self,
            Self::Sentence | Self::AbbreviationSentence | Self::EllipsisSentence
        )
    }

    /// The tag as the paper writes it, without its brackets: `A`, `E`, `S`, `AS` or `ES`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Abbreviation => "A",
            Self::Ellipsis => "E",
            Self::Sentence => "S",
            Self::AbbreviationSentence => "AS",
            Self::EllipsisSentence => "ES",
        }
    }

    /// This tag with a sentence boundary added: `<A>` to `<A><S>`, `<E>` to `<E><S>`.
    const fn with_sentence(self) -> Self {
        match self {
            Self::Abbreviation => Self::AbbreviationSentence,
            Self::Ellipsis => Self::EllipsisSentence,
            other => other,
        }
    }
}

/// Which evidence gave a mark its final tag (LEX-PUNKT-TOKEN).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PunktReason {
    /// No heuristic spoke: the tag is the type stage's.
    TypeStage,
    /// The orthographic heuristic (the paper's Figure 3), from the first letter of the token
    /// after the full stop and how its type is written elsewhere.
    Orthographic,
    /// The token after the full stop is upper-case and a frequent sentence starter.
    Starter,
    /// The two types around the full stop are a collocation, and the second is no frequent
    /// sentence starter.
    Collocation,
    /// The rule for initials alone: the token after a single letter is upper-case and its type
    /// is never written lower-case.
    Initial,
}

impl PunktReason {
    /// The reason in one word: `type`, `orthographic`, `starter`, `collocation` or `initial`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TypeStage => "type",
            Self::Orthographic => "orthographic",
            Self::Starter => "starter",
            Self::Collocation => "collocation",
            Self::Initial => "initial",
        }
    }
}

/// One token-final full stop as Punkt's two stages tag it (LEX-PUNKT-TOKEN).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PunktMark {
    stop: usize,
    end: usize,
    first: PunktTag,
    tag: PunktTag,
    reason: PunktReason,
}

impl PunktMark {
    /// The byte at which the full stop stands, the first of them where it is an ellipsis.
    pub const fn stop(&self) -> usize {
        self.stop
    }

    /// The byte just past the token the full stop belongs to, with any closing marks after it:
    /// where the sentence ends, if one does.
    pub const fn end(&self) -> usize {
        self.end
    }

    /// The type stage's tag: `<A>` after a listed abbreviation, `<E>` for an ellipsis, `<S>`
    /// otherwise.
    pub const fn first(&self) -> PunktTag {
        self.first
    }

    /// The final tag.
    pub const fn tag(&self) -> PunktTag {
        self.tag
    }

    /// Which evidence gave the final tag.
    pub const fn reason(&self) -> PunktReason {
        self.reason
    }

    /// Whether a sentence ends here: what its final tag says, [`PunktTag::ends_sentence`].
    pub const fn ends_sentence(&self) -> bool {
        self.tag.ends_sentence()
    }
}

/// The first letter of a token, as the orthographic heuristic reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PunktCase {
    Upper,
    Lower,
    Neither,
}

/// What the orthographic heuristic says of the token after a full stop (the paper's Figure 3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PunktOrthographic {
    Boundary,
    NoBoundary,
    Undecided,
}

/// The paper's Figure 3 over the four facts it reads. An upper-case token speaks for a sentence
/// boundary where its type is written lower-case somewhere and never upper-case clearly inside a
/// sentence. A lower-case token speaks against one where its type is written upper-case somewhere,
/// or never lower-case after a sure sentence boundary. Anything else, and a first character with
/// no case, is undecided.
const fn punkt_orthographic(case: PunktCase, seen: u8) -> PunktOrthographic {
    match case {
        PunktCase::Upper if seen & SEEN_LOWER != 0 && seen & SEEN_UPPER_INSIDE == 0 => {
            PunktOrthographic::Boundary
        }
        PunktCase::Lower if seen & SEEN_UPPER != 0 || seen & SEEN_LOWER_AFTER == 0 => {
            PunktOrthographic::NoBoundary
        }
        _ => PunktOrthographic::Undecided,
    }
}

/// Whether four counts are a collocation (the paper's eq. 7): the second follows the first more
/// often than it follows a token at large, and the ratio reaches the threshold. `Ok(None)` where
/// the ratio's interval holds the threshold, so that neither is proved; `Ok(Some(None))` never.
/// Four counts that make no table are no collocation.
fn punkt_tie(
    pair: u64,
    first: u64,
    second: u64,
    tokens: u64,
    threshold: &Rational,
) -> Result<(Option<bool>, Option<LogLikelihood>), Error> {
    if first == 0
        || first >= tokens
        || pair > first
        || pair > second
        || second - pair > tokens - first
    {
        return Ok((Some(false), None));
    }
    let found = pair_likelihood(pair, first, second, tokens).map_err(|e| match e {
        Error::Overflow { .. } => punkt_token_overflow(),
        other => other,
    })?;
    if found.ordering() != Ordering::Greater {
        return Ok((Some(false), Some(found)));
    }
    Ok((found.reaches(threshold), Some(found)))
}

/// One token as the token stage reads it.
struct PunktToken {
    /// Its type, by the rule of [`PunktFold`]; `None` for a run with no letter or numeral: an
    /// ellipsis standing alone, with two full stops, or a terminator standing alone, with none.
    word: Option<String>,
    /// The full stops directly after its core.
    stops: usize,
    /// Of its first letter or numeral. A number has none, whatever its numerals.
    case: PunktCase,
    /// Its core is one character as written, a letter and no numeral: a single letter, whatever
    /// its lower case is (`İ` has one of two characters).
    single: bool,
    /// Another terminator stands after the core and its full stops.
    other: bool,
    /// The byte of its first full stop, where it has one.
    stop: usize,
    /// The byte just past it.
    end: usize,
}

/// A text's tokens in order, each a run of characters that are not spaces, with what the token
/// stage reads of it. A run with no letter or numeral is an ellipsis standing alone where it
/// holds two full stops in a row, a terminator standing alone where it holds any terminator
/// otherwise, and is left out where it holds none.
fn punkt_tokens<'a>(
    text: &'a str,
    stop: char,
    terminators: &'a [char],
) -> impl Iterator<Item = PunktToken> + 'a {
    let mut rest = text;
    let mut at = 0;
    std::iter::from_fn(move || loop {
        let trimmed = rest.trim_start_matches(char::is_whitespace);
        at += rest.len() - trimmed.len();
        if trimmed.is_empty() {
            return None;
        }
        let len = trimmed.find(char::is_whitespace).unwrap_or(trimmed.len());
        let (token, after) = trimmed.split_at(len);
        let start = at;
        at += len;
        rest = after;
        let Some((first, c)) = token.char_indices().find(|(_, c)| c.is_alphanumeric()) else {
            let mut run = 0;
            let found = token.char_indices().find_map(|(i, c)| {
                run = if c == stop { run + 1 } else { 0 };
                (run == 2).then(|| i - stop.len_utf8())
            });
            match found {
                Some(i) => {
                    return Some(PunktToken {
                        word: None,
                        stops: 2,
                        case: PunktCase::Neither,
                        single: false,
                        other: false,
                        stop: start + i,
                        end: at,
                    })
                }
                // A question mark set apart by a space, a full stop on its own: no token and no
                // full stop of a type, but a terminator, and what follows it is in doubt.
                None if token.chars().any(|c| terminators.contains(&c)) => {
                    return Some(PunktToken {
                        word: None,
                        stops: 0,
                        case: PunktCase::Neither,
                        single: false,
                        other: true,
                        stop: start,
                        end: at,
                    })
                }
                None => continue,
            }
        };
        let (last, end) = token
            .char_indices()
            .rev()
            .find(|(_, c)| c.is_alphanumeric())
            .expect("a token with a letter or numeral has a last one");
        let core_end = last + end.len_utf8();
        let word = lower(&token[first..core_end]);
        // A number has no case: some numerals are letters too, and cased (`Ⅷ`, `ⅷ`).
        let case = if punkt_is_number(&word) {
            PunktCase::Neither
        } else if c.is_uppercase() {
            PunktCase::Upper
        } else if c.is_lowercase() {
            PunktCase::Lower
        } else {
            PunktCase::Neither
        };
        let stops = token[core_end..].chars().take_while(|c| *c == stop).count();
        let tail = &token[core_end + stops * stop.len_utf8()..];
        return Some(PunktToken {
            word: Some(word),
            stops,
            case,
            // A numeral that is a letter too (`Ⅷ`, `〇`) is a number.
            single: first == last && c.is_alphabetic() && !c.is_numeric(),
            other: tail.chars().any(|c| terminators.contains(&c)),
            stop: start + core_end,
            end: at,
        });
    })
}

/// What a token with a final full stop is, for the counts and for the classes of the paper's §4.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PunktKind {
    Ellipsis,
    Initial,
    Number,
    Abbreviation,
    Word,
}

fn punkt_is_number(word: &str) -> bool {
    word.chars().all(char::is_numeric)
}

/// A token with two or more full stops is an ellipsis, with a type or standing alone. A
/// terminator standing alone has no full stop of a type, and is never asked.
fn punkt_kind(token: &PunktToken, abbreviations: &BTreeSet<String>) -> PunktKind {
    match &token.word {
        Some(word) if token.stops < 2 => {
            if token.single {
                PunktKind::Initial
            } else if punkt_is_number(word) {
                PunktKind::Number
            } else if abbreviations.contains(word) {
                PunktKind::Abbreviation
            } else {
                PunktKind::Word
            }
        }
        _ => PunktKind::Ellipsis,
    }
}

/// Where a token stands, by the token before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PunktBefore {
    /// After a token with no terminator: clearly inside a sentence.
    Inside,
    /// After a sure sentence boundary.
    Sure,
    /// After anything else, or first in its text: left out of the orthographic counts.
    Doubt,
}

/// A type's counts: its tokens, those of them directly after a sure sentence boundary, and the
/// four facts of the orthographic heuristic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PunktSeen {
    count: u64,
    after: u64,
    seen: u8,
}

/// The settings a fold and its context share.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PunktSettings {
    stop: char,
    terminators: Vec<char>,
    abbreviations: BTreeSet<String>,
    collocation: Rational,
    starter: Rational,
    ordinals: bool,
}

/// The counts of Punkt's token stage (LEX-PUNKT-TOKEN; Kiss & Strunk 2006, §2.2 and §4), folded
/// over texts: what a text says of how its types are written, which of them start its sentences,
/// and which follow a single letter or a number.
///
/// The type stage ([`PunktFold`]) says which types are abbreviations. That is not yet where the
/// sentences end: an abbreviation may end a sentence too, and a single letter or a number with a
/// full stop may be an initial or an ordinal, which no count of the type alone can tell. The
/// token stage decides each full stop from the token after it, by three heuristics whose
/// evidence this fold counts in one pass over the texts. [`result`](Self::result) decides the
/// evidence, and [`PunktContext::marks`] then tags every full stop of a text.
///
/// **Tokens and types** are the type stage's: a token is a run of characters that are not
/// spaces, its core runs from its first letter or numeral to its last, and its type is the core
/// lower-cased. A core followed directly by one full stop has a final full stop; by two or more,
/// it is an ellipsis, a token of no type. Two or more full stops in a row with no letter or
/// numeral beside them are an ellipsis standing alone: no token, so the number of tokens `N` is
/// the type stage's, but it is tagged as one, and it stands between the tokens around it: no
/// pair is counted across it. Any other run with no letter or numeral that holds a terminator (a
/// question mark set apart by a space, a full stop on its own) is a terminator standing alone:
/// no token either, and not tagged, since it is the full stop of no type; it too stands between
/// the tokens around it. A run with neither (a dash) is nothing at all.
///
/// **A number** is a type of numerals only, and every number is counted as one type in a pair and
/// among the starters (the paper's footnote 7). A number has no case, whatever its numerals: some
/// are letters too, and cased (`Ⅷ`, `ⅷ`). A single numeral is a number, never a single letter.
/// **A single letter** is a token whose core is one letter as written, whatever its lower case
/// is: `İ` is one, though its type has two characters.
///
/// **A sure sentence boundary** is a single full stop after a type that is no abbreviation, no
/// single letter and no number, with no other terminator after it. A token after a token with
/// no terminator at all is **clearly inside a sentence**. A token after anything else (an
/// abbreviation, an ellipsis, a single letter or a number with a full stop, a question mark, a
/// terminator standing alone) and the first token of a text are **in doubt**, and left out of
/// the orthographic counts: so a caller who knows where a heading or a paragraph ends adds each
/// as a text of its own.
///
/// **What is counted**, for each type: its tokens `C(w)`; those directly after a sure sentence
/// boundary `C(<S>, w)`; and four facts, whether it is ever written with an upper-case first
/// letter, ever with a lower-case one, ever upper-case clearly inside a sentence, and ever
/// lower-case after a sure sentence boundary. For each single letter and for the number type,
/// how often each type follows it, `C(w1, w2)`, wherever the two meet: the paper states its test
/// of a pair over `C(w1)`, `C(w2)` and `N`, which count every token of a type, and only a pair
/// counted the same way makes the four numbers one table. `C(<S>)` is the tokens directly after
/// a sure sentence boundary. The paper leaves these readings open, with what an ellipsis is and
/// what follows a question mark; they are the crate's, and its marks are theirs.
///
/// The fold's memory grows with the distinct types that are not numbers, as the type stage's
/// does, and with the distinct pairs: on prose about a third as many as the types.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::{PunktContextFold, PunktReason, PunktTag, Splitter};
///
/// let splitter = Splitter::read(
///     "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n\
///      list-markers\napostrophes '\njoiners . ,",
/// )?;
/// let text = "We wrote to Acme Inc. about the bill. The reply came from Acme Inc. The bill was paid.";
/// let mut fold = PunktContextFold::new(&splitter, &["inc"])?;
/// fold.add(text)?;
/// let marks = fold.result()?.marks(text);
/// let tags: Vec<&str> = marks.iter().map(|m| m.tag().as_str()).collect();
/// // "the" is written lower-case in the text and never upper-case inside a sentence, so "The"
/// // after "Inc." is evidence of a new sentence; "about" after it is evidence of none.
/// assert_eq!(tags, ["A", "S", "AS", "S"]);
/// assert_eq!(marks[2].reason(), PunktReason::Orthographic);
/// assert_eq!(marks[2].first(), PunktTag::Abbreviation);
/// // A sentence ends just past each mark that says so.
/// let ends: Vec<usize> = marks.iter().filter(|m| m.ends_sentence()).map(|m| m.end()).collect();
/// assert_eq!(&text[..ends[0]], "We wrote to Acme Inc. about the bill.");
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PunktContextFold {
    settings: PunktSettings,
    tokens: u64,
    sure: u64,
    /// Every type that is not a number.
    types: BTreeMap<String, PunktSeen>,
    /// The one type every number is.
    number: PunktSeen,
    /// By a single letter or the number type: how often each type follows it.
    pairs: BTreeMap<String, BTreeMap<String, u64>>,
}

impl PunktContextFold {
    /// A fold with nothing counted, the paper's thresholds (7.88 for a collocation, the 99.5%
    /// point of χ² with one degree of freedom; 30 for a frequent sentence starter), numbers
    /// treated as possible ordinals, the splitter's first terminator as the full stop and its
    /// terminators as the marks after which a sentence start is in doubt. `abbreviations` is the
    /// list the type stage learnt ([`PunktTypes::abbreviations`]), one delivered, or both: each
    /// written as the type stage writes a type, lower-cased and without its final full stop.
    /// Every type the type stage counts is taken, so its learnt list is never refused.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] where an abbreviation is empty, holds a space, is not
    /// lower-cased, or ends with the full stop: what [`PunktFold::add_counts`] refuses of a
    /// type, in the same words.
    pub fn new<S: AsRef<str>>(splitter: &Splitter, abbreviations: &[S]) -> Result<Self, Error> {
        Self::with(
            splitter,
            abbreviations,
            Rational::new(788, 100).expect("788/100"),
            Rational::new(30, 1).expect("30"),
            true,
        )
    }

    /// A fold with other thresholds for a collocation and for a frequent sentence starter, each
    /// any exact number, and with numbers treated as possible ordinals or not: the paper ran
    /// every corpus both ways, and a language that does not write `12.` for "twelfth" loses
    /// little by leaving it on (its §6.4.1). That setting changes the marks alone: the counts are
    /// the same either way, and what follows a number with a full stop is in doubt in both.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new).
    pub fn with<S: AsRef<str>>(
        splitter: &Splitter,
        abbreviations: &[S],
        collocation: Rational,
        starter: Rational,
        ordinals: bool,
    ) -> Result<Self, Error> {
        let stop = splitter.terminators[0];
        let mut held = BTreeSet::new();
        for word in abbreviations {
            let word = word.as_ref();
            // Whatever the type stage takes as a type, and nothing else: its learnt list is
            // taken whole.
            punkt_written(OP_PUNKT_TOKEN, "abbreviation", word, stop)?;
            held.insert(word.to_string());
        }
        Ok(Self {
            settings: PunktSettings {
                stop,
                terminators: splitter.sorted_terminators.clone(),
                abbreviations: held,
                collocation,
                starter,
                ordinals,
            },
            tokens: 0,
            sure: 0,
            types: BTreeMap::new(),
            number: PunktSeen::default(),
            pairs: BTreeMap::new(),
        })
    }

    /// Count a text. Refused with [`Error::Overflow`] where a count would leave `u64`, and then
    /// nothing is counted.
    pub fn add(&mut self, text: &str) -> Result<(), Error> {
        let (stop, terminators) = (self.settings.stop, self.settings.terminators.clone());
        // No count passes the tokens', so only that one can overflow. A text has no more tokens
        // than bytes, so only a fold that close to the end counts the text twice.
        let bytes = u64::try_from(text.len()).unwrap_or(u64::MAX);
        if self.tokens.checked_add(bytes).is_none() {
            let n = punkt_tokens(text, stop, &terminators)
                .filter(|t| t.word.is_some())
                .count();
            let n = u64::try_from(n).map_err(|_| punkt_token_overflow())?;
            self.tokens
                .checked_add(n)
                .ok_or_else(punkt_token_overflow)?;
        }
        let mut before = PunktBefore::Doubt;
        // The token before, where it is of a single letter's type or a number's.
        let mut previous: Option<String> = None;
        for token in punkt_tokens(text, stop, &terminators) {
            let kind = punkt_kind(&token, &self.settings.abbreviations);
            let Some(word) = token.word else {
                // An ellipsis or a terminator standing alone: no token, and what follows it is in
                // doubt.
                before = PunktBefore::Doubt;
                previous = None;
                continue;
            };
            self.tokens += 1;
            if before == PunktBefore::Sure {
                self.sure += 1;
            }
            let number = punkt_is_number(&word);
            let mut follows = None;
            if token.stops < 2 {
                let entry = if number {
                    &mut self.number
                } else if let Some(entry) = self.types.get_mut(&word) {
                    entry
                } else {
                    self.types.entry(word.clone()).or_default()
                };
                entry.count += 1;
                if before == PunktBefore::Sure {
                    entry.after += 1;
                }
                entry.seen |= match (token.case, before) {
                    (PunktCase::Upper, PunktBefore::Inside) => SEEN_UPPER | SEEN_UPPER_INSIDE,
                    (PunktCase::Upper, _) => SEEN_UPPER,
                    (PunktCase::Lower, PunktBefore::Sure) => SEEN_LOWER | SEEN_LOWER_AFTER,
                    (PunktCase::Lower, _) => SEEN_LOWER,
                    (PunktCase::Neither, _) => 0,
                };
                let folded = if number { PUNKT_NUMBER } else { word.as_str() };
                if let Some(first) = previous.take() {
                    let seconds = self.pairs.entry(first).or_default();
                    if let Some(count) = seconds.get_mut(folded) {
                        *count += 1;
                    } else {
                        seconds.insert(folded.to_string(), 1);
                    }
                }
                if number || kind == PunktKind::Initial {
                    follows = Some(folded.to_string());
                }
            }
            previous = follows;
            before = match (token.stops, kind) {
                (0, _) if !token.other => PunktBefore::Inside,
                (1, PunktKind::Word) if !token.other => PunktBefore::Sure,
                _ => PunktBefore::Doubt,
            };
        }
        Ok(())
    }

    /// Merge another fold into this one: the fold of both's texts. Refused with
    /// [`Error::OutsideDomain`] where the two differ in their full stop, terminators,
    /// abbreviations, thresholds or treatment of numbers, and with [`Error::Overflow`] where a
    /// count would leave `u64`; then this one is unchanged.
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if self.settings != other.settings {
            return Err(refuse(
                OP_PUNKT_TOKEN,
                "the two folds differ in their full stop, terminators, abbreviations, thresholds or \
                 treatment of numbers",
            ));
        }
        let tokens = self
            .tokens
            .checked_add(other.tokens)
            .ok_or_else(punkt_token_overflow)?;
        // No count passes the tokens', which did not overflow.
        let add = |mine: &mut PunktSeen, theirs: &PunktSeen| {
            mine.count += theirs.count;
            mine.after += theirs.after;
            mine.seen |= theirs.seen;
        };
        for (word, theirs) in &other.types {
            if let Some(mine) = self.types.get_mut(word) {
                add(mine, theirs);
            } else {
                self.types.insert(word.clone(), *theirs);
            }
        }
        add(&mut self.number, &other.number);
        for (first, seconds) in &other.pairs {
            let mine = self.pairs.entry(first.clone()).or_default();
            for (second, count) in seconds {
                *mine.entry(second.clone()).or_insert(0) += count;
            }
        }
        self.sure += other.sure;
        self.tokens = tokens;
        Ok(())
    }

    /// The tokens counted so far: `N`, as the type stage counts them.
    pub const fn tokens(&self) -> u64 {
        self.tokens
    }

    /// The tokens counted directly after a sure sentence boundary: `C(<S>)`.
    pub const fn sure(&self) -> u64 {
        self.sure
    }

    /// The distinct types held so far that are not numbers: what the fold's memory grows with.
    pub fn distinct(&self) -> usize {
        self.types.len()
    }

    /// The distinct pairs held so far, each a single letter or a number and a type after it.
    pub fn pairs(&self) -> usize {
        self.pairs.values().map(BTreeMap::len).sum()
    }

    /// How often a type was counted, and how often directly after a sure sentence boundary:
    /// `C(w)` and `C(<S>, w)`. A number's are those of every number together. `(0, 0)` for a
    /// type never counted.
    pub fn counts(&self, word: &str) -> (u64, u64) {
        let seen = self.seen(word);
        (seen.count, seen.after)
    }

    fn seen(&self, word: &str) -> PunktSeen {
        if !word.is_empty() && punkt_is_number(word) || word == PUNKT_NUMBER {
            self.number
        } else {
            self.types.get(word).copied().unwrap_or_default()
        }
    }

    /// The evidence decided: every type's four facts, the frequent sentence starters and the
    /// collocations, each with its ratio.
    ///
    /// # Errors
    ///
    /// [`Error::Overflow`] where a ratio's fractions leave `i128`: never while the tokens are
    /// below `2^63`.
    pub fn result(&self) -> Result<PunktContext, Error> {
        let mut undecided = 0;
        let mut decide = |pair, first, second, threshold: &Rational| {
            let (reached, found) = punkt_tie(pair, first, second, self.tokens, threshold)?;
            if reached.is_none() {
                undecided += 1;
            }
            Ok::<_, Error>(match (reached, found) {
                (Some(true), Some(found)) => Some(found),
                _ => None,
            })
        };
        let mut facts = BTreeMap::new();
        let mut starters = Vec::new();
        let typed = self.types.iter().map(|(word, seen)| (word.as_str(), seen));
        for (word, seen) in typed.chain([(PUNKT_NUMBER, &self.number)]) {
            let mut bits = seen.seen;
            if seen.after > 0 {
                if let Some(found) =
                    decide(seen.after, self.sure, seen.count, &self.settings.starter)?
                {
                    bits |= SEEN_STARTER;
                    starters.push((word.to_string(), found));
                }
            }
            if seen.count > 0 {
                facts.insert(word.to_string(), bits);
            }
        }
        let mut collocations = Vec::new();
        for (first, seconds) in &self.pairs {
            let first_count = self.seen(first).count;
            for (second, pair) in seconds {
                let second_count = self.seen(second).count;
                if let Some(found) =
                    decide(*pair, first_count, second_count, &self.settings.collocation)?
                {
                    collocations.push((first.clone(), second.clone(), found));
                }
            }
        }
        // The number type was decided last and sorts first: put the starters in order. The
        // collocations are in order already, as the pairs are held.
        starters.sort_by(|a, b| a.0.cmp(&b.0));
        Ok(PunktContext {
            settings: self.settings.clone(),
            tokens: self.tokens,
            sure: self.sure,
            facts,
            starters,
            collocations,
            undecided,
        })
    }
}

/// What a text's own counts say of its full stops (LEX-PUNKT-TOKEN): the result of a
/// [`PunktContextFold`], and what tags a text's full stops with [`marks`](Self::marks).
///
/// # The three heuristics
///
/// - **Orthographic** (the paper's Figure 3), for the token after a full stop. Upper-case first
///   letter: a sentence boundary if its type is written lower-case somewhere and never upper-case
///   clearly inside a sentence; else undecided. Lower-case first letter: no sentence boundary if
///   its type is written upper-case somewhere, or never lower-case after a sure sentence
///   boundary; else undecided. A first character with no case: undecided.
/// - **Collocation**: the two types around the full stop, by Dunning's log-likelihood ratio
///   ([`pair_likelihood`]) of `C(w1, w2)`, `C(w1)`, `C(w2)` and `N`: a collocation where the ratio
///   reaches the threshold and the second follows the first more often than it follows a token
///   at large (the paper's eq. 7).
/// - **Frequent sentence starter**: a type tied in the same way to a sure sentence boundary
///   before it, by `C(<S>, w)`, `C(<S>)`, `C(w)` and `N`, at the higher threshold.
///
/// # The marks
///
/// Every token-final full stop is first tagged as the type stage has it: `<A>` after a listed
/// abbreviation, `<E>` for an ellipsis, `<S>` otherwise. The token after it may then change it:
///
/// - **An abbreviation longer than one letter, or an ellipsis**, becomes `<A><S>` or `<E><S>`
///   where the orthographic heuristic says a sentence boundary, or the next token is upper-case
///   and a frequent sentence starter.
/// - **A single letter**, a possible initial whatever the type stage said of it, is `<A>` where
///   it and the next type are a collocation and the next is no frequent sentence starter; or the
///   orthographic heuristic says no sentence boundary; or the next token is upper-case and its
///   type is never written lower-case, a name. It is never made a sentence boundary.
/// - **A number**, a possible ordinal, is `<A>` by the first two of those, the number type
///   standing for it. With the treatment of numbers off it is a word like any other.
/// - **Any other token** keeps `<S>`, and so does every full stop with no token after it.
/// - **An ellipsis standing alone** is what follows the full stop before it, and has no first
///   letter: that full stop keeps the type stage's tag, and the token after the ellipsis decides
///   the ellipsis alone.
/// - **A terminator standing alone** is what follows the full stop before it in the same way,
///   and that full stop keeps the type stage's tag. It gets no mark itself, a full stop on its
///   own included: Punkt's evidence is of the type a full stop ends, and it ends none.
///
/// A ratio whose interval holds its threshold proves neither answer; it is counted as not
/// reached, and [`undecided`](Self::undecided) says how many were. Where that is 0, every mark is
/// the one the counts give.
#[derive(Clone, Debug, PartialEq)]
pub struct PunktContext {
    settings: PunktSettings,
    tokens: u64,
    sure: u64,
    /// Every counted type's four facts and whether it is a starter.
    facts: BTreeMap<String, u8>,
    starters: Vec<(String, LogLikelihood)>,
    /// In order of the pair, so a pair is looked up by halving.
    collocations: Vec<(String, String, LogLikelihood)>,
    undecided: usize,
}

impl PunktContext {
    /// The tokens counted: `N`.
    pub const fn tokens(&self) -> u64 {
        self.tokens
    }

    /// The tokens counted directly after a sure sentence boundary: `C(<S>)`.
    pub const fn sure(&self) -> u64 {
        self.sure
    }

    /// The abbreviations it was given, in order.
    pub fn abbreviations(&self) -> Vec<String> {
        self.settings.abbreviations.iter().cloned().collect()
    }

    /// The thresholds a collocation's ratio and a frequent sentence starter's must reach.
    pub const fn thresholds(&self) -> (Rational, Rational) {
        (self.settings.collocation, self.settings.starter)
    }

    /// Whether a number with a full stop is treated as a possible ordinal.
    pub const fn ordinals(&self) -> bool {
        self.settings.ordinals
    }

    /// The frequent sentence starters, in order, each with its ratio: its counts are
    /// `C(<S>, w)` of `C(<S>)` against `C(w) − C(<S>, w)` of `N − C(<S>)`. Every number is the
    /// one type `##number##`.
    pub fn starters(&self) -> &[(String, LogLikelihood)] {
        &self.starters
    }

    /// The collocations, in order, each a single letter or `##number##`, the type after it, and
    /// their ratio: its counts are `C(w1, w2)` of `C(w1)` against `C(w2) − C(w1, w2)` of
    /// `N − C(w1)`.
    pub fn collocations(&self) -> &[(String, String, LogLikelihood)] {
        &self.collocations
    }

    /// How many ratios held their threshold inside their interval, so that neither answer was
    /// proved and the tie was not taken.
    pub const fn undecided(&self) -> usize {
        self.undecided
    }

    /// The four facts the orthographic heuristic reads of a type, in this order: written with an
    /// upper-case first letter somewhere; with a lower-case one somewhere; upper-case clearly
    /// inside a sentence; lower-case after a sure sentence boundary. `None` for a type never
    /// counted. A number has no case, so none of the four is ever true of one.
    pub fn written(&self, word: &str) -> Option<[bool; 4]> {
        let bits = self.bits(word)?;
        Some([
            bits & SEEN_UPPER != 0,
            bits & SEEN_LOWER != 0,
            bits & SEEN_UPPER_INSIDE != 0,
            bits & SEEN_LOWER_AFTER != 0,
        ])
    }

    /// Whether a type is a frequent sentence starter. Every number is the one type `##number##`.
    pub fn is_starter(&self, word: &str) -> bool {
        self.bits(word).is_some_and(|bits| bits & SEEN_STARTER != 0)
    }

    /// A type's four facts and whether it is a starter; every number's are the number type's.
    fn bits(&self, word: &str) -> Option<u8> {
        let folded = if !word.is_empty() && punkt_is_number(word) {
            PUNKT_NUMBER
        } else {
            word
        };
        self.facts.get(folded).copied()
    }

    fn is_collocation(&self, first: &str, second: &str) -> bool {
        self.collocations
            .binary_search_by(|(a, b, _)| (a.as_str(), b.as_str()).cmp(&(first, second)))
            .is_ok()
    }

    /// One mark for every token-final full stop of a text, in order, by the rules above. The
    /// text need not be one that was counted: a type never counted is written in no way.
    pub fn marks(&self, text: &str) -> Vec<PunktMark> {
        let settings = &self.settings;
        let mut marks: Vec<PunktMark> = Vec::new();
        // The mark that waits for the next token, with its kind and its type as a pair holds it.
        let mut waiting: Option<(usize, PunktKind, String)> = None;
        for token in punkt_tokens(text, settings.stop, &settings.terminators) {
            let mut kind = punkt_kind(&token, &settings.abbreviations);
            // What follows a full stop decides it. An ellipsis or a terminator standing alone has
            // no type and no first letter: it is evidence of nothing, and the full stop before it
            // keeps its tag.
            if let (Some((at, kind, first)), Some(word)) = (waiting.take(), &token.word) {
                let folded = if punkt_is_number(word) {
                    PUNKT_NUMBER
                } else {
                    word.as_str()
                };
                let bits = self.facts.get(folded).copied().unwrap_or(0);
                if let Some((tag, reason)) =
                    self.decide(kind, &first, marks[at].first, folded, token.case, bits)
                {
                    marks[at].tag = tag;
                    marks[at].reason = reason;
                }
            }
            if token.stops == 0 {
                continue;
            }
            if kind == PunktKind::Number && !settings.ordinals {
                let listed = token
                    .word
                    .as_ref()
                    .is_some_and(|w| settings.abbreviations.contains(w));
                kind = if listed {
                    PunktKind::Abbreviation
                } else {
                    PunktKind::Word
                };
            }
            let word = token.word.as_deref().unwrap_or("");
            let first = match kind {
                PunktKind::Ellipsis => PunktTag::Ellipsis,
                PunktKind::Word => PunktTag::Sentence,
                PunktKind::Abbreviation => PunktTag::Abbreviation,
                PunktKind::Initial | PunktKind::Number => {
                    if settings.abbreviations.contains(word) {
                        PunktTag::Abbreviation
                    } else {
                        PunktTag::Sentence
                    }
                }
            };
            if kind != PunktKind::Word {
                let folded = if kind == PunktKind::Number {
                    PUNKT_NUMBER
                } else {
                    word
                };
                waiting = Some((marks.len(), kind, folded.to_string()));
            }
            marks.push(PunktMark {
                stop: token.stop,
                end: token.end,
                first,
                tag: first,
                reason: PunktReason::TypeStage,
            });
        }
        marks
    }

    /// What the token after a full stop makes of it, if anything: the paper's §4.2 and §4.3.
    fn decide(
        &self,
        kind: PunktKind,
        own: &str,
        first: PunktTag,
        next: &str,
        case: PunktCase,
        bits: u8,
    ) -> Option<(PunktTag, PunktReason)> {
        let orthographic = punkt_orthographic(case, bits);
        let starts = bits & SEEN_STARTER != 0;
        match kind {
            PunktKind::Ellipsis | PunktKind::Abbreviation => {
                if orthographic == PunktOrthographic::Boundary {
                    Some((first.with_sentence(), PunktReason::Orthographic))
                } else if case == PunktCase::Upper && starts {
                    Some((first.with_sentence(), PunktReason::Starter))
                } else {
                    None
                }
            }
            PunktKind::Initial | PunktKind::Number => {
                if !starts && self.is_collocation(own, next) {
                    Some((PunktTag::Abbreviation, PunktReason::Collocation))
                } else if orthographic == PunktOrthographic::NoBoundary {
                    Some((PunktTag::Abbreviation, PunktReason::Orthographic))
                } else if kind == PunktKind::Initial
                    && case == PunktCase::Upper
                    && bits & SEEN_LOWER == 0
                {
                    Some((PunktTag::Abbreviation, PunktReason::Initial))
                } else {
                    None
                }
            }
            PunktKind::Word => None,
        }
    }
}

/// Punkt's two stages over one text (LEX-PUNKT-TOKEN): the abbreviations by [`punkt_types`], the
/// evidence by a [`PunktContextFold`] with the paper's values, and every full stop of the text
/// tagged.
///
/// It returns the marks alone. A tie whose ratio's interval held its threshold was not taken, and
/// this call does not say how many were: a caller who must know that every mark is the one the
/// counts give builds the fold and reads [`PunktContext::undecided`].
///
/// # Errors
///
/// As [`punkt_types`] and [`PunktContextFold::result`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::{punkt_marks, Splitter};
///
/// let splitter = Splitter::read(
///     "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n\
///      list-markers\napostrophes '\njoiners . ,",
/// )?;
/// let text = "It was 5 p.m. there. At 6 p.m. we left. By 7 p.m. it was dark there. The end";
/// let tags: Vec<&str> = punkt_marks(&splitter, text)?.iter().map(|m| m.tag().as_str()).collect();
/// // `p.m` is learnt as an abbreviation; a lower-case word after it is no new sentence.
/// assert_eq!(tags, ["A", "S", "A", "S", "A", "S"]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn punkt_marks(splitter: &Splitter, text: &str) -> Result<Vec<PunktMark>, Error> {
    let learnt = punkt_types(splitter, text)?.abbreviations();
    let mut fold = PunktContextFold::new(splitter, &learnt)?;
    fold.add(text)?;
    Ok(fold.result()?.marks(text))
}

// ---------------------------------------------------------------------------------------------
// LEX-FOLD-BYTES
// ---------------------------------------------------------------------------------------------

/// The one character a field's value is.
fn punkt_one(value: &str) -> Option<char> {
    let mut cs = value.chars();
    match (cs.next(), cs.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

/// The characters a field lists, joined by spaces, where a [`Splitter`] takes exactly them as its
/// terminators: the splitter's own reading decides, so no second wording of its rule is kept.
fn punkt_terminators(f: &Fields, name: &str, value: &str) -> Result<Vec<char>, Error> {
    let listed: Option<Vec<char>> = value.split(' ').map(punkt_one).collect();
    let text = format!(
        "splitter\nterminators {value}\nclosers\nopeners\nabbreviations\ninitials no\n\
         list-markers\napostrophes\njoiners\n"
    );
    match (listed, Splitter::read(&text)) {
        (Some(listed), Ok(splitter)) if splitter.terminators == listed => Ok(listed),
        _ => Err(f.unread(format!(
            "`{name}` is not what a splitter takes as its terminators: {value:?}"
        ))),
    }
}

/// A type's counts as a field writes them, `<count> SP <after> SP <seen>`, where a fold could
/// hold them: no more tokens after a sure boundary than tokens, the four facts and no other, an
/// upper-case inside a sentence only where upper-case was seen, a lower-case after a sure
/// boundary only where lower-case was seen and a token stood after one, and no fact of a type
/// never counted.
fn punkt_seen_read(count: &str, after: &str, seen: &str) -> Option<PunktSeen> {
    let s = PunktSeen {
        count: count.parse().ok()?,
        after: after.parse().ok()?,
        seen: seen.parse().ok()?,
    };
    let has = |bit: u8| s.seen & bit != 0;
    let kept = s.after <= s.count
        && s.seen < SEEN_STARTER
        && (!has(SEEN_UPPER_INSIDE) || has(SEEN_UPPER))
        && (!has(SEEN_LOWER_AFTER) || (has(SEEN_LOWER) && s.after >= 1))
        && (s.count > 0 || s.seen == 0);
    kept.then_some(s)
}

impl PunktFold {
    /// The fold as ledger fields (LEX-FOLD-BYTES), each `<name> SP <byte length> LF <value> LF`,
    /// in this order: `record punkt-fold`; `stop`, the full stop; `alternative` and `threshold`,
    /// each an exact number `p` or `p/q` in lowest terms; `tokens`; `periods`, the tokens with
    /// one final full stop; and one `type` for each type held, ascending by its word, as
    /// `<with a full stop> SP <without> SP <word>`. Two folds are equal exactly when their bytes
    /// are, so a fold begun in one place is written, carried and gone on with in another:
    /// [`PunktFold::read`] reads the bytes back.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::lex::{PunktFold, Splitter};
    ///
    /// let splitter = Splitter::read(
    ///     "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n\
    ///      list-markers\napostrophes '\njoiners . ,",
    /// )?;
    /// let mut whole = PunktFold::new(&splitter);
    /// whole.add("Dr. Lee met Dr. Kay.")?;
    /// whole.add("It rained.")?;
    /// // Begun here, written, read elsewhere and gone on with: the same fold.
    /// let mut begun = PunktFold::new(&splitter);
    /// begun.add("Dr. Lee met Dr. Kay.")?;
    /// let bytes = begun.bytes();
    /// assert!(bytes.starts_with(b"record 10\npunkt-fold\nstop 1\n.\n"));
    /// let mut carried = PunktFold::read(&bytes)?;
    /// carried.add("It rained.")?;
    /// assert_eq!(carried, whole);
    /// assert_eq!(carried.digest(), whole.digest());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "punkt-fold");
        out.extend(field("stop", &self.stop.to_string()));
        out.extend(field("alternative", &self.alternative.to_string()));
        out.extend(field("threshold", &self.threshold.to_string()));
        out.extend(field("tokens", &self.tokens.to_string()));
        out.extend(field("periods", &self.periods.to_string()));
        for (word, (with, without)) in &self.types {
            out.extend(field("type", &format!("{with} {without} {word}")));
        }
        out
    }

    /// The SHA-256 of [`PunktFold::bytes`], in lowercase hex: the fold's name in a record.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::lex::{PunktFold, Splitter};
    ///
    /// let splitter = Splitter::read(
    ///     "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n\
    ///      list-markers\napostrophes '\njoiners . ,",
    /// )?;
    /// let fold = PunktFold::new(&splitter);
    /// assert_eq!(fold.bytes().len(), 91);
    /// assert_eq!(
    ///     fold.digest(),
    ///     "c86650f7735dd3719c1e7f5db426ca48e60f3386aecaa60cd3ef7f2a4a11694d"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A fold read back from [`PunktFold::bytes`]: the same fold, which writes the same bytes
    /// and goes on counting. It reads the bytes alone and trusts none of them: the fields in
    /// their order, each one's place, its numbers and what it must keep by itself; then what a
    /// fold's own counting keeps across them; and last that the fold read writes back to exactly
    /// these bytes.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`], naming the first field that does not read: bytes that are not
    /// ledger fields; a field missing, out of place or past the end; a number that does not
    /// read; a full stop that is not one character a [`Splitter`] takes as a terminator; an
    /// alternative not between 0 and 1; a type that is empty, holds a space, is not lower-cased
    /// or holds nothing but the full stop, out of order or twice; `periods` that is not the sum of the types' tokens
    /// with a full stop; `tokens` below the sum of the types' tokens; and bytes that are not the
    /// one canonical spelling. A type that ends in the full stop is read: [`PunktFold::add`]
    /// makes one where a letter's lower case ends in it, though [`PunktFold::add_counts`]
    /// refuses to be given one.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::lex::PunktFold;
    ///
    /// let bytes = b"record 10\npunkt-fold\nstop 1\n.\nalternative 6\n99/100\nthreshold 4\n3/10\n\
    ///               tokens 1\n2\nperiods 1\n1\ntype 6\n1 0 dr\n";
    /// let fold = PunktFold::read(bytes)?;
    /// assert_eq!((fold.tokens(), fold.distinct()), (2, 1));
    /// assert_eq!(fold.bytes(), bytes);
    /// // One token cannot hold two: refused, and nothing is built.
    /// let forged = b"record 10\npunkt-fold\nstop 1\n.\nalternative 6\n99/100\nthreshold 4\n3/10\n\
    ///                tokens 1\n1\nperiods 1\n1\ntype 5\n1 1 a\n";
    /// assert!(PunktFold::read(forged).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, OP_PUNKT_BYTES)?;
        f.header("punkt-fold")?;
        let stop = f.take("stop")?;
        // One character, before a splitter is asked: a long list is never handed to it.
        if punkt_one(&stop).is_none() {
            return Err(f.unread(format!("`stop` is not one character: {stop:?}")));
        }
        let stop = match punkt_terminators(&f, "stop", &stop)?.as_slice() {
            [c] => *c,
            _ => return Err(f.unread(format!("`stop` is not one character: {stop:?}"))),
        };
        let alternative = f.rational("alternative")?;
        let threshold = f.rational("threshold")?;
        let tokens: u64 = f.number("tokens")?;
        let periods: u64 = f.number("periods")?;
        let mut types: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        let (mut with_period, mut counted) = (0u128, 0u128);
        while let Some(value) = f.maybe("type") {
            let parts: Vec<&str> = value.splitn(3, ' ').collect();
            let read = match parts.as_slice() {
                [with, without, word] => with
                    .parse::<u64>()
                    .ok()
                    .zip(without.parse::<u64>().ok())
                    .map(|(with, without)| (with, without, *word)),
                _ => None,
            };
            let Some((with, without, word)) = read else {
                return Err(f.unread(format!(
                    "`type` is not two whole numbers and a word: {value:?}"
                )));
            };
            // A type as `add` makes one: the lower case of a run with no space. It may end in the
            // full stop, where a letter's lower case does, so that is not asked of it; but it holds
            // a character other than the full stop, as every type `add` and `add_counts` make does.
            if word.is_empty()
                || word.chars().any(char::is_whitespace)
                || lower(word) != word
                || word.chars().all(|c| c == stop)
            {
                return Err(f.unread(format!(
                    "the type `{word}` is not written as a fold holds a type"
                )));
            }
            if types
                .last_key_value()
                .is_some_and(|(last, _)| last.as_str() >= word)
            {
                return Err(f.unread(format!("the type `{word}` is out of order or twice")));
            }
            with_period += u128::from(with);
            counted += u128::from(with) + u128::from(without);
            types.insert(word.to_string(), (with, without));
        }
        f.end()?;
        if alternative <= Rational::ZERO || alternative >= Rational::ONE {
            return Err(f.unread(format!(
                "`alternative` is {alternative}, not between 0 and 1"
            )));
        }
        if u128::from(periods) != with_period {
            return Err(f.unread(format!(
                "`periods` is {periods}; the types hold {with_period} tokens with a full stop"
            )));
        }
        if u128::from(tokens) < counted {
            return Err(f.unread(format!(
                "`tokens` is {tokens}; the types hold {counted} tokens"
            )));
        }
        let fold = Self {
            stop,
            alternative,
            threshold,
            tokens,
            periods,
            types,
        };
        f.written_back(&fold.bytes(), bytes)?;
        Ok(fold)
    }
}

impl PunktContextFold {
    /// The fold as ledger fields (LEX-FOLD-BYTES), each `<name> SP <byte length> LF <value> LF`,
    /// in this order: `record punkt-context-fold`; `stop`; `terminators`, in code-point order
    /// and joined by spaces; `abbreviations`, ascending and joined by spaces, the empty value
    /// when there are none; `collocation` and `starter`, the two thresholds, each an exact
    /// number; `ordinals`, `yes` or `no`; `tokens`; `sure`; `number`, the counts of the one type
    /// every number is, as `<count> SP <after a sure boundary> SP <seen>`; one `type` for each
    /// type held, ascending by its word, as those three and the word; and one `pair` for each
    /// pair, ascending by its first type and then its second, as `<count> SP <first> SP
    /// <second>`, the number type written `##number##`. `seen` is the four facts of the
    /// orthographic heuristic as a whole number: 1 upper-case, 2 lower-case, 4 upper-case inside
    /// a sentence, 8 lower-case after a sure boundary. [`PunktContextFold::read`] reads the
    /// bytes back.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::lex::{PunktContextFold, Splitter};
    ///
    /// let splitter = Splitter::read(
    ///     "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n\
    ///      list-markers\napostrophes '\njoiners . ,",
    /// )?;
    /// let texts = ["We wrote to Acme Inc. about the bill.", "The bill was paid on 3. May."];
    /// let mut whole = PunktContextFold::new(&splitter, &["inc"])?;
    /// let mut begun = PunktContextFold::new(&splitter, &["inc"])?;
    /// whole.add(texts[0])?;
    /// whole.add(texts[1])?;
    /// begun.add(texts[0])?;
    /// // Written after the first text, read elsewhere, and gone on with.
    /// let mut carried = PunktContextFold::read(&begun.bytes())?;
    /// carried.add(texts[1])?;
    /// assert_eq!(carried, whole);
    /// assert_eq!(carried.digest(), whole.digest());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let s = &self.settings;
        let abbreviations: Vec<&str> = s.abbreviations.iter().map(String::as_str).collect();
        let mut out = field("record", "punkt-context-fold");
        out.extend(field("stop", &s.stop.to_string()));
        out.extend(field("terminators", &joined(&s.terminators)));
        out.extend(field("abbreviations", &abbreviations.join(" ")));
        out.extend(field("collocation", &s.collocation.to_string()));
        out.extend(field("starter", &s.starter.to_string()));
        out.extend(field("ordinals", truth(s.ordinals)));
        out.extend(field("tokens", &self.tokens.to_string()));
        out.extend(field("sure", &self.sure.to_string()));
        let counts = |seen: &PunktSeen| format!("{} {} {}", seen.count, seen.after, seen.seen);
        out.extend(field("number", &counts(&self.number)));
        for (word, seen) in &self.types {
            out.extend(field("type", &format!("{} {word}", counts(seen))));
        }
        for (first, seconds) in &self.pairs {
            for (second, count) in seconds {
                out.extend(field("pair", &format!("{count} {first} {second}")));
            }
        }
        out
    }

    /// The SHA-256 of [`PunktContextFold::bytes`], in lowercase hex: the fold's name in a record.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::lex::{PunktContextFold, Splitter};
    ///
    /// let splitter = Splitter::read(
    ///     "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n\
    ///      list-markers\napostrophes '\njoiners . ,",
    /// )?;
    /// let fold = PunktContextFold::new(&splitter, &["inc"])?;
    /// assert_eq!(fold.bytes().len(), 162);
    /// assert_eq!(
    ///     fold.digest(),
    ///     "63204f22ac165494badc6204bf42cc1d7cf14f264152f7b3ef53054b15e0aab7"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A fold read back from [`PunktContextFold::bytes`]: the same fold, which writes the same
    /// bytes and goes on counting. It reads the bytes alone and trusts none of them: the fields
    /// in their order, each one's place, its numbers and what it must keep by itself; then what
    /// a fold's own counting keeps across them; and last that the fold read writes back to
    /// exactly these bytes. It does not prove that the counts are those of some text: only that
    /// they keep those relations.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`], naming the first field that does not read: bytes that are not
    /// ledger fields; a field missing, out of place or past the end; a number that does not
    /// read; terminators a [`Splitter`] does not take, out of order, or without the full stop
    /// among them; an abbreviation not written as [`PunktContextFold::new`] asks, out of order
    /// or twice; a type that is empty, holds a space, is not lower-cased or is a number, out of
    /// order or twice, or counted no times; counts with more tokens after a sure boundary than
    /// tokens, a fact that is none of the four, a fact that needs another that is not there, or
    /// a fact of a type never counted; types that count more tokens than `tokens`; more tokens
    /// after a sure boundary than `sure`, or `sure` past `tokens`; a pair counted no times, out
    /// of order or twice, naming a type the fold does not hold, or counted more often than its
    /// first type or its second; and bytes that are not the one canonical spelling.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::lex::PunktContextFold;
    ///
    /// let bytes = b"record 18\npunkt-context-fold\nstop 1\n.\nterminators 5\n! . ?\n\
    ///               abbreviations 0\n\ncollocation 6\n197/25\nstarter 2\n30\nordinals 2\nno\n\
    ///               tokens 1\n5\nsure 1\n1\nnumber 5\n1 0 0\ntype 7\n1 0 2 a\ntype 9\n2 1 3 the\n\
    ///               pair 16\n1 ##number## the\n";
    /// let fold = PunktContextFold::read(bytes)?;
    /// assert_eq!((fold.tokens(), fold.sure(), fold.distinct(), fold.pairs()), (5, 1, 2, 1));
    /// assert_eq!(fold.counts("the"), (2, 1));
    /// assert_eq!(fold.bytes(), bytes);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, OP_PUNKT_TOKEN_BYTES)?;
        f.header("punkt-context-fold")?;
        let stop = f.take("stop")?;
        let Some(stop) = punkt_one(&stop) else {
            return Err(f.unread(format!("`stop` is not one character: {stop:?}")));
        };
        let value = f.take("terminators")?;
        let terminators = punkt_terminators(&f, "terminators", &value)?;
        let value = f.take("abbreviations")?;
        let mut abbreviations: BTreeSet<String> = BTreeSet::new();
        for word in value.split(' ').filter(|_| !value.is_empty()) {
            punkt_written(OP_PUNKT_TOKEN_BYTES, "abbreviation", word, stop)?;
            if abbreviations
                .last()
                .is_some_and(|last| last.as_str() >= word)
            {
                return Err(f.unread(format!(
                    "the abbreviation `{word}` is out of order or twice"
                )));
            }
            abbreviations.insert(word.to_string());
        }
        let collocation = f.rational("collocation")?;
        let starter = f.rational("starter")?;
        let ordinals = f.truth("ordinals")?;
        let tokens: u64 = f.number("tokens")?;
        let sure: u64 = f.number("sure")?;
        let value = f.take("number")?;
        // At most four parts are held, whatever the field holds: a fourth is one too many.
        let parts: Vec<&str> = value.splitn(4, ' ').collect();
        let number = match parts.as_slice() {
            [count, after, seen] => punkt_seen_read(count, after, seen),
            _ => None,
        };
        let Some(number) = number else {
            return Err(f.unread(format!(
                "`number` is not counts a fold could hold: {value:?}"
            )));
        };
        let (mut counted, mut after) = (u128::from(number.count), u128::from(number.after));
        let mut types: BTreeMap<String, PunktSeen> = BTreeMap::new();
        while let Some(value) = f.maybe("type") {
            let parts: Vec<&str> = value.splitn(4, ' ').collect();
            let read = match parts.as_slice() {
                [count, after, seen, word] => punkt_seen_read(count, after, seen)
                    .filter(|seen| seen.count >= 1)
                    .map(|seen| (seen, *word)),
                _ => None,
            };
            let Some((seen, word)) = read else {
                return Err(f.unread(format!(
                    "`type` is not counts a fold could hold and a word: {value:?}"
                )));
            };
            if word.is_empty()
                || word.chars().any(char::is_whitespace)
                || lower(word) != word
                || punkt_is_number(word)
                || word == PUNKT_NUMBER
            {
                return Err(f.unread(format!(
                    "the type `{word}` is not written as a fold holds a type"
                )));
            }
            if types
                .last_key_value()
                .is_some_and(|(last, _)| last.as_str() >= word)
            {
                return Err(f.unread(format!("the type `{word}` is out of order or twice")));
            }
            counted += u128::from(seen.count);
            after += u128::from(seen.after);
            types.insert(word.to_string(), seen);
        }
        let held = |word: &str| {
            if word == PUNKT_NUMBER {
                number.count
            } else {
                types.get(word).map_or(0, |seen| seen.count)
            }
        };
        let mut pairs: BTreeMap<String, BTreeMap<String, u64>> = BTreeMap::new();
        // By its second type: how often every pair that ends in it was counted.
        let mut ends: BTreeMap<String, u128> = BTreeMap::new();
        let mut last: Option<(String, String)> = None;
        while let Some(value) = f.maybe("pair") {
            let parts: Vec<&str> = value.splitn(4, ' ').collect();
            let read = match parts.as_slice() {
                [count, first, second] => count
                    .parse::<u64>()
                    .ok()
                    .filter(|count| *count >= 1)
                    .map(|count| (count, *first, *second)),
                _ => None,
            };
            let Some((count, first, second)) = read else {
                return Err(f.unread(format!(
                    "`pair` is not a count of at least 1 and two types: {value:?}"
                )));
            };
            if held(first) == 0 || held(second) == 0 {
                return Err(f.unread(format!(
                    "the pair `{first}` `{second}` names a type the fold does not hold"
                )));
            }
            if last
                .as_ref()
                .is_some_and(|(a, b)| (a.as_str(), b.as_str()) >= (first, second))
            {
                return Err(f.unread(format!(
                    "the pair `{first}` `{second}` is out of order or twice"
                )));
            }
            last = Some((first.to_string(), second.to_string()));
            *ends.entry(second.to_string()).or_insert(0) += u128::from(count);
            pairs
                .entry(first.to_string())
                .or_default()
                .insert(second.to_string(), count);
        }
        f.end()?;
        if !terminators.windows(2).all(|w| w[0] < w[1]) {
            return Err(f.unread("`terminators` is not in code-point order"));
        }
        if !terminators.contains(&stop) {
            return Err(f.unread(format!("`stop` is `{stop}`, not among the terminators")));
        }
        if counted > u128::from(tokens) {
            return Err(f.unread(format!(
                "`tokens` is {tokens}; the types hold {counted} tokens"
            )));
        }
        if after > u128::from(sure) || sure > tokens {
            return Err(f.unread(format!(
                "`sure` is {sure}; the types hold {after} tokens after a sure boundary, of {tokens} tokens"
            )));
        }
        for (first, seconds) in &pairs {
            let begun: u128 = seconds.values().map(|count| u128::from(*count)).sum();
            if begun > u128::from(held(first)) {
                return Err(f.unread(format!(
                    "the pairs that begin with `{first}` are counted {begun} times; the type is counted {}",
                    held(first)
                )));
            }
        }
        for (second, ended) in &ends {
            if *ended > u128::from(held(second)) {
                return Err(f.unread(format!(
                    "the pairs that end in `{second}` are counted {ended} times; the type is counted {}",
                    held(second)
                )));
            }
        }
        let fold = Self {
            settings: PunktSettings {
                stop,
                terminators,
                abbreviations,
                collocation,
                starter,
                ordinals,
            },
            tokens,
            sure,
            types,
            number,
            pairs,
        };
        f.written_back(&fold.bytes(), bytes)?;
        Ok(fold)
    }
}

/// [`PunktFold::bytes`] as a function of the module (LEX-FOLD-BYTES), under the name it has in
/// Python, where a fold's bytes are a function of the fold; JavaScript's is its camel case.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::{
///     punkt_fold_bytes, punkt_fold_digest, punkt_fold_read, PunktFold, Splitter,
/// };
///
/// let splitter = Splitter::read(
///     "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n\
///      list-markers\napostrophes '\njoiners . ,",
/// )?;
/// let mut fold = PunktFold::new(&splitter);
/// fold.add("Dr. Lee met Dr. Kay.")?;
/// let bytes = punkt_fold_bytes(&fold);
/// assert_eq!(bytes, fold.bytes());
/// assert_eq!(punkt_fold_read(&bytes)?, fold);
/// assert_eq!(punkt_fold_digest(&fold), fold.digest());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn punkt_fold_bytes(fold: &PunktFold) -> Vec<u8> {
    fold.bytes()
}

/// [`PunktFold::digest`] as a function of the module (LEX-FOLD-BYTES).
pub fn punkt_fold_digest(fold: &PunktFold) -> String {
    fold.digest()
}

/// [`PunktFold::read`] as a function of the module (LEX-FOLD-BYTES), with its refusals.
pub fn punkt_fold_read(bytes: &[u8]) -> Result<PunktFold, Error> {
    PunktFold::read(bytes)
}

/// [`PunktContextFold::bytes`] as a function of the module (LEX-FOLD-BYTES), under the name it
/// has in Python, where a fold's bytes are a function of the fold; JavaScript's is its camel case.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::{
///     punkt_context_fold_bytes, punkt_context_fold_digest, punkt_context_fold_read,
///     PunktContextFold, Splitter,
/// };
///
/// let splitter = Splitter::read(
///     "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n\
///      list-markers\napostrophes '\njoiners . ,",
/// )?;
/// let mut fold = PunktContextFold::new(&splitter, &["inc"])?;
/// fold.add("We wrote to Acme Inc. about the bill.")?;
/// let bytes = punkt_context_fold_bytes(&fold);
/// assert_eq!(bytes, fold.bytes());
/// assert_eq!(punkt_context_fold_read(&bytes)?, fold);
/// assert_eq!(punkt_context_fold_digest(&fold), fold.digest());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn punkt_context_fold_bytes(fold: &PunktContextFold) -> Vec<u8> {
    fold.bytes()
}

/// [`PunktContextFold::digest`] as a function of the module (LEX-FOLD-BYTES).
pub fn punkt_context_fold_digest(fold: &PunktContextFold) -> String {
    fold.digest()
}

/// [`PunktContextFold::read`] as a function of the module (LEX-FOLD-BYTES), with its refusals.
pub fn punkt_context_fold_read(bytes: &[u8]) -> Result<PunktContextFold, Error> {
    PunktContextFold::read(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::seed::Seed;

    /// An example splitter for English, as a caller would hand one in.
    pub(crate) const SPLITTER: &str = "splitter
terminators . ! ?
closers \" ' ) ] ’ ”
openers \" ' ( [ “ ‘
abbreviations mr mrs ms dr prof sr jr st vs etc e.g i.e cf al fig vol approx inc ltd co dept est
initials yes
list-markers A) 9. 9) - * •
apostrophes ' ’
joiners . ,
";

    /// Porter's rules of 1980, in his notation (Porter, "An algorithm for suffix stripping",
    /// Program 14(3), 1980), with his reference program's rule that words of one or two letters
    /// are left alone.
    pub(crate) const PORTER_1980: &str = "suffix-rules
letters a b c d e f g h i j k l m n o p q r s t u v w x y z
vowels a e i o u
semivowels y
cvc-not w x y
shortest 3
step 1a
SSES -> SS
IES -> I
SS -> SS
S ->
step 1b
(m>0) EED -> EE
(*v*) ED -> then 1b+
(*v*) ING -> then 1b+
step 1b+ follow-up
AT -> ATE
BL -> BLE
IZ -> IZE
(*d and not (*L or *S or *Z)) -> single letter
(m=1 and *o) -> E
step 1c
(*v*) Y -> I
step 2
(m>0) ATIONAL -> ATE
(m>0) TIONAL -> TION
(m>0) ENCI -> ENCE
(m>0) ANCI -> ANCE
(m>0) IZER -> IZE
(m>0) ABLI -> ABLE
(m>0) ALLI -> AL
(m>0) ENTLI -> ENT
(m>0) ELI -> E
(m>0) OUSLI -> OUS
(m>0) IZATION -> IZE
(m>0) ATION -> ATE
(m>0) ATOR -> ATE
(m>0) ALISM -> AL
(m>0) IVENESS -> IVE
(m>0) FULNESS -> FUL
(m>0) OUSNESS -> OUS
(m>0) ALITI -> AL
(m>0) IVITI -> IVE
(m>0) BILITI -> BLE
step 3
(m>0) ICATE -> IC
(m>0) ATIVE ->
(m>0) ALIZE -> AL
(m>0) ICITI -> IC
(m>0) ICAL -> IC
(m>0) FUL ->
(m>0) NESS ->
step 4
(m>1) AL ->
(m>1) ANCE ->
(m>1) ENCE ->
(m>1) ER ->
(m>1) IC ->
(m>1) ABLE ->
(m>1) IBLE ->
(m>1) ANT ->
(m>1) EMENT ->
(m>1) MENT ->
(m>1) ENT ->
(m>1 and (*S or *T)) ION ->
(m>1) OU ->
(m>1) ISM ->
(m>1) ATE ->
(m>1) ITI ->
(m>1) OUS ->
(m>1) IVE ->
(m>1) IZE ->
step 5a
(m>1) E ->
(m=1 and not *o) E ->
step 5b
(m>1 and *d and *L) -> single letter
";

    /// Stems of Porter's algorithm as published, from NLTK's `PorterStemmer` in its
    /// `ORIGINAL_ALGORITHM` mode, the last ones Porter's own examples.
    pub(crate) const STEMS: &[(&str, &str)] = &[
        ("caresses", "caress"),
        ("ponies", "poni"),
        ("ties", "ti"),
        ("cats", "cat"),
        ("feed", "feed"),
        ("agreed", "agre"),
        ("plastered", "plaster"),
        ("bled", "bled"),
        ("motoring", "motor"),
        ("sing", "sing"),
        ("conflated", "conflat"),
        ("troubled", "troubl"),
        ("sized", "size"),
        ("hopping", "hop"),
        ("tanned", "tan"),
        ("falling", "fall"),
        ("hissing", "hiss"),
        ("fizzed", "fizz"),
        ("failing", "fail"),
        ("filing", "file"),
        ("happy", "happi"),
        ("sky", "sky"),
        ("relational", "relat"),
        ("conditional", "condit"),
        ("rational", "ration"),
        ("digitizer", "digit"),
        ("vietnamization", "vietnam"),
        ("predication", "predic"),
        ("operator", "oper"),
        ("feudalism", "feudal"),
        ("decisiveness", "decis"),
        ("hopefulness", "hope"),
        ("callousness", "callous"),
        ("triplicate", "triplic"),
        ("formative", "form"),
        ("formalize", "formal"),
        ("electrical", "electr"),
        ("goodness", "good"),
        ("revival", "reviv"),
        ("allowance", "allow"),
        ("inference", "infer"),
        ("airliner", "airlin"),
        ("gyroscopic", "gyroscop"),
        ("adjustable", "adjust"),
        ("defensible", "defens"),
        ("irritant", "irrit"),
        ("replacement", "replac"),
        ("adjustment", "adjust"),
        ("dependent", "depend"),
        ("adoption", "adopt"),
        ("communism", "commun"),
        ("activate", "activ"),
        ("effective", "effect"),
        ("bowdlerize", "bowdler"),
        ("probate", "probat"),
        ("rate", "rate"),
        ("cease", "ceas"),
        ("roll", "roll"),
        ("argue", "argu"),
        ("argued", "argu"),
        ("argues", "argu"),
        ("arguing", "argu"),
        ("generalizations", "gener"),
        ("oscillators", "oscil"),
    ];

    fn splitter() -> Splitter {
        Splitter::read(SPLITTER).unwrap()
    }

    #[test]
    fn rust_unicode_tables_are_the_ones_this_module_states() {
        // A letter, a digit, an upper-case letter and a space are what these tables say. The
        // check that builds a release runs the newest stable Rust, whose tables move on their
        // own: 0.6.4's was built with 18.0.0, the earlier toolchains carry 17.0.0, and every
        // other test passes under both. When Rust moves to new tables, check what changed for
        // those four, then name the version here.
        const CHECKED: [(u8, u8, u8); 2] = [(17, 0, 0), (18, 0, 0)];
        assert!(
            CHECKED.contains(&char::UNICODE_VERSION),
            "Unicode {:?} is not one this module has been checked under",
            char::UNICODE_VERSION
        );
    }

    #[test]
    fn a_splitter_reads_back_from_its_own_text_and_names_every_wrong_line() {
        let s = splitter();
        assert_eq!(Splitter::read(&s.text()).unwrap(), s);
        assert_eq!(s.text(), SPLITTER);
        let spaced = SPLITTER.replace("terminators . ! ?", "terminators  .   ! ?");
        assert_eq!(Splitter::read(&spaced).unwrap().digest(), s.digest());
        let bad = SPLITTER
            .replace("initials yes", "initials maybe")
            .replace("closers \" '", "closers \" \"");
        let Err(Error::GrammarError { errors }) = Splitter::read(&bad) else {
            panic!("refused")
        };
        assert_eq!(errors.iter().map(|e| e.0).collect::<Vec<_>>(), vec![3, 6]);
        for wrong in [
            SPLITTER.replace("terminators . ! ?", "terminators"),
            SPLITTER.replace("abbreviations mr", "abbreviations Mr"),
            SPLITTER.replace("abbreviations mr", "abbreviations mr."),
            SPLITTER.replace("closers \" '", "closers . '"),
            SPLITTER.replace("joiners . ,", "joiners .,"),
            SPLITTER.replace("splitter\n", "splitters\n"),
            SPLITTER.replace("splitter\n", "splitter\r\n"),
            SPLITTER.replace("initials yes\n", ""),
            SPLITTER.replace("terminators . ! ?", "terminators . ! a"),
            SPLITTER.replace("joiners . ,", "joiners . , 7"),
            SPLITTER.replace("joiners . ,", "joiners . , ’"),
            SPLITTER
                .replace("terminators . ! ?", "terminators ! . ?")
                .replace("abbreviations mr", "abbreviations mr!"),
        ] {
            assert!(
                matches!(Splitter::read(&wrong), Err(Error::GrammarError { .. })),
                "{wrong}"
            );
        }
    }

    #[test]
    fn a_long_list_of_terminators_splits_as_it_did_when_searched_as_written() {
        // The terminators are looked for in a sorted copy (0.8.7); the full stop is still the first
        // one written, and the digest is the one 0.8.6 gave, when the list was searched as written.
        let long = SPLITTER.replace(
            "terminators . ! ?",
            "terminators . ! ? 。 ！ ‽ ？ ։ ⁉ ｡ ؟ ۔ ।",
        );
        let s = Splitter::read(&long).unwrap();
        assert_eq!(Splitter::read(&s.text()).unwrap(), s);
        let p = s.split(
            "Tea was hot。 We left！ Was it‽ Yes. Dr. Smith agreed？ Then we ran։ A dog⁉ It barked｡ \
             “Why?!” She asked。 Done؟ Next۔ Last। End.\n\nA second paragraph‽‽ (It ends.) Here.",
        );
        assert_eq!(
            p.sentences(),
            [
                "Tea was hot。",
                "We left！",
                "Was it‽",
                "Yes.",
                "Dr. Smith agreed？",
                "Then we ran։",
                "A dog⁉",
                "It barked｡",
                "“Why?!”",
                "She asked。",
                "Done؟",
                "Next۔",
                "Last।",
                "End.",
                "A second paragraph‽‽",
                "(It ends.)",
                "Here."
            ]
        );
        assert_eq!(
            p.digest(),
            "f1706bdf80f3c73ac5aef70b1820e3bfa157ed7aa4ec39dcd292c8aa03e7a4a7"
        );
    }

    #[test]
    fn sentences_end_at_a_terminator_before_a_capital_except_after_an_abbreviation_or_initial() {
        let s = splitter();
        let p = s.split("We use e.g. tea here. Dr. J. Smith agreed. Then we left.");
        assert_eq!(
            p.sentences(),
            [
                "We use e.g. tea here.",
                "Dr. J. Smith agreed.",
                "Then we left."
            ]
        );
        let p = s.split("Is it ready? Yes. It is... \"Fine,\" she said. 3 left.");
        assert_eq!(
            p.sentences(),
            [
                "Is it ready?",
                "Yes.",
                "It is...",
                "\"Fine,\" she said.",
                "3 left."
            ]
        );
        assert_eq!(
            s.split("It cost 2.5 units. it went on. Then (it) stopped.")
                .sentences(),
            ["It cost 2.5 units. it went on.", "Then (it) stopped."]
        );
        // The two cases a fixed list gets wrong are the caller's choice of list.
        assert_eq!(s.split("We said no. Then we left.").sentences().len(), 2);
        let with_no =
            Splitter::read(&SPLITTER.replace("abbreviations mr", "abbreviations no mr")).unwrap();
        assert_eq!(
            with_no.split("We said no. Then we left.").sentences().len(),
            1
        );
        assert_eq!(s.split("Better than I. The rest.").sentences().len(), 1);
        let no_initials = Splitter::read(&SPLITTER.replace("initials yes", "initials no")).unwrap();
        assert_eq!(
            no_initials
                .split("Better than I. The rest.")
                .sentences()
                .len(),
            2
        );
    }

    #[test]
    fn a_run_held_open_by_abbreviations_is_one_pass() {
        // Each full stop reads only the word before it, so a long run costs one pass, not one
        // pass over the run for each stop it holds.
        let run = "Dr. ".repeat(50_000) + "Smith left.";
        assert_eq!(splitter().split(&run).sentences().len(), 1);
        let stop =
            Splitter::read(&SPLITTER.replace("terminators . ! ?", "terminators ! . ?")).unwrap();
        assert_eq!(
            stop.split("Ask mr! Then go. Dr. Who? Mr. No.").sentences(),
            ["Ask mr! Then go.", "Dr.", "Who?", "Mr.", "No."],
            "the first terminator listed is the one an abbreviation holds back"
        );
    }

    #[test]
    fn paragraphs_and_list_items() {
        let s = splitter();
        let p = s
            .split("Which one?\na) the first\nb) the second\n\n  \nA new\nparagraph here. 2) last");
        assert_eq!(
            p.paragraphs(),
            [
                vec![
                    "Which one?".to_string(),
                    "a) the first".into(),
                    "b) the second".into()
                ],
                vec!["A new paragraph here.".to_string(), "2) last".into()],
            ]
        );
        assert_eq!(s.split(" \n\n  ").paragraphs().len(), 0);
        assert_eq!(s.split("- one\n-two").sentences(), ["- one", "-two"]);
        assert_eq!(
            s.split("1. One.\n12) Two").sentences(),
            ["1. One.", "12) Two"]
        );
    }

    #[test]
    fn words_keep_an_inner_apostrophe_and_whole_numbers() {
        let s = splitter();
        assert_eq!(
            s.words("The cat’s 2.5 kg, 1,000 mice; o'clock! 'Tis"),
            ["the", "cat's", "2.5", "kg", "1,000", "mice", "o'clock", "tis"]
        );
        assert_eq!(s.words("Ünïcode ÉCOLE 3x"), ["ünïcode", "école", "3", "x"]);
        assert!(s.words(" .,; ").is_empty());
    }

    #[test]
    fn pieces_read_back_and_refuse_what_is_not_a_split() {
        let p = splitter().split("One. Two.\n\nThree.");
        assert_eq!(p.text(), "pieces\nOne.\nTwo.\n\nThree.\n");
        assert_eq!(Pieces::read(&p.text()).unwrap(), p);
        assert_eq!(Pieces::read("pieces").unwrap(), Pieces::default());
        assert_eq!(
            Pieces::read(&Pieces::default().text()).unwrap(),
            Pieces::default()
        );
        for wrong in [
            "pieces\n\nOne.\n",
            "pieces\nOne.\n\n\nTwo.\n",
            "pieces\n One.\n",
            "pieces\nOne.\n\n",
        ] {
            assert!(
                matches!(Pieces::read(wrong), Err(Error::GrammarError { .. })),
                "{wrong:?}"
            );
        }
        assert!(Pieces::new(vec![vec![]]).is_err());
        assert!(Pieces::new(vec![vec!["a\nb".into()]]).is_err());
        assert_eq!(
            Pieces::new(vec![vec!["a".into()]]).unwrap().digest(),
            hex(&sha256(b"pieces\na\n"))
        );
    }

    #[test]
    fn porter_1980_read_as_rules_gives_porters_stems() {
        let rules = SuffixRules::read(PORTER_1980).unwrap();
        assert_eq!(rules.text(), PORTER_1980);
        assert_eq!(SuffixRules::read(&rules.text()).unwrap(), rules);
        let wrong: Vec<_> = STEMS
            .iter()
            .filter(|(w, s)| rules.stem(w) != *s)
            .map(|(w, s)| (*w, rules.stem(w), *s))
            .collect();
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(
            ["tree", "trouble", "oaten", "TR", "trees", "ivy", "troubles", "private"]
                .map(|w| rules.measure(w)),
            [0, 1, 2, 0, 1, 1, 2, 2]
        );
        assert_eq!(
            ["as", "is", "s", "IS"].map(|w| rules.stem(w)),
            ["as", "is", "s", "is"]
        );
        assert_eq!(
            ["naïve", "co-op", "x2s"].map(|w| rules.stem(w)),
            ["naïve", "co-op", "x2s"]
        );
        assert_eq!(rules.stem("Relational"), "relat");
    }

    #[test]
    fn suffix_rules_are_porters_notation_spaced_freely_and_refused_line_by_line() {
        let spaced = PORTER_1980
            .replace(
                "(m>1 and (*S or *T)) ION ->",
                "( m > 1  and ( *S or *T ) )  ION  ->",
            )
            .replace("(*v*) ED -> then 1b+", "(*v*)ED->then 1b+");
        assert_eq!(
            SuffixRules::read(&spaced).unwrap(),
            SuffixRules::read(PORTER_1980).unwrap()
        );
        let bad = PORTER_1980
            .replace("(m>0) EED -> EE", "(m>) EED -> EE")
            .replace("(m>0) ATIONAL -> ATE", "(m>0) ATIONAL -> ATÉ")
            .replace("(*v*) Y -> I", "(*v*) Y -> I then 2")
            .replace("AT -> ATE", "AT -> ATE then 1b+");
        let Err(Error::GrammarError { errors }) = SuffixRules::read(&bad) else {
            panic!("refused")
        };
        assert_eq!(errors.len(), 4, "{errors:?}");
        for wrong in [
            PORTER_1980.replace("vowels a e i o u", "vowels a e i o u y"),
            PORTER_1980.replace("vowels a e i o u", "vowels"),
            PORTER_1980.replace("vowels a e i o u", "vowels a e i o u ø"),
            PORTER_1980.replace("shortest 3", "shortest three"),
            PORTER_1980.replace("step 5b\n", "step 5a\n"),
            PORTER_1980.replace("(m>1) IZE ->\n", "(m>1) IZE ->\n(m>1) IZE ->\n"),
            PORTER_1980.replace("SSES -> SS", "(m>0 and *Q1) SSES -> SS"),
            PORTER_1980.replace("SSES -> SS", "(m>0 SSES -> SS"),
            PORTER_1980.replace("SSES -> SS", "SSES SS"),
            PORTER_1980.replace("(*v*) ED -> then 1b+", "(*v*) ED -> then 2"),
            "suffix-rules\nletters a\nvowels a\nsemivowels\ncvc-not\nshortest 0\nstep x follow-up\nA ->\n".into(),
            PORTER_1980.replace("suffix-rules\n", "suffix-rules\r\n"),
        ] {
            assert!(matches!(SuffixRules::read(&wrong), Err(Error::GrammarError { .. })), "{wrong}");
        }
        // A step with no rule is named at its own line, every one of them.
        let empty = PORTER_1980
            .replace("step 5b\n", "step a\nstep 5b\n")
            .replace("step 4\n", "step b\nstep 4\n");
        let Err(Error::GrammarError { errors }) = SuffixRules::read(&empty) else {
            panic!("refused")
        };
        let lines: Vec<&str> = empty.split('\n').collect();
        assert_eq!(
            errors.iter().map(|(n, _)| lines[n - 1]).collect::<Vec<_>>(),
            ["step b", "step a"]
        );
        // A condition nests at most 32 deep, so reading, writing and testing it never runs out
        // of stack; the depth refused is named, never a crash.
        let deep = |k: usize| {
            PORTER_1980.replace(
                "(m>0) EED -> EE",
                &format!("({}m>0) EED -> EE", "not ".repeat(k)),
            )
        };
        assert!(SuffixRules::read(&deep(31)).is_ok());
        assert!(matches!(
            SuffixRules::read(&deep(32)),
            Err(Error::GrammarError { .. })
        ));
        let nested = PORTER_1980.replace(
            "(m>0) EED -> EE",
            &format!(
                "{}m>0{} EED -> EE",
                "(".repeat(100_000),
                ")".repeat(100_000)
            ),
        );
        assert!(matches!(
            SuffixRules::read(&nested),
            Err(Error::GrammarError { .. })
        ));
    }

    #[test]
    fn rules_for_another_alphabet_flow_in_the_same_way() {
        // Rules the crate has never seen, for words in Greek letters: the crate knows neither.
        let rules = SuffixRules::read(
            "suffix-rules\nletters α β γ δ ε ι κ λ μ ν ο π ρ τ υ\nvowels α ε ι ο υ\nsemivowels\n\
             cvc-not\nshortest 1\nstep 1\n(m>0) ΟΝ ->\n(m>0) ΟΥ ->\n",
        )
        .unwrap();
        assert_eq!(
            rules.stem("λογος"),
            "λογος",
            "ς is not one of the letters, so it passes"
        );
        assert_eq!(rules.stem("ΛΟΓΟΝ"), "λογ");
        assert_eq!(rules.stem("λογου"), "λογ");
        assert_eq!(rules.measure("λογον"), 2);
        // Lower case is taken a character at a time, in the word as in the rules: a final Σ
        // is σ, so a suffix written ΟΣ matches it; ς is a letter of its own.
        let sigma = SuffixRules::read(
            "suffix-rules\nletters α γ λ ο σ ς\nvowels α ο\nsemivowels\ncvc-not\nshortest 1\n\
             step 1\n(m>0) ΟΣ ->\n",
        )
        .unwrap();
        assert_eq!(sigma.stem("ΛΟΓΟΣ"), "λογ");
        assert_eq!(sigma.stem("λογος"), "λογος");
        assert_eq!(splitter().words("ΛΟΓΟΣ λογος"), ["λογοσ", "λογος"]);
    }

    #[test]
    fn a_term_map_maps_counts_what_it_does_not_have_and_drops_nothing() {
        let m = TermMap::read("term-map\nmice\tmouse\nran\trun\n").unwrap();
        assert_eq!(m.get("mice"), Some("mouse"));
        assert_eq!(
            m.pairs(),
            [
                ("mice".into(), "mouse".into()),
                ("ran".into(), "run".into())
            ]
        );
        assert_eq!(
            m.map(&["the", "mice", "ran"]),
            (vec!["the".into(), "mouse".into(), "run".into()], 1)
        );
        assert_eq!(TermMap::read(&m.text()).unwrap(), m);
        for wrong in [
            "term-map\n",
            "term-map\nmice mouse\n",
            "term-map\nmice\tmouse\nmice\tmice\n",
            "term-map\n\tmouse\n",
        ] {
            assert!(
                matches!(TermMap::read(wrong), Err(Error::GrammarError { .. })),
                "{wrong:?}"
            );
        }
    }

    #[test]
    fn hashing_is_fnv1a64_slot_and_sign_from_one_hash() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
        let tokens = ["the", "cat", "the", "mat"];
        let counts = hashed_counts(&tokens, 8, true).unwrap();
        let mut expected: BTreeMap<u64, i64> = BTreeMap::new();
        for t in tokens {
            let h = fnv1a64(t.as_bytes());
            *expected.entry(h % 8).or_default() += if h >> 63 == 1 { -1 } else { 1 };
        }
        expected.retain(|_, c| *c != 0);
        assert_eq!(counts, expected.into_iter().collect::<Vec<_>>());
        let unsigned = hashed_counts(&tokens, 1, false).unwrap();
        assert_eq!(unsigned, vec![(0, 4)]);
        assert!(hashed_counts(&tokens, 0, true).is_err());
        assert!(hashed_counts::<&str>(&[], 4, true).unwrap().is_empty());
    }

    #[test]
    fn a_vocabulary_counts_its_terms_and_counts_the_rest() {
        let v = Vocabulary::read("vocabulary\ncat\nmat\nthe").unwrap();
        assert_eq!(v.len(), 3);
        assert!(!v.is_empty());
        assert_eq!(v.index("mat"), Some(1));
        assert_eq!(v.terms(), ["cat", "mat", "the"]);
        assert_eq!(v.counts(&["the", "cat", "the", "dog"]), (vec![1, 0, 2], 1));
        assert_eq!(v.text(), "vocabulary\ncat\nmat\nthe\n");
        assert_eq!(Vocabulary::read(&v.text()).unwrap(), v);
        assert_eq!(v.digest(), hex(&sha256(b"vocabulary\ncat\nmat\nthe\n")));
        for wrong in [
            "vocabulary\n",
            "vocabulary\ncat\ncat\n",
            "vocabulary\n cat\n",
            "vocab\ncat\n",
        ] {
            assert!(
                matches!(Vocabulary::read(wrong), Err(Error::GrammarError { .. })),
                "{wrong:?}"
            );
        }
        assert!(Vocabulary::new(vec![]).is_err());
        assert!(Vocabulary::new(vec!["a\tb".into()]).is_err());
    }

    /// The block scores, recounted from scratch at every gap.
    fn block_scores_by_recount(tokens: &[Option<usize>], w: usize, k: usize, f: u32) -> Vec<i128> {
        let m = tokens.len().div_ceil(w);
        let seq = |j: usize| &tokens[j * w..((j + 1) * w).min(tokens.len())];
        let counts = |from: usize, to: usize| {
            let mut c = BTreeMap::new();
            for j in from..to {
                for t in seq(j).iter().flatten() {
                    *c.entry(*t).or_insert(0i128) += 1;
                }
            }
            c
        };
        (0..m.saturating_sub(1))
            .map(|i| {
                let (a, b) = (
                    counts((i + 1).saturating_sub(k), i + 1),
                    counts(i + 1, (i + k + 1).min(m)),
                );
                let dot: i128 = a.iter().map(|(t, x)| x * b.get(t).unwrap_or(&0)).sum();
                let (na, nb): (i128, i128) = (
                    a.values().map(|x| x * x).sum(),
                    b.values().map(|x| x * x).sum(),
                );
                if na == 0 || nb == 0 {
                    0
                } else {
                    crate::ground::num::cos_fixed(dot, na, nb, f).unwrap()
                }
            })
            .collect()
    }

    #[test]
    fn block_scores_are_the_cosines_of_the_blocks_counts_as_a_recount_gives_them() {
        // Two blocks of one sequence each: the same terms, then none shared.
        let t = |v: &[usize]| v.iter().map(|x| Some(*x)).collect::<Vec<_>>();
        assert_eq!(
            block_scores(&t(&[0, 1, 0, 1, 2, 3]), 2, 1, 16).unwrap(),
            [65536, 0]
        );
        // A token left out counts towards its sequence's size and nothing else: 1/√10 and 2/√20.
        let mixed = [Some(0), None, Some(0), Some(1), Some(1), Some(1)];
        assert_eq!(block_scores(&mixed, 2, 2, 16).unwrap(), [20724, 29308]);
        // A block with no term scores 0, and a text of one sequence has no gap.
        assert_eq!(
            block_scores(&[None, None, Some(7), Some(7)], 2, 1, 16).unwrap(),
            [0]
        );
        assert!(block_scores(&t(&[1, 2, 3]), 3, 2, 16).unwrap().is_empty());
        assert!(block_scores(&[], 3, 2, 16).unwrap().is_empty());
        // A block of any size is cut at the text's ends: usize::MAX is the whole text on each side.
        let long: Vec<Option<usize>> = (0..40).map(|i| Some(i % 7)).collect();
        assert_eq!(
            block_scores(&long, 3, usize::MAX, 16).unwrap(),
            block_scores(&long, 3, 14, 16).unwrap()
        );
        // Seeded texts of every shape: the kept sums give what a recount gives, terms far apart.
        let mut seed = Seed(71).stream("tokens");
        for case in 0..300 {
            let n = seed.below(120).unwrap() as usize;
            let terms = 1 + seed.below(12).unwrap();
            let tokens: Vec<Option<usize>> = (0..n)
                .map(|_| {
                    let x = seed.below(terms + 2).unwrap();
                    (x < terms).then_some(x as usize * 1_000_003 + case)
                })
                .collect();
            let (w, k) = (
                1 + seed.below(9).unwrap() as usize,
                1 + seed.below(6).unwrap() as usize,
            );
            for f in [0, 16, 62] {
                assert_eq!(
                    block_scores(&tokens, w, k, f).unwrap(),
                    block_scores_by_recount(&tokens, w, k, f)
                );
            }
        }
        for (w, k, f) in [(0, 1, 16), (1, 0, 16), (1, 1, 63)] {
            assert!(matches!(
                block_scores(&t(&[1, 2]), w, k, f),
                Err(Error::OutsideDomain { .. })
            ));
        }
    }

    fn whole(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|x| Rational::integer(*x)).collect()
    }

    #[test]
    fn tile_smooths_climbs_cuts_and_spaces_as_hearst_describes() {
        let scores = whole(&[5, 3, 1, 3, 5, 4, 2, 4]);
        let t = tile(&scores, 0, 0, Cutoff::Liberal, 1).unwrap();
        assert_eq!(t.smoothed, scores);
        assert_eq!(t.depths, whole(&[0, 2, 8, 2, 0, 1, 5, 0]));
        // Gaps 1, 3 and 5 have depth, on a slope; valleys occur only at 2 and 6.
        assert_eq!(t.boundaries, [2, 6]);
        assert_eq!(
            tile(&scores, 0, 0, Cutoff::Liberal, 3).unwrap().boundaries,
            [2, 6]
        );
        // Deepest first, each at least five gaps from those taken.
        assert_eq!(
            tile(&scores, 0, 0, Cutoff::Liberal, 5).unwrap().boundaries,
            [2]
        );
        // A fixed cutoff: a depth must exceed it, and one equal to it does not.
        let above = |at: i128| {
            tile(&scores, 0, 0, Cutoff::Above(Rational::integer(at)), 1)
                .unwrap()
                .boundaries
        };
        assert_eq!(above(3), [2, 6]);
        assert_eq!(above(5), [2]);
        assert!(above(8).is_empty());
        assert_eq!(above(-1), [2, 6]);
        assert_eq!(
            tile(
                &scores,
                0,
                0,
                Cutoff::Above(Rational::new(9, 2).unwrap()),
                1
            )
            .unwrap()
            .boundaries,
            [2, 6]
        );
        // Smoothed once over a width of 2: each the mean of itself and its neighbours there are.
        let t = tile(&scores, 2, 1, Cutoff::Conservative, 1).unwrap();
        let q = |a, b| Rational::new(a, b).unwrap();
        assert_eq!(
            t.smoothed,
            [
                q(4, 1),
                q(3, 1),
                q(7, 3),
                q(3, 1),
                q(4, 1),
                q(11, 3),
                q(10, 3),
                q(3, 1)
            ]
        );
        assert_eq!(
            t.depths,
            [
                q(0, 1),
                q(1, 1),
                q(10, 3),
                q(1, 1),
                q(0, 1),
                q(1, 3),
                q(2, 3),
                q(1, 1)
            ]
        );
        assert_eq!(t.boundaries, [2, 7]);
        // The first and the last gap are half a valley when the scores climb from them. A flat
        // floor lies in the valley at every gap; a step of equal scores on a slope does not, nor a
        // flat run to an end beside the end's own gap.
        let ends = tile(&whole(&[0, 2, 3, 6, 5, 2]), 0, 0, Cutoff::Liberal, 1).unwrap();
        assert_eq!(
            (ends.depths, ends.boundaries),
            (whole(&[6, 4, 3, 0, 1, 4]), vec![0, 5])
        );
        assert_eq!(
            tile(&whole(&[5, 3, 3, 5]), 0, 0, Cutoff::Liberal, 1)
                .unwrap()
                .boundaries,
            [1, 2]
        );
        let step = tile(&whole(&[8, 4, 4, 0, 8]), 0, 0, Cutoff::Liberal, 1).unwrap();
        assert_eq!(
            (step.depths, step.boundaries),
            (whole(&[0, 4, 4, 16, 0]), vec![3])
        );
        for cutoff in [Cutoff::Liberal, Cutoff::Conservative] {
            let flat = tile(&whole(&[2, 2, 4, 6, 2]), 0, 0, cutoff, 1).unwrap();
            assert_eq!(
                (flat.depths, flat.boundaries),
                (whole(&[4, 4, 2, 0, 4]), vec![0, 4])
            );
        }
        // A valley's depth exactly at the cutoff does not exceed it. Depths 1 0 3 4 4 6: s̄ = 3,
        // σ = 2, and gap 0's depth 1 is s̄ − σ; depths 1 0 6 0 4: s̄ = 11/5, σ = 12/5, and gap 0's
        // depth 1 is s̄ − σ/2.
        let at = tile(&whole(&[5, 6, 3, 2, 2, 0]), 0, 0, Cutoff::Liberal, 1).unwrap();
        assert_eq!(
            (at.depths, at.boundaries),
            (whole(&[1, 0, 3, 4, 4, 6]), vec![5])
        );
        assert_eq!(
            tile(
                &whole(&[5, 6, 3, 2, 2, 0]),
                0,
                0,
                Cutoff::Above(Rational::ZERO),
                1
            )
            .unwrap()
            .boundaries,
            [0, 5]
        );
        let at = tile(&whole(&[5, 6, 2, 4, 0]), 0, 0, Cutoff::Conservative, 1).unwrap();
        assert_eq!(
            (at.depths, at.boundaries),
            (whole(&[1, 0, 6, 0, 4]), vec![2, 4])
        );
        assert_eq!(
            tile(&whole(&[5, 6, 2, 4, 0]), 0, 0, Cutoff::Liberal, 1)
                .unwrap()
                .boundaries,
            [0, 2, 4]
        );
        // No gaps, one gap, a flat line: no boundary.
        for v in [&[][..], &[3][..], &[2, 2, 2][..]] {
            assert!(tile(&whole(v), 2, 3, Cutoff::Liberal, 1)
                .unwrap()
                .boundaries
                .is_empty());
        }
        assert!(matches!(
            tile(&scores, 3, 1, Cutoff::Liberal, 1),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            tile(&scores, 2, 1, Cutoff::Liberal, 0),
            Err(Error::OutsideDomain { .. })
        ));
        let huge = whole(&[i128::MAX / 2, 0, i128::MAX / 2]);
        assert!(matches!(
            tile(&huge, 0, 0, Cutoff::Liberal, 1),
            Err(Error::Overflow { .. })
        ));
    }

    #[test]
    fn tile_keeps_its_laws_on_every_scores() {
        let mut seed = Seed(72).stream("scores");
        for _ in 0..400 {
            let n = seed.below(30).unwrap() as usize;
            let scores: Vec<i128> = (0..n).map(|_| seed.below(65537).unwrap() as i128).collect();
            let (width, rounds) = (
                2 * seed.below(3).unwrap() as usize,
                seed.below(3).unwrap() as usize,
            );
            let min_apart = 1 + seed.below(4).unwrap() as usize;
            let at = Rational::integer(seed.below(40000).unwrap() as i128);
            let three = Rational::integer(3);
            for cutoff in [Cutoff::Liberal, Cutoff::Conservative, Cutoff::Above(at)] {
                let t = tile(&whole(&scores), width, rounds, cutoff, min_apart).unwrap();
                let s = &t.smoothed;
                // Climbed again, one step at a time: the scores rise somewhere before they fall.
                let rises = |b: usize, step: &dyn Fn(usize) -> Option<usize>| {
                    let mut j = b;
                    while let Some(next) = step(j).filter(|n| s[*n] >= s[j]) {
                        j = next;
                    }
                    s[j] > s[b]
                };
                let floor = |b: usize| {
                    (b == 0 || rises(b, &|j| j.checked_sub(1)))
                        && (b + 1 == s.len() || rises(b, &|j| (j + 1 < s.len()).then_some(j + 1)))
                };
                assert!(t.depths.iter().all(|d| *d >= Rational::ZERO));
                assert!(t
                    .boundaries
                    .iter()
                    .all(|b| t.depths[*b] > Rational::ZERO && floor(*b)));
                assert!(t.boundaries.windows(2).all(|p| p[1] - p[0] >= min_apart));
                // A fixed cutoff with no spacing keeps exactly the floors deeper than it.
                if cutoff == Cutoff::Above(at) && min_apart == 1 {
                    let deeper: Vec<usize> = (0..s.len())
                        .filter(|b| floor(*b) && t.depths[*b] > at && t.depths[*b] > Rational::ZERO)
                        .collect();
                    assert_eq!(t.boundaries, deeper);
                }
                // A positive scale and a shift of every score change no depth's place nor any
                // boundary, a fixed cutoff scaled with them.
                let moved: Vec<i128> = scores.iter().map(|s| 3 * s + 7).collect();
                let scaled = match cutoff {
                    Cutoff::Above(a) => Cutoff::Above(three.checked_mul(&a).unwrap()),
                    other => other,
                };
                let u = tile(&whole(&moved), width, rounds, scaled, min_apart).unwrap();
                assert_eq!(u.boundaries, t.boundaries);
                assert!(u
                    .depths
                    .iter()
                    .zip(&t.depths)
                    .all(|(a, b)| *a == three.checked_mul(b).unwrap()));
                // The conservative cutoff keeps no candidate the liberal one drops.
                if cutoff == Cutoff::Conservative && min_apart == 1 {
                    let lc = tile(&whole(&scores), width, rounds, Cutoff::Liberal, 1).unwrap();
                    assert!(t.boundaries.iter().all(|b| lc.boundaries.contains(b)));
                }
            }
        }
    }
}

#[cfg(test)]
mod punkt_tests {
    use super::*;

    fn splitter() -> Splitter {
        Splitter::read(
            "splitter\nterminators . ! ?\nclosers \" ' ) ]\nopeners \" ' ( [\nabbreviations etc\n\
             initials no\nlist-markers\napostrophes '\njoiners . ,",
        )
        .expect("a splitter")
    }

    /// Kiss & Strunk 2006, Table 2: the type, its tokens with and without a final full stop, the
    /// revised log λ and the scaled one, as printed.
    const TABLE_2: [(&str, u64, u64, f64, f64); 14] = [
        ("n.h", 5, 0, 28.08, 7.60),
        ("u.s.a", 5, 0, 28.08, 4.19),
        ("alex", 8, 2, 26.75, 0.03),
        ("ounces", 4, 0, 22.46, 0.06),
        ("a.g", 4, 0, 22.46, 6.08),
        ("ga", 4, 0, 22.46, 3.04),
        ("vt", 4, 0, 22.46, 3.04),
        ("ore", 5, 1, 18.99, 0.32),
        ("1990s", 5, 1, 18.99, 0.26),
        ("mo", 8, 3, 17.67, 0.30),
        ("m.j", 3, 0, 16.85, 4.56),
        ("depositor", 3, 0, 16.85, 0.00),
        ("reps", 3, 0, 16.85, 0.31),
        ("u.n", 3, 0, 16.85, 4.56),
    ];

    /// The table's rows in a fold of the sample's 351,529 tokens (their §3). The table does not
    /// give the tokens with a full stop: 20,993 to 20,996 fit its printed values, and no other
    /// count does.
    fn table_2(fold: &mut PunktFold) {
        let (mut with, mut both) = (0, 0);
        for (w, k, c, _, _) in TABLE_2 {
            fold.add_counts(w, k, c).expect("a row");
            with += k;
            both += k + c;
        }
        let rest = 20_994 - with;
        fold.add_counts(&"a".repeat(40), rest, 0).expect("the rest");
        fold.add_tokens(351_529 - both - rest).expect("the rest");
    }

    #[test]
    fn the_two_constants_lie_between_their_doubles() {
        assert_eq!(LN_2_BELOW.to_bits(), 0x3FE6_2E42_FEFA_39EF);
        assert_eq!(INV_E_BELOW.to_bits(), 0x3FD7_8B56_362C_EF37);
        let mantissa = |x: f64| u128::from((x.to_bits() & ((1 << 52) - 1)) | (1 << 52));
        // In units of 2^-100. ln 2 = Σ 1/(k·2^k): each of 100 terms floored, so their sum is
        // less than 100 units low, and the terms left out come to less than one.
        let one = 1u128 << 100;
        let low: u128 = (1..=100u32).map(|k| (one >> k) / u128::from(k)).sum();
        // 1/2 ≤ ln 2 < 1, so the double is its mantissa over 2^53.
        let m = mantissa(LN_2_BELOW);
        assert!(m << 47 < low && low + 101 < (m + 1) << 47);
        // 1/e = Σ (−1)^k/k!: the terms to k = 30, each floored, the 16 even ones and the 15 odd
        // ones summed apart; the terms left out come to less than 1/31!, far below one unit.
        let (mut even, mut odd, mut term) = (0u128, 0u128, one);
        for k in 0..=30u32 {
            if k > 0 {
                term /= u128::from(k);
            }
            if k.is_multiple_of(2) {
                even += term;
            } else {
                odd += term;
            }
        }
        // 1/4 ≤ 1/e < 1/2, so the double is its mantissa over 2^54.
        let m = mantissa(INV_E_BELOW);
        assert!(m << 46 < even - odd - 16 && even - odd + 17 < (m + 1) << 46);
    }

    #[test]
    fn the_papers_table_by_its_equations() {
        let mut fold = PunktFold::new(&splitter());
        table_2(&mut fold);
        let types = fold.result().expect("the types");
        assert_eq!((types.tokens(), types.periods()), (351_529, 20_994));
        assert_eq!(types.types().len(), 15);
        let near = |i: Interval, v: f64| v - 0.005 < i.lo() && i.hi() < v + 0.005;
        for (w, k, c, lambda, scaled) in TABLE_2 {
            let t = types.types().iter().find(|t| t.word() == w);
            let t = t.expect("the row");
            assert_eq!((t.with_period(), t.without_period()), (k, c));
            assert_eq!(t.length() + t.internal(), w.chars().count() as u64);
            assert!(near(t.log_lambda(), lambda), "{w}: {}", t.log_lambda());
            // `1990s` is printed 0.26. Its printed counts give 0.0256 by eq. 9 to 11.
            let scaled = if w == "1990s" { 0.0256 } else { scaled };
            assert!(near(t.score(), scaled), "{w}: {}", t.score());
            for i in [t.log_lambda(), t.score()] {
                assert!(i.lo() > 0.0 && i.hi() - i.lo() < 1e-12 * i.hi(), "{w}: {i}");
            }
        }
        // Eq. 12 as printed. `mo` is printed 0.30 and drawn above the table's line; its counts
        // give 0.2989, which is below 3/10.
        assert_eq!(
            types.abbreviations(),
            ["a.g", "ga", "m.j", "n.h", "ore", "reps", "u.n", "u.s.a", "vt"]
        );
        assert_eq!(types.undecided(), 0);
        let mo = types.types().iter().find(|t| t.word() == "mo");
        let mo = mo.expect("the row");
        assert_eq!(mo.verdict(), PunktVerdict::Ordinary);
        assert!(0.2988 < mo.score().lo() && mo.score().hi() < 0.2989);
    }

    #[test]
    fn a_tokens_core_case_by_case() {
        let core = |t: &str| punkt_core(t, '.');
        let is = |t: &str, stops: usize| Some((t.to_string(), stops));
        assert_eq!(core("Dr."), is("dr", 1));
        assert_eq!(core("\"(e.g.,"), is("e.g", 1));
        assert_eq!(core("U.S.A.)"), is("u.s.a", 1));
        assert_eq!(core("Inc.,"), is("inc", 1));
        assert_eq!(core("end.\"."), is("end", 1));
        assert_eq!(core("end?"), is("end", 0));
        assert_eq!(core("3.5"), is("3.5", 0));
        assert_eq!(core("o'clock"), is("o'clock", 0));
        assert_eq!(core("wait..."), is("wait", 3));
        assert_eq!(core("ΣΟΦΟΣ."), is("σοφοσ", 1));
        // Any character Unicode calls alphanumeric bounds a core: a fraction, a superscript.
        assert_eq!(core("(½)"), is("½", 0));
        assert_eq!(core("x²."), is("x²", 1));
        assert_eq!(core("..."), None);
        assert_eq!(core("—"), None);
        assert_eq!(core(""), None);
        // Another full stop: the splitter's first terminator, here the ideographic one.
        assert_eq!(punkt_core("第一。", '。'), is("第一", 1));
        assert_eq!(punkt_core("第一。", '.'), is("第一", 0));
    }

    #[test]
    fn a_text_counted_and_the_folds_law() {
        let s = splitter();
        let a = "He said: \"Wait... no.\" (See p. 5, etc.) — Yes!";
        let b = "No. 5 was etc. and so on.\n\nP. 7.";
        let mut fold = PunktFold::new(&s);
        fold.add(a).expect("counted");
        // he said wait… no. see p. 5 etc. yes: the dash is no token, the ellipsis no type's.
        assert_eq!((fold.tokens(), fold.distinct()), (9, 8));
        let paper = (Rational::new(99, 100), Rational::new(3, 10));
        assert_eq!((Ok(fold.alternative()), Ok(fold.threshold())), paper);
        let types = fold.result().expect("the types");
        assert_eq!(types.periods(), 3);
        let words: Vec<&str> = types.types().iter().map(PunktType::word).collect();
        assert_eq!(words, ["etc", "no", "p"]);
        // The fold of two texts is the fold of both, however they are joined or merged.
        fold.add(b).expect("counted");
        let whole = punkt_types(&s, &format!("{a}\n\n{b}")).expect("the types");
        assert_eq!(fold.result().expect("the types"), whole);
        let (mut left, mut right) = (PunktFold::new(&s), PunktFold::new(&s));
        left.add(a).expect("counted");
        right.add(b).expect("counted");
        left.merge(&right).expect("merged");
        assert_eq!(left, fold);
        // `no` and `No.`, `p.` and `P.` are one type each.
        let no = whole.types().iter().find(|t| t.word() == "no");
        let no = no.expect("a candidate");
        assert_eq!((no.with_period(), no.without_period()), (2, 0));
        assert_eq!((whole.tokens(), whole.periods()), (18, 8));
        // A text of no tokens counts nothing.
        let mut empty = PunktFold::new(&s);
        empty.add(" \n\t — ... ").expect("counted");
        assert_eq!((empty.tokens(), empty.distinct()), (0, 0));
        assert!(empty.result().expect("the types").types().is_empty());
    }

    #[test]
    fn the_three_verdicts_exactly() {
        let s = splitter();
        let alt = Rational::new(99, 100).expect("99/100");
        let mut paper = PunktFold::new(&s);
        table_2(&mut paper);
        let types = paper.result().expect("the types");
        let ore = types.types().iter().find(|t| t.word() == "ore");
        let score = ore.expect("the row").score();
        assert!(score.lo() < score.hi());
        let verdict = |threshold: f64| {
            let threshold = Rational::from_f64(threshold).expect("a double");
            let mut fold = PunktFold::with(&s, alt, threshold).expect("a fold");
            table_2(&mut fold);
            let types = fold.result().expect("the types");
            assert_eq!(types.threshold(), threshold);
            let ore = types.types().iter().find(|t| t.word() == "ore");
            (ore.expect("the row").verdict(), types.undecided())
        };
        // At the low end the score is proved to reach the threshold; above the high end it is
        // proved below; and from just above the low end to the high end neither is proved.
        assert_eq!(verdict(score.lo()), (PunktVerdict::Abbreviation, 0));
        assert_eq!(verdict(next_up(score.lo())), (PunktVerdict::Undecided, 1));
        assert_eq!(verdict(score.hi()), (PunktVerdict::Undecided, 1));
        assert_eq!(verdict(next_up(score.hi())), (PunktVerdict::Ordinary, 0));
        assert_eq!(PunktVerdict::Undecided.name(), "undecided");
        // A threshold of any sign: every candidate reaches one far below 0.
        let mut all = PunktFold::with(&s, alt, Rational::integer(-1_000_000)).expect("a fold");
        table_2(&mut all);
        let all = all.result().expect("the types");
        assert_eq!(all.abbreviations().len(), all.types().len());
        // Another alternative moves the ratio: at 1/2, `n.h` is 10·ln((1/2)/p0), not 10·ln(0.99/p0).
        let half = Rational::new(1, 2).expect("1/2");
        let mut fold = PunktFold::with(&s, half, types.threshold()).expect("a fold");
        table_2(&mut fold);
        let other = fold.result().expect("the types");
        assert_eq!(other.alternative(), half);
        let nh = other.types().iter().find(|t| t.word() == "n.h");
        let lambda = nh.expect("the row").log_lambda();
        assert!(21.24 < lambda.lo() && lambda.hi() < 21.26, "{lambda}");
    }

    #[test]
    fn a_logarithm_that_is_exact_adds_no_width() {
        let s = splitter();
        // 99 of 100 tokens end in a full stop: p0 is the alternative itself, both logarithms
        // are of 1, and the ratio and the score are 0, exactly.
        let mut fold = PunktFold::new(&s);
        fold.add_counts("ab", 50, 1).expect("counted");
        fold.add_counts("cd", 49, 0).expect("counted");
        let types = fold.result().expect("the types");
        assert_eq!((types.tokens(), types.periods()), (100, 99));
        for t in types.types() {
            let (ratio, score) = (t.log_lambda(), t.score());
            assert_eq!((ratio.lo(), ratio.hi()), (0.0, 0.0), "{}", t.word());
            assert_eq!((score.lo(), score.hi()), (0.0, 0.0), "{}", t.word());
            assert_eq!(t.verdict(), PunktVerdict::Ordinary);
        }
        // An alternative of 1/2 and one token in four with a full stop: the logarithm is of 1/2,
        // which is exact, so the ratio is 2·ln 2 and only ln 2's two doubles widen it.
        let half = Rational::new(1, 2).expect("1/2");
        let mut fold = PunktFold::with(&s, half, half).expect("a fold");
        fold.add_counts("x", 1, 0).expect("counted");
        fold.add_tokens(3).expect("counted");
        let types = fold.result().expect("the types");
        let ratio = types.types()[0].log_lambda();
        assert!(ratio.lo() <= 2.0 * LN_2_BELOW && 2.0 * next_up(LN_2_BELOW) <= ratio.hi());
        assert!(ratio.hi() - ratio.lo() < 2e-15, "{ratio}");
        // One in three: the logarithm of 2/3 is not exact, and its two units show.
        let mut fold = PunktFold::with(&s, half, half).expect("a fold");
        fold.add_counts("x", 1, 0).expect("counted");
        fold.add_tokens(2).expect("counted");
        let types = fold.result().expect("the types");
        let ratio = types.types()[0].log_lambda();
        assert!(ratio.hi() - ratio.lo() > 5e-15, "{ratio}");
    }

    #[test]
    fn what_a_fold_refuses() {
        let s = splitter();
        let third = Rational::new(1, 3).expect("1/3");
        for alt in [
            Rational::ZERO,
            Rational::ONE,
            Rational::integer(-1),
            Rational::integer(2),
        ] {
            let r = PunktFold::with(&s, alt, third);
            assert!(matches!(r, Err(Error::OutsideDomain { .. })), "{alt}");
        }
        // Every threshold is taken: each lies between two adjacent doubles or is one, however
        // small, so a score is compared with it exactly. The doubles around the last one here
        // are no exact numbers of this crate, and it is taken as the others are.
        let half = Rational::new(1, 2).expect("1/2");
        let fine = Rational::new(1, 3 << 100).expect("a small third");
        for held in [
            third,
            Rational::integer(-7),
            Rational::new(1, 1 << 100).expect("2^-100"),
            fine,
        ] {
            let mut fold = PunktFold::with(&s, half, held).expect("a fold");
            assert_eq!(fold.threshold(), held);
            // One token in four ends in a full stop: the ratio is 2·ln 2, above every one of
            // them but the first, since the score is 2·ln 2 / e, about 0.51.
            fold.add_counts("x", 1, 0).expect("counted");
            fold.add_tokens(3).expect("counted");
            let types = fold.result().expect("the types");
            assert_eq!(types.types()[0].verdict(), PunktVerdict::Abbreviation);
        }
        let mut fold =
            PunktFold::with(&s, half, Rational::new(52, 100).expect("0.52")).expect("a fold");
        fold.add_counts("x", 1, 0).expect("counted");
        fold.add_tokens(3).expect("counted");
        let types = fold.result().expect("the types");
        assert_eq!(types.types()[0].verdict(), PunktVerdict::Ordinary);
        let mut fold = PunktFold::new(&s);
        for word in ["", "a b", "Dr", "dr.", ".", "a\tb"] {
            let r = fold.add_counts(word, 1, 0);
            assert!(matches!(r, Err(Error::OutsideDomain { .. })), "{word}");
        }
        assert_eq!((fold.tokens(), fold.distinct()), (0, 0));
        // Folds that differ do not merge.
        let other = PunktFold::with(&s, third, third).expect("a fold");
        assert!(matches!(
            fold.merge(&other),
            Err(Error::OutsideDomain { .. })
        ));
        let ideographic = Splitter::read(
            "splitter\nterminators 。\nclosers\nopeners\nabbreviations\ninitials no\n\
             list-markers\napostrophes\njoiners",
        )
        .expect("a splitter");
        assert!(fold.merge(&PunktFold::new(&ideographic)).is_err());
    }

    #[test]
    fn counts_at_the_ends_of_u64() {
        let s = splitter();
        let overflow = |r: Result<(), Error>| matches!(r, Err(Error::Overflow { .. }));
        let mut fold = PunktFold::new(&s);
        assert!(overflow(fold.add_counts("x", u64::MAX, 1)));
        fold.add_counts("x", u64::MAX, 0).expect("counted");
        let full = fold.clone();
        // Every count is at its end: nothing more is counted, and nothing changes.
        assert!(overflow(fold.add_counts("y", 1, 0)));
        assert!(overflow(fold.add_counts("y", 0, 1)));
        assert!(overflow(fold.add_tokens(1)));
        assert!(overflow(fold.add("one more.")));
        assert!(overflow(fold.merge(&full)));
        assert_eq!(fold, full);
        // What counts no token is still taken.
        fold.add(" — ").expect("no token");
        fold.add_tokens(0).expect("no token");
        assert_eq!(fold, full);
        // Every token ends in a full stop, so p0 = 1 and the ratio is below 0: ordinary.
        let types = fold.result().expect("the types");
        let x = &types.types()[0];
        assert_eq!(
            (x.with_period(), x.verdict()),
            (u64::MAX, PunktVerdict::Ordinary)
        );
        assert!(x.log_lambda().hi() < -1e17 && x.score().hi() < 0.0);
        // One token with a full stop among 2^64 − 2 without: the penalty takes the score to 0.
        let mut fold = PunktFold::new(&s);
        fold.add_counts("ab", 1, u64::MAX - 1).expect("counted");
        let types = fold.result().expect("the types");
        let ab = &types.types()[0];
        assert!(ab.log_lambda().hi() < -1e20);
        assert!(ab.score().lo() < 0.0 && ab.score().hi() == 0.0);
        assert_eq!(ab.verdict(), PunktVerdict::Ordinary);
        // A type of length 1 is never penalised, whatever lacks its full stop.
        let mut fold = PunktFold::new(&s);
        fold.add_counts("a", 1 << 40, 1 << 20).expect("counted");
        fold.add_tokens(1 << 60).expect("counted");
        let types = fold.result().expect("the types");
        assert_eq!(types.abbreviations(), ["a"]);
        // A long type: e^(−length) leaves the doubles past 745, and the score is enclosed still.
        for length in [700, 745, 746, 5000] {
            let mut fold = PunktFold::new(&s);
            fold.add_counts(&"a".repeat(length), 1 << 30, 0)
                .expect("counted");
            fold.add_tokens(1 << 40).expect("counted");
            let types = fold.result().expect("the types");
            let t = &types.types()[0];
            assert_eq!(
                (t.length(), t.verdict()),
                (length as u64, PunktVerdict::Ordinary)
            );
            assert!(t.log_lambda().lo() > 1e9);
            assert!(
                t.score().lo() >= 0.0 && t.score().hi() > 0.0,
                "{}",
                t.score()
            );
            assert_eq!(
                t.score().lo() == 0.0,
                length > 730,
                "{length}: {}",
                t.score()
            );
        }
        // Many internal full stops.
        let mut fold = PunktFold::new(&s);
        let dotted = "a.".repeat(40) + "a";
        fold.add_counts(&dotted, 3, 0).expect("counted");
        fold.add_tokens(1000).expect("counted");
        let types = fold.result().expect("the types");
        let t = &types.types()[0];
        assert_eq!((t.length(), t.internal()), (41, 40));
    }

    #[test]
    fn a_learnt_list_goes_into_a_splitter() {
        let s = splitter();
        let text = "It cost 5 p.m. rates. At 6 p.m. we left. By 7 p.m. it was dark there";
        let types = punkt_types(&s, text).expect("the types");
        assert_eq!(types.abbreviations(), ["p.m"]);
        // The delivered list, then the learnt ones it lacks, in their order: the union.
        let learnt = s
            .with_abbreviations(&types.abbreviations())
            .expect("a splitter");
        assert!(learnt.text().contains("\nabbreviations etc p.m\n"));
        assert_ne!(learnt.digest(), s.digest());
        assert_eq!(Splitter::read(&learnt.text()).expect("read"), learnt);
        let again = learnt
            .with_abbreviations(&["etc", "p.m", "p.m"])
            .expect("a splitter");
        assert_eq!(again, learnt);
        assert_eq!(s.with_abbreviations::<&str>(&[]).expect("a splitter"), s);
        // What the list changes: "p.m." before a capital no longer ends a sentence.
        let cut = "We met at 6 p.m. Monday came. Fine.";
        assert_eq!(s.split(cut).sentences().len(), 3);
        assert_eq!(
            learnt.split(cut).sentences(),
            ["We met at 6 p.m. Monday came.", "Fine."]
        );
        // Each one is checked as a splitter's text is.
        for bad in ["Dr", "dr."] {
            let r = s.with_abbreviations(&[bad]);
            assert!(matches!(r, Err(Error::GrammarError { .. })), "{bad}");
        }
        for bad in ["", "a b", "a\nb"] {
            let r = s.with_abbreviations(&[bad]);
            assert!(matches!(r, Err(Error::OutsideDomain { .. })), "{bad:?}");
        }
    }

    #[test]
    fn seeded_texts_keep_the_folds_law_and_give_lists_a_splitter_takes() {
        use crate::ground::seed::Seed;
        let s = splitter();
        // Letters of two cases and three scripts, digits, both kinds of space, and the marks a
        // core holds or sheds; the full stop often, so that candidates are many.
        let alphabet: Vec<char> = "aB.c .d\n. \"()[],?!1é.Σ-'…。—\u{a0}. x".chars().collect();
        let n = alphabet.len() as u64;
        let mut seed = Seed(73).stream("punkt");
        // A threshold far below 0: every candidate is learnt, whatever its score.
        let alt = Rational::new(99, 100).expect("99/100");
        let low = Rational::integer(-1_000_000);
        let mut learnt_in_all = 0;
        for _ in 0..300 {
            let length = seed.below(120).expect("a length");
            let text: String = (0..length)
                .map(|_| alphabet[seed.below(n).expect("a draw") as usize])
                .collect();
            let whole = PunktFold::with(&s, alt, low).and_then(|mut fold| {
                fold.add(&text)?;
                Ok(fold)
            });
            let whole = whole.expect("counted");
            // Line by line, and merged from two halves cut at a space: the same fold.
            let mut lines = PunktFold::with(&s, alt, low).expect("a fold");
            for line in text.split('\n') {
                lines.add(line).expect("counted");
            }
            assert_eq!(lines, whole, "{text:?}");
            if let Some(cut) = text.find(' ') {
                let mut left = PunktFold::with(&s, alt, low).expect("a fold");
                let mut right = left.clone();
                left.add(&text[..cut]).expect("counted");
                right.add(&text[cut..]).expect("counted");
                left.merge(&right).expect("merged");
                assert_eq!(left, whole, "{text:?}");
            }
            // The counts add up, every score is enclosed in order, and the list goes in.
            let types = whole.result().expect("the types");
            let with: u64 = types.types().iter().map(PunktType::with_period).sum();
            assert_eq!(with, types.periods());
            assert!(types.periods() <= types.tokens());
            for t in types.types() {
                assert!(t.with_period() >= 1 && t.length() >= 1, "{text:?}");
                assert!(t.score().lo() <= t.score().hi());
                assert_eq!(t.verdict(), PunktVerdict::Abbreviation);
            }
            let list = types.abbreviations();
            assert_eq!(list.len(), types.types().len());
            let learnt = s
                .with_abbreviations(&list)
                .expect("a splitter takes the list");
            assert_eq!(Splitter::read(&learnt.text()).expect("read"), learnt);
            learnt_in_all += list.len();
        }
        // The seed fixes the texts, so the count is the same everywhere.
        assert_eq!(learnt_in_all, 236);
    }
}

#[cfg(test)]
mod dunning_tests {
    use super::*;
    use crate::ground::seed::Seed;
    use std::cmp::Ordering;

    /// Dunning 1993, Table 2: `−2 log λ` as printed, then the bigram's four counts, `k(AB)`,
    /// `k(A¬B)`, `k(¬AB)` and `k(¬A¬B)`. All 56 rows the table prints, of 31,777 bigrams each.
    const TABLE_2: [(f64, u64, u64, u64, u64); 56] = [
        (270.72, 110, 2442, 111, 29114),
        (263.90, 29, 13, 123, 31612),
        (256.84, 31, 23, 139, 31584),
        (167.23, 10, 0, 3, 31764),
        (157.21, 76, 104, 2476, 29121),
        (157.03, 16, 16, 51, 31694),
        (146.80, 9, 0, 5, 31763),
        (115.02, 16, 0, 865, 30896),
        (104.53, 10, 9, 41, 31717),
        (100.96, 8, 2, 27, 31740),
        (98.72, 12, 111, 14, 31640),
        (95.29, 8, 5, 24, 31740),
        (94.50, 10, 93, 6, 31668),
        (91.40, 12, 111, 21, 31633),
        (81.55, 10, 45, 35, 31687),
        (76.30, 5, 13, 0, 31759),
        (73.35, 16, 2536, 1, 29224),
        (68.96, 6, 2, 45, 31724),
        (68.61, 24, 43, 1316, 30394),
        (61.61, 3, 0, 0, 31774),
        (60.77, 6, 92, 2, 31677),
        (57.44, 4, 11, 1, 31761),
        (57.44, 4, 11, 1, 31761),
        (57.14, 13, 7, 1327, 30430),
        (53.98, 4, 1, 18, 31754),
        (53.65, 4, 13, 2, 31758),
        (52.33, 7, 61, 27, 31682),
        (52.30, 5, 9, 25, 31738),
        (49.79, 4, 61, 0, 31712),
        (48.94, 9, 12, 429, 31327),
        (48.85, 13, 1327, 12, 30425),
        (48.80, 9, 4, 872, 30892),
        (47.84, 4, 41, 1, 31731),
        (47.20, 8, 27, 157, 31585),
        (46.38, 10, 472, 20, 31275),
        (45.53, 4, 18, 6, 31749),
        (44.36, 7, 0, 1333, 30437),
        (43.93, 5, 18, 33, 31721),
        (43.61, 19, 50, 1321, 30387),
        (43.35, 20, 2532, 25, 29200),
        (43.07, 6, 875, 0, 30896),
        (43.06, 3, 1, 10, 31763),
        (41.69, 3, 29, 0, 31745),
        (41.67, 3, 1, 13, 31760),
        (40.68, 4, 5, 40, 31728),
        (39.23, 9, 5, 1331, 30432),
        (39.20, 5, 40, 25, 31707),
        (38.87, 2, 0, 1, 31774),
        (38.79, 3, 0, 48, 31726),
        (38.51, 3, 23, 1, 31750),
        (38.46, 4, 2, 98, 31673),
        (38.28, 3, 12, 3, 31759),
        (38.14, 6, 4, 432, 31335),
        (37.20, 6, 41, 70, 31660),
        (37.15, 2, 0, 2, 31773),
        (36.98, 3, 10, 5, 31759),
    ];

    /// Kiss & Strunk 2006, Table 1: the word after a sentence boundary, its count, the pair's,
    /// `log λ` as printed, and whether it follows a boundary more often than any token does.
    const TABLE_1: [(&str, u64, u64, f64, bool); 4] = [
        ("ist", 9_758, 182, 169.8390, false),
        ("zu", 7_643, 71, 298.8915, false),
        ("dennoch", 231, 80, 221.4709, true),
        ("erstens", 38, 21, 82.1377, true),
    ];

    #[test]
    fn dunnings_table_2_is_enclosed_as_printed_and_the_same_with_rows_and_columns_exchanged() {
        for (printed, ab, a_not_b, not_a_b, neither) in TABLE_2 {
            assert_eq!(ab + a_not_b + not_a_b + neither, 31_777, "{printed}");
            // B after A against B after anything else, and A before B against A before anything else.
            let by_rows =
                log_likelihood(ab, ab + a_not_b, not_a_b, not_a_b + neither).expect("a row");
            let by_columns =
                log_likelihood(ab, ab + not_a_b, a_not_b, a_not_b + neither).expect("a row");
            for found in [by_rows, by_columns] {
                let ratio = found.ratio();
                assert!((ratio.lo() - printed).abs() < 0.005, "{printed}: {ratio}");
                assert!((ratio.hi() - printed).abs() < 0.005, "{printed}: {ratio}");
                assert!(
                    ratio.lo() > 0.0 && ratio.hi() - ratio.lo() < 1e-9,
                    "{printed}: {ratio}"
                );
                assert_eq!(found.ordering(), Ordering::Greater, "{printed}");
                assert_eq!(found.reaches(&Rational::new(788, 100).unwrap()), Some(true));
            }
            // The two readings of the table are one number: their intervals meet.
            let (rows, columns) = (by_rows.ratio(), by_columns.ratio());
            assert!(
                rows.lo() <= columns.hi() && columns.lo() <= rows.hi(),
                "{printed}"
            );
            assert_eq!(
                by_rows.counts(),
                (ab, ab + a_not_b, not_a_b, not_a_b + neither)
            );
        }
    }

    #[test]
    fn kiss_and_strunks_table_1_by_a_pairs_counts_and_which_way_each_word_leans() {
        // Their text gives N = 847,206 and their Table 7 gives 847,207 for the same corpus. With
        // the second, three ratios are as printed to four places and `erstens` is 82.1378 where
        // the table prints 82.1377; with the first only `erstens` is as printed.
        let (boundaries, tokens) = (35_775, 847_207);
        for (word, second, pair, printed, attracted) in TABLE_1 {
            let found = pair_likelihood(pair, boundaries, second, tokens).expect(word);
            assert_eq!(
                found.counts(),
                (pair, boundaries, second - pair, tokens - boundaries),
                "{word}"
            );
            let ratio = found.ratio();
            assert!((ratio.lo() - printed).abs() < 0.00011, "{word}: {ratio}");
            assert!(ratio.hi() - ratio.lo() < 1e-8, "{word}: {ratio}");
            // Their eq. 7, C(w1, w2)/C(w1) > C(w2)/N, is the first proportion above the second.
            let eq_7 =
                u128::from(pair) * u128::from(tokens) > u128::from(second) * u128::from(boundaries);
            assert_eq!(eq_7, attracted, "{word}");
            let leans = if attracted {
                Ordering::Greater
            } else {
                Ordering::Less
            };
            assert_eq!(found.ordering(), leans, "{word}");
            // All four pass the threshold of 30 they set for a sentence starter: only the
            // ordering tells the two kinds apart.
            assert_eq!(found.reaches(&Rational::integer(30)), Some(true), "{word}");
        }
        let erstens = pair_likelihood(21, boundaries, 38, tokens).unwrap().ratio();
        assert!(
            erstens.lo() > 82.13775 && erstens.hi() < 82.13777,
            "{erstens}"
        );
    }

    #[test]
    fn equal_proportions_are_exactly_0_and_a_logarithm_that_is_exact_adds_no_width() {
        for (k1, n1, k2, n2) in [
            (1, 2, 2, 4),
            (0, 5, 0, 9),
            (7, 7, 3, 3),
            (u64::MAX, u64::MAX, 1, 1),
            (1 << 62, 1 << 63, 3, 6),
        ] {
            let found = log_likelihood(k1, n1, k2, n2).expect("counts");
            let ratio = found.ratio();
            assert_eq!((ratio.lo(), ratio.hi()), (0.0, 0.0), "{k1} {n1} {k2} {n2}");
            assert_eq!(found.ordering(), Ordering::Equal);
            assert_eq!(found.reaches(&Rational::ZERO), Some(true));
            assert_eq!(
                found.reaches(&Rational::new(1, 1 << 100).unwrap()),
                Some(false)
            );
        }
        // All of 1 against none of 1: p = 1/2, each logarithm is of 2, and −2 log λ = 4·ln 2,
        // widened only by ln 2's two doubles and one product.
        let found = log_likelihood(1, 1, 0, 1).expect("counts");
        let ratio = found.ratio();
        assert!(ratio.lo() <= 4.0 * LN_2_BELOW && 4.0 * next_up(LN_2_BELOW) <= ratio.hi());
        assert!(ratio.hi() - ratio.lo() < 4e-15, "{ratio}");
        assert_eq!(found.ordering(), Ordering::Greater);
        // One of 3 against none of 3: the logarithms are of 2, of 4/5 and of 6/5, and the two
        // that are not exact show.
        let ratio = log_likelihood(1, 3, 0, 3).expect("counts").ratio();
        assert!(ratio.hi() - ratio.lo() > 2e-14, "{ratio}");
    }

    #[test]
    fn the_ratio_is_the_same_whichever_binomial_comes_first_and_never_below_0() {
        let mut s = Seed(20_261_223).stream("test.dunning.symmetry");
        let mut positive = 0;
        for _ in 0..3000 {
            let top = [10, 1000, 1_000_000, 1 << 32, 1 << 62][s.below(5).unwrap() as usize];
            let (n1, n2) = (1 + s.below(top).unwrap(), 1 + s.below(top).unwrap());
            let pick = |s: &mut crate::ground::seed::Stream, n: u64| match s.below(4).unwrap() {
                0 => 0,
                1 => n,
                _ => s.below(n + 1).unwrap(),
            };
            let (k1, k2) = (pick(&mut s, n1), pick(&mut s, n2));
            let found = log_likelihood(k1, n1, k2, n2).expect("counts below 2^63 always answer");
            let other = log_likelihood(k2, n2, k1, n1).expect("the other way round");
            // The same four terms in another order: the same whole numbers, the same doubles.
            assert_eq!(found.ratio(), other.ratio(), "{k1} {n1} {k2} {n2}");
            assert_eq!(found.ordering(), other.ordering().reverse());
            let ratio = found.ratio();
            assert!(ratio.lo() >= 0.0 && ratio.lo() <= ratio.hi());
            let exact = u128::from(k1) * u128::from(n2) == u128::from(k2) * u128::from(n1);
            assert_eq!(exact, (ratio.lo(), ratio.hi()) == (0.0, 0.0));
            assert_eq!(exact, found.ordering() == Ordering::Equal);
            if !exact {
                positive += 1;
                assert!(ratio.hi() > 0.0);
                // About (n1 + n2)·10^-14 wide, and a few units in the last place more.
                let wide = (n1 as f64 + n2 as f64) * 1e-14 + ratio.hi() * 1e-15;
                assert!(
                    ratio.hi() - ratio.lo() <= wide,
                    "{k1} {n1} {k2} {n2}: {ratio}"
                );
            }
        }
        assert!(positive > 2000, "{positive}");
    }

    #[test]
    fn a_threshold_is_reached_below_or_inside_the_interval() {
        let found = log_likelihood(110, 2552, 111, 29_225).expect("the swiss");
        let ratio = found.ratio();
        let (lo, hi) = (
            Rational::from_f64(ratio.lo()).unwrap(),
            Rational::from_f64(ratio.hi()).unwrap(),
        );
        let above = Rational::from_f64(next_up(ratio.hi())).unwrap();
        let between = Rational::from_f64(next_up(ratio.lo())).unwrap();
        assert!(ratio.lo() < ratio.hi());
        assert_eq!(found.reaches(&lo), Some(true));
        assert_eq!(found.reaches(&between), None);
        assert_eq!(found.reaches(&hi), None);
        assert_eq!(found.reaches(&above), Some(false));
        assert_eq!(found.reaches(&Rational::integer(-1)), Some(true));
        assert_eq!(
            found.reaches(&Rational::new(1, 3 << 100).unwrap()),
            Some(true)
        );
        assert_eq!(found.reaches(&Rational::integer(i128::MAX)), Some(false));
    }

    #[test]
    fn what_the_ratio_refuses() {
        let outside = |r: Result<LogLikelihood, Error>| {
            assert!(
                matches!(r, Err(Error::OutsideDomain { operation, .. }) if operation == OP_DUNNING),
                "{r:?}"
            );
        };
        outside(log_likelihood(0, 0, 1, 2));
        outside(log_likelihood(1, 2, 0, 0));
        outside(log_likelihood(3, 2, 1, 2));
        outside(log_likelihood(1, 2, 3, 2));
        // A pair counted more often than either word, words more often than the tokens, a first
        // word that never occurs, and one that is every token.
        outside(pair_likelihood(5, 4, 9, 100));
        outside(pair_likelihood(5, 9, 4, 100));
        outside(pair_likelihood(1, 101, 2, 100));
        outside(pair_likelihood(1, 60, 50, 100));
        outside(pair_likelihood(0, 0, 3, 100));
        outside(pair_likelihood(100, 100, 100, 100));
        // The ends of u64: an answer, or Overflow where a quotient of two proportions leaves
        // i128. Counts below 2^63 never do (the seeded test above).
        let top = u64::MAX;
        let found = log_likelihood(top, top, 1, top).expect("it fits");
        assert_eq!(found.ordering(), Ordering::Greater);
        assert!(found.ratio().lo() > 1e19, "{}", found.ratio());
        let mut s = Seed(20_261_223).stream("test.dunning.ends");
        let (mut answered, mut refused) = (0, 0);
        for _ in 0..500 {
            let (n1, n2) = (top - s.below(1000).unwrap(), top - s.below(1000).unwrap());
            let (k1, k2) = (s.below(n1).unwrap() | 1, s.below(n2).unwrap() | 1);
            match log_likelihood(k1, n1, k2, n2) {
                Ok(found) => {
                    answered += 1;
                    assert!(found.ratio().lo() >= 0.0);
                }
                Err(Error::Overflow { operation }) => {
                    refused += 1;
                    assert_eq!(operation, OP_DUNNING);
                }
                other => panic!("{other:?}"),
            }
        }
        assert!(
            refused > 0 && answered + refused == 500,
            "{answered} {refused}"
        );
    }
}

#[cfg(test)]
mod punkt_token_tests {
    use super::*;

    const SPLITTER: &str =
        "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\n\
                            initials no\nlist-markers\napostrophes '\njoiners . ,";

    fn splitter() -> Splitter {
        Splitter::read(SPLITTER).expect("a splitter")
    }

    fn context(abbreviations: &[&str], texts: &[&str]) -> PunktContext {
        let mut fold = PunktContextFold::new(&splitter(), abbreviations).expect("a fold");
        for text in texts {
            fold.add(text).expect("counted");
        }
        fold.result().expect("decided")
    }

    /// Each mark as `first>tag:reason`.
    fn shown(marks: &[PunktMark]) -> Vec<String> {
        marks
            .iter()
            .map(|m| {
                format!(
                    "{}>{}:{}",
                    m.first().as_str(),
                    m.tag().as_str(),
                    m.reason().as_str()
                )
            })
            .collect()
    }

    /// Kiss & Strunk's Table 3 as printed: a type, and how often it is written upper-case and
    /// lower-case in all, after a sure sentence boundary, and clearly inside a sentence.
    const TABLE_3: [(&str, [u64; 6]); 6] = [
        ("a", [2229, 34483, 720, 0, 654, 34466]),
        ("across", [2, 129, 1, 0, 0, 129]),
        ("actual", [3, 52, 2, 0, 0, 52]),
        ("ask", [9, 140, 1, 0, 7, 140]),
        ("psychologists", [2, 4, 1, 0, 0, 4]),
        ("smith", [348, 0, 6, 0, 218, 0]),
    ];

    fn table_3(word: &str) -> u8 {
        let row = TABLE_3
            .iter()
            .find(|(w, _)| *w == word)
            .expect("a row of the table")
            .1;
        let bit = |count: u64, bit: u8| if count > 0 { bit } else { 0 };
        bit(row[0], SEEN_UPPER)
            | bit(row[1], SEEN_LOWER)
            | bit(row[4], SEEN_UPPER_INSIDE)
            | bit(row[3], SEEN_LOWER_AFTER)
    }

    #[test]
    fn the_orthographic_heuristic_decides_table_3_as_the_paper_says() {
        use PunktCase::{Lower, Upper};
        use PunktOrthographic::{Boundary, NoBoundary, Undecided};
        // Their text, after Figure 3: `A` undecided, `a` no boundary, `Smith` undecided, `Across`,
        // `Actual` and `Psychologists` a boundary, and the same three in lower case none.
        for (word, case, said) in [
            ("a", Upper, Undecided),
            ("a", Lower, NoBoundary),
            ("smith", Upper, Undecided),
            ("across", Upper, Boundary),
            ("actual", Upper, Boundary),
            ("psychologists", Upper, Boundary),
            ("across", Lower, NoBoundary),
            ("actual", Lower, NoBoundary),
            ("psychologists", Lower, NoBoundary),
            // Not in their text: `Ask` is written upper-case inside a sentence seven times.
            ("ask", Upper, Undecided),
        ] {
            assert_eq!(punkt_orthographic(case, table_3(word)), said, "{word}");
        }
        // Figure 3's last branch: a lower-case token never written upper-case, and written
        // lower-case after a sure boundary, is undecided. A first character with no case always is.
        assert_eq!(
            punkt_orthographic(Lower, SEEN_LOWER | SEEN_LOWER_AFTER),
            Undecided
        );
        for seen in 0..16 {
            assert_eq!(punkt_orthographic(PunktCase::Neither, seen), Undecided);
        }
        // A type never counted: upper-case undecided, lower-case no boundary.
        assert_eq!(punkt_orthographic(Upper, 0), Undecided);
        assert_eq!(punkt_orthographic(Lower, 0), NoBoundary);
    }

    #[test]
    fn table_1s_four_words_are_starters_or_not_as_the_paper_says() {
        // Their Table 1: `<S>` 35,775 times, and each word's count and its count after `<S>`.
        // All four ratios pass 30; only the last two lean the right way (their eq. 7).
        let thirty = Rational::new(30, 1).expect("30");
        for tokens in [847_207u64, 847_206] {
            for (word, count, after, starter) in [
                ("ist", 9_758u64, 182u64, false),
                ("zu", 7_643, 71, false),
                ("dennoch", 231, 80, true),
                ("erstens", 38, 21, true),
            ] {
                let (reached, found) =
                    punkt_tie(after, 35_775, count, tokens, &thirty).expect("a table");
                assert_eq!(reached, Some(starter), "{word}");
                let found = found.expect("a ratio");
                assert_eq!(found.reaches(&thirty), Some(true), "{word}");
                assert_eq!(found.ordering() == Ordering::Greater, starter, "{word}");
            }
        }
        // Counts that make no table are no tie, and no ratio is taken: the first word never
        // occurs, is every token, or the second is left with more tokens than there are.
        for (pair, first, second, tokens) in [(0, 0, 5, 10), (3, 10, 3, 10), (0, 2, 2, 3)] {
            assert_eq!(
                punkt_tie(pair, first, second, tokens, &thirty).expect("no table"),
                (Some(false), None)
            );
        }
    }

    /// A text in which every change of Figure 1 happens, and each by a known heuristic.
    fn figure_1() -> String {
        let mut text = String::new();
        for i in 0..40 {
            // Sure boundaries before `The`, `However` and `It`; `J. Smith` and `12. Juni` as pairs;
            // and `Lee`, a name met often and never after a letter.
            text.push_str(
                "The cat sat with J. Smith and Lee on the mat. However we left it with Lee. ",
            );
            text.push_str(&format!(
                "It rained on the {}. Juni and then stopped. ",
                1 + i % 28
            ));
        }
        text.push_str(
            "We wrote to Acme Inc. about it. We wrote to Acme Inc. The cat sat. \
             They sold pears etc. However we left. He waited... and left. He waited... The cat sat. \
             So it went on ... However we left. We met K. Lee there. See plan B. The cat sat. \
             Take vitamin C. and rest. It rained in 1990. The cat sat. See page 7. and rest. \
             We met Dr. Smith and Dr. Novak",
        );
        text
    }

    #[test]
    fn every_change_of_figure_1_happens_and_by_the_heuristic_that_makes_it() {
        let text = figure_1();
        let context = context(&["inc", "etc", "dr"], &[&text]);
        assert_eq!(context.undecided(), 0);
        let starters: Vec<&str> = context.starters().iter().map(|s| s.0.as_str()).collect();
        assert_eq!(starters, ["however", "it", "the"]);
        assert!(context.is_starter("however") && !context.is_starter("cat"));
        assert!(!context.is_starter("12") && !context.is_starter("nowhere"));
        // Every number is one type, written in no way; a type never counted is not known.
        assert_eq!(context.written("12"), Some([false; 4]));
        assert_eq!(context.written("77777"), context.written("##number##"));
        assert_eq!(context.written("the"), Some([true, true, false, false]));
        assert_eq!(context.written("lee"), Some([true, false, true, false]));
        assert_eq!(context.written(""), None);
        let pairs: Vec<(&str, &str)> = context
            .collocations()
            .iter()
            .map(|c| (c.0.as_str(), c.1.as_str()))
            .collect();
        assert_eq!(pairs, [("##number##", "juni"), ("j", "smith")]);
        let marks = context.marks(&text);
        // The forty rounds: an initial tied to the name after it, two plain sentence ends, an
        // ordinal tied to the month after it, and a plain sentence end.
        let round = [
            "S>A:collocation",
            "S>S:type",
            "S>S:type",
            "S>A:collocation",
            "S>S:type",
        ];
        let all = shown(&marks);
        for (i, mark) in all[..200].iter().enumerate() {
            assert_eq!(mark, round[i % 5], "mark {i}");
        }
        assert_eq!(
            all[200..],
            [
                "A>A:type",          // Inc. about: lower-case, no boundary, nothing to change
                "S>S:type",          // it.
                "A>AS:orthographic", // Inc. The: `the` is lower-case elsewhere, never upper inside
                "S>S:type",          // sat.
                "A>AS:starter",      // etc. However: never lower-case, so undecided; a starter
                "S>S:type",          // left.
                "E>E:type",          // waited... and
                "S>S:type",          // left.
                "E>ES:orthographic", // waited... The
                "S>S:type",          // sat.
                "E>ES:starter",      // an ellipsis standing alone, then However
                "S>S:type",          // left.
                "S>A:initial",       // K. Lee: met once, no collocation; a name, never lower-case
                "S>S:type",          // there.
                "S>S:type", // B. The: a single letter is never made a boundary, nor here an abbreviation
                "S>S:type", // sat.
                "S>A:orthographic", // C. and: lower-case and never after a sure boundary
                "S>S:type", // rest.
                "S>S:type", // 1990. The
                "S>S:type", // sat.
                "S>A:orthographic", // 7. and
                "S>S:type", // rest.
                "A>A:type", // Dr. Smith
                "A>A:type", // Dr. Novak, and no token after it
            ]
        );
        // With numbers not treated as ordinals, a number with a full stop is a word like any other.
        let mut plain = PunktContextFold::with(
            &splitter(),
            &["inc", "etc", "dr"],
            Rational::new(788, 100).expect("7.88"),
            Rational::new(30, 1).expect("30"),
            false,
        )
        .expect("a fold");
        plain.add(&text).expect("counted");
        let plain = plain.result().expect("decided");
        assert!(!plain.ordinals() && context.ordinals());
        let without = shown(&plain.marks(&text));
        let changed: Vec<usize> = (0..all.len()).filter(|i| all[*i] != without[*i]).collect();
        let ordinals: Vec<usize> = (0..40).map(|i| 5 * i + 3).chain([220]).collect();
        assert_eq!(changed, ordinals);
        assert!(changed.iter().all(|i| without[*i] == "S>S:type"));
    }

    #[test]
    fn a_mark_says_where_its_full_stop_stands_and_where_its_token_ends() {
        let text = "Élan «vital». Она сказала: \"Да.\" Он (см. стр. 5) ушёл... ... Конец.";
        let context = context(&["см", "стр"], &[text]);
        let marks = context.marks(text);
        let found: Vec<(&str, &str, &str)> = marks
            .iter()
            .map(|m| {
                (
                    &text[m.stop()..m.stop() + 1],
                    text[..m.end()].rsplit(' ').next().expect("a token"),
                    m.tag().as_str(),
                )
            })
            .collect();
        // `«vital».` has its full stop after a closing mark, not after the core: no mark, as the
        // type stage counts no full stop there.
        assert_eq!(
            found,
            [
                (".", "\"Да.\"", "S"),
                (".", "(см.", "A"),
                (".", "стр.", "A"),
                (".", "ушёл...", "E"),
                (".", "...", "E"),
                (".", "Конец.", "S"),
            ]
        );
        assert!(marks.windows(2).all(|w| w[0].end() <= w[1].stop()));
        // Each stop is a full stop directly after a letter or numeral, or begins an ellipsis.
        for mark in &marks {
            let before = text[..mark.stop()].chars().next_back();
            assert!(
                before.is_some_and(char::is_alphanumeric) || mark.first() == PunktTag::Ellipsis
            );
        }
    }

    #[test]
    fn an_ellipsis_standing_alone_is_what_follows_the_full_stop_before_it_and_says_nothing() {
        // The token after `Inc.`, after `waited...` and after `J.` is an ellipsis standing alone.
        // It has no first letter, so it is evidence of nothing, and the full stop before it keeps
        // the type stage's tag: the word after the ellipsis decides the ellipsis alone.
        let text = "We saw the cat. We wrote to Acme Inc. ... The cat sat. He waited... ... The \
                    cat left. We met J. ... Smith there.";
        let found = context(&["inc"], &[text]);
        assert_eq!(
            shown(&found.marks(text)),
            [
                "S>S:type",          // cat.
                "A>A:type",          // Inc., then an ellipsis standing alone
                "E>ES:orthographic", // ... The
                "S>S:type",          // sat.
                "E>E:type",          // waited..., then an ellipsis standing alone
                "E>ES:orthographic", // ... The
                "S>S:type",          // left.
                "S>S:type", // J., then an ellipsis standing alone: no initial before a name
                "E>E:type", // ... Smith
                "S>S:type", // there.
            ]
        );
        // Without the ellipsis between them, the word decides the full stop before it.
        let joined = text.replace(". ... ", ". ");
        assert_eq!(
            shown(&found.marks(&joined)),
            [
                "S>S:type",
                "A>AS:orthographic", // Inc. The
                "S>S:type",
                "E>ES:orthographic", // waited... The
                "S>S:type",
                "S>A:initial", // J. Smith
                "S>S:type",
            ]
        );
        // The fold counts it the same way: no pair is counted across such an ellipsis.
        let mut fold = PunktContextFold::new(&splitter(), &["inc"]).expect("a fold");
        fold.add("On 5. ... Mai we met J. ... Smith there.")
            .expect("counted");
        assert_eq!(fold.pairs(), 0);
        fold.add("On 5. Mai we met J. Smith there.")
            .expect("counted");
        assert_eq!(fold.pairs(), 2);
    }

    #[test]
    fn the_counts_are_the_text_s_and_a_token_in_doubt_is_left_out() {
        let text = "Stop. Go on? Yes. No! Wait... Go. A. Lee and 7. Mai. It is U.S. law. Go";
        let mut fold = PunktContextFold::new(&splitter(), &["u.s"]).expect("a fold");
        fold.add(text).expect("counted");
        // Seventeen tokens. After a sure boundary: `Go` (after `Stop.`), `No` (after `Yes.`),
        // `A` (after `Go.`), `It` (after `Mai.`), and `Go` (after `law.`).
        assert_eq!((fold.tokens(), fold.sure()), (17, 5));
        assert_eq!(fold.counts("go"), (3, 2));
        assert_eq!(fold.counts("a"), (1, 1));
        assert_eq!(fold.counts("7"), (1, 0));
        assert_eq!(fold.counts("123"), (1, 0));
        assert_eq!(fold.counts("nowhere"), (0, 0));
        // `wait` is an ellipsis, a token of no type.
        assert_eq!(fold.counts("wait"), (0, 0));
        // The pairs: `a` then `lee`, the number then `mai`.
        assert_eq!((fold.distinct(), fold.pairs()), (13, 2));
        let context = fold.result().expect("decided");
        // `yes` follows a question mark and `wait` an exclamation mark: in doubt, so neither is
        // written upper-case inside a sentence, though both are upper-case.
        assert_eq!(context.written("yes"), Some([true, false, false, false]));
        // `on` is clearly inside a sentence; `lee` follows a single letter, `law` an abbreviation.
        assert_eq!(context.written("on"), Some([false, true, false, false]));
        assert_eq!(context.written("lee"), Some([true, false, false, false]));
        assert_eq!(context.written("law"), Some([false, true, false, false]));
        assert_eq!(context.written("and"), Some([false, true, false, false]));
        assert_eq!(context.written("wait"), None);
        assert_eq!(context.written("nowhere"), None);
        // A lower-case token after a sure boundary is the fourth fact.
        let lower = context_of("He left. then she came. Then she left.");
        assert_eq!(lower.written("then"), Some([true, true, false, true]));
        assert_eq!(lower.written("she"), Some([false, true, false, false]));
    }

    fn context_of(text: &str) -> PunktContext {
        context(&[], &[text])
    }

    #[test]
    fn a_fold_of_parts_merged_is_the_fold_of_the_whole() {
        let texts = [
            figure_1(),
            "Stop. Go on? Yes. No! Wait... Go. A. Lee and 7. Mai. It is U.S. law. Go".to_string(),
            "We met J. Smith at 5. Then K. Novak came... The end.".to_string(),
        ];
        let list = ["inc", "etc", "dr", "u.s"];
        let mut whole = PunktContextFold::new(&splitter(), &list).expect("a fold");
        let mut left = whole.clone();
        let mut right = whole.clone();
        for (i, text) in texts.iter().enumerate() {
            whole.add(text).expect("counted");
            if i == 0 { &mut left } else { &mut right }
                .add(text)
                .expect("counted");
        }
        let mut merged = left.clone();
        merged.merge(&right).expect("merged");
        assert_eq!(merged, whole);
        let mut other_way = right.clone();
        other_way.merge(&left).expect("merged");
        assert_eq!(other_way, whole);
        assert_eq!(
            merged.result().expect("decided"),
            whole.result().expect("decided")
        );
        // A text is not its two halves: the first token of a text is in doubt, and no pair is
        // counted across two texts.
        let mut halves = PunktContextFold::new(&splitter(), &list).expect("a fold");
        halves.add("We met J.").expect("counted");
        halves.add("Smith there.").expect("counted");
        let mut one = PunktContextFold::new(&splitter(), &list).expect("a fold");
        one.add("We met J. Smith there.").expect("counted");
        assert_eq!((halves.tokens(), halves.pairs()), (5, 0));
        assert_eq!((one.tokens(), one.pairs()), (5, 1));
        // Folds that differ in what they were made with do not merge, and stay as they were.
        let before = whole.clone();
        for other in [
            PunktContextFold::new(&splitter(), &["inc"]).expect("a fold"),
            PunktContextFold::with(
                &splitter(),
                &list,
                Rational::new(788, 100).expect("7.88"),
                Rational::new(30, 1).expect("30"),
                false,
            )
            .expect("a fold"),
            PunktContextFold::with(
                &splitter(),
                &list,
                Rational::new(789, 100).expect("7.89"),
                Rational::new(30, 1).expect("30"),
                true,
            )
            .expect("a fold"),
            PunktContextFold::new(
                &Splitter::read(&SPLITTER.replace(". ! ?", ". !")).expect("a splitter"),
                &list,
            )
            .expect("a fold"),
        ] {
            assert!(matches!(
                whole.merge(&other),
                Err(Error::OutsideDomain { .. })
            ));
            assert_eq!(whole, before);
        }
    }

    #[test]
    fn a_threshold_of_any_size_is_taken_and_decides_what_it_says() {
        let text = figure_1();
        let list = ["inc", "etc", "dr"];
        let with = |collocation: Rational, starter: Rational| {
            let mut fold = PunktContextFold::with(&splitter(), &list, collocation, starter, true)
                .expect("a fold");
            fold.add(&text).expect("counted");
            fold.result().expect("decided")
        };
        let huge = Rational::new(i128::MAX, 1).expect("huge");
        let tiny = Rational::new(1, i128::MAX).expect("tiny");
        let below = Rational::new(i128::MIN + 1, 1).expect("below");
        // Nothing reaches the largest threshold; every tie that leans the right way reaches the
        // smallest, and one below 0 as well.
        let none = with(huge, huge);
        assert_eq!((none.starters().len(), none.collocations().len()), (0, 0));
        assert_eq!(none.thresholds(), (huge, huge));
        let most = with(tiny, tiny);
        let all = with(below, below);
        assert_eq!(most.starters(), all.starters());
        assert_eq!(most.collocations(), all.collocations());
        assert!(most.starters().len() > 3 && most.collocations().len() > 2);
        for (_, ratio) in most.starters() {
            assert_eq!(ratio.ordering(), Ordering::Greater);
        }
        // A threshold a ratio's interval holds proves neither answer: the tie is not taken, and
        // is counted. `j smith` is 40 of 40 against 0 of the rest.
        let paper = with(
            Rational::new(788, 100).expect("7.88"),
            Rational::new(30, 1).expect("30"),
        );
        let ratio = paper
            .collocations()
            .iter()
            .find(|c| c.0 == "j")
            .expect("j smith")
            .2
            .ratio();
        assert!(ratio.lo() < ratio.hi());
        let inside =
            Rational::from_f64(ratio.lo() + (ratio.hi() - ratio.lo()) / 2.0).expect("a double");
        let open = with(inside, Rational::new(30, 1).expect("30"));
        assert_eq!(open.undecided(), 1);
        assert!(open.collocations().iter().all(|c| c.0 != "j"));
        assert_eq!(paper.undecided(), 0);
    }

    #[test]
    fn an_abbreviation_is_written_as_a_type_or_refused() {
        // What the type stage refuses of a type handed to it, and in its words.
        for (bad, why) in [
            ("", "the abbreviation `` is empty or holds a space"),
            ("a b", "the abbreviation `a b` is empty or holds a space"),
            ("Dr", "the abbreviation `Dr` is not lower-cased"),
            (
                "dr.",
                "the abbreviation `dr.` is written without its final full stop",
            ),
        ] {
            match PunktContextFold::new(&splitter(), &[bad]) {
                Err(Error::OutsideDomain { reason, .. }) => assert_eq!(reason, why),
                other => panic!("{bad:?}: {other:?}"),
            }
            // The type stage says the same of the same word.
            let mut types = PunktFold::new(&splitter());
            match types.add_counts(bad, 1, 0) {
                Err(Error::OutsideDomain { reason, .. }) => {
                    assert_eq!(reason, why.replace("abbreviation", "type"));
                }
                other => panic!("{bad:?}: {other:?}"),
            }
        }
        let fold = PunktContextFold::new(&splitter(), &["u.s", "dr", "dr", "5", "ß", "x²"])
            .expect("a fold");
        assert_eq!(
            fold.result().expect("decided").abbreviations(),
            ["5", "dr", "u.s", "x²", "ß"]
        );
    }

    #[test]
    fn every_type_the_type_stage_learns_is_taken_whatever_its_lower_case_ends_with() {
        // The lower case of `İ` is `i` and a combining dot, which is no letter: a type may end
        // with it, the type stage learns it, and the token stage takes the learnt list. Until the
        // second scoring found it, the token stage asked a type to end with a letter or numeral
        // and refused this text.
        let text = "İ. İ. İ. a b c d e f g h i j k";
        let learnt = punkt_types(&splitter(), text)
            .expect("types")
            .abbreviations();
        assert_eq!(learnt, ["i\u{307}"]);
        let marks = punkt_marks(&splitter(), text).expect("both stages");
        // Each `İ.` is a single letter: before another, a name never written lower-case; before
        // `a`, a word never written lower-case after a sure sentence boundary.
        assert_eq!(
            shown(&marks),
            ["A>A:initial", "A>A:initial", "A>A:orthographic"]
        );
        // And whatever the type stage takes as a type, the token stage takes as an abbreviation.
        for word in ["i\u{307}", "dİ", ".dr", "(dr", "…", "x²", "٣"] {
            let word = lower(word);
            let mut types = PunktFold::new(&splitter());
            types.add_counts(&word, 1, 0).expect("a type");
            PunktContextFold::new(&splitter(), &[word.as_str()]).expect("an abbreviation");
        }
    }

    #[test]
    fn a_single_letter_is_one_as_written_whatever_its_lower_case_is() {
        // `İ` is one letter and its lower case two characters. It is a single letter all the
        // same: a possible initial, counted in a pair, and never the end of a sentence by what
        // follows it.
        let text = "We met İ. Kaya there. Then İ. Kaya left. We met I. Kaya too.";
        let mut fold = PunktContextFold::new(&splitter(), &[] as &[&str]).expect("a fold");
        fold.add(text).expect("counted");
        assert_eq!(fold.pairs(), 2);
        let found = fold.result().expect("decided");
        assert_eq!(
            shown(&found.marks(text)),
            [
                "S>A:initial",
                "S>S:type",
                "S>A:initial",
                "S>S:type",
                "S>A:initial",
                "S>S:type"
            ]
        );
        // Listed by the type stage or not, it is read as a single letter, not as an abbreviation
        // that may end its sentence.
        let listed = context(&["i\u{307}"], &[text]);
        assert_eq!(
            shown(&listed.marks(text)),
            [
                "A>A:initial",
                "S>S:type",
                "A>A:initial",
                "S>S:type",
                "S>A:initial",
                "S>S:type"
            ]
        );
    }

    #[test]
    fn a_numeral_of_any_script_is_a_number_with_no_case_and_never_an_initial() {
        // `Ⅷ` is a numeral that is also upper-case and a letter, `ⅷ` one that is lower-case, `〇`
        // one that is a letter, `٥` a digit of another script. Each is a number: counted as the
        // one number type, with no case, and never a single letter. So a text is marked the same
        // whichever of them stands where `5` stood.
        let with = |numeral: &str| {
            let rounds: String = (0..40)
                .map(|_| format!("It rained on the {numeral}. Juni and then stopped. We left. "))
                .collect();
            rounds
                + &format!(
                    "See page {numeral}. and rest. Then {numeral}. Smith came. It is {numeral}"
                )
        };
        let plain = with("5");
        let context_of = |text: &str, ordinals: bool| {
            let mut fold = PunktContextFold::with(
                &splitter(),
                &[] as &[&str],
                Rational::new(788, 100).expect("788/100"),
                Rational::new(30, 1).expect("30"),
                ordinals,
            )
            .expect("a fold");
            fold.add(text).expect("counted");
            (fold.clone(), fold.result().expect("decided"))
        };
        let (plain_fold, plain_context) = context_of(&plain, true);
        let want = shown(&plain_context.marks(&plain));
        assert!(want.contains(&"S>A:collocation".to_string()));
        assert!(want.contains(&"S>A:orthographic".to_string()));
        for numeral in ["Ⅷ", "ⅷ", "〇", "٥", "Ⅷ〇"] {
            let text = with(numeral);
            let (fold, context) = context_of(&text, true);
            assert_eq!(shown(&context.marks(&text)), want, "{numeral}");
            // The counts are the number type's, and it is written in no way.
            assert_eq!(fold.counts(numeral), plain_fold.counts("5"), "{numeral}");
            assert_eq!(fold.counts(numeral), fold.counts("##number##"), "{numeral}");
            assert_eq!(fold.distinct(), plain_fold.distinct(), "{numeral}");
            assert_eq!(fold.pairs(), plain_fold.pairs(), "{numeral}");
            assert_eq!(context.written(numeral), Some([false; 4]), "{numeral}");
            assert_eq!(context.written("5"), Some([false; 4]), "{numeral}");
            assert_eq!(
                context
                    .collocations()
                    .iter()
                    .map(|c| (c.0.as_str(), c.1.as_str()))
                    .collect::<Vec<_>>(),
                plain_context
                    .collocations()
                    .iter()
                    .map(|c| (c.0.as_str(), c.1.as_str()))
                    .collect::<Vec<_>>(),
                "{numeral}"
            );
            // With numbers not treated as ordinals each is a word like any other.
            let (_, off) = context_of(&text, false);
            let (_, plain_off) = context_of(&plain, false);
            assert_eq!(
                shown(&off.marks(&text)),
                shown(&plain_off.marks(&plain)),
                "{numeral}"
            );
            assert!(
                shown(&off.marks(&text)).iter().all(|m| m == "S>S:type"),
                "{numeral}"
            );
        }
    }

    #[test]
    fn a_terminator_standing_alone_puts_what_follows_in_doubt_and_gets_no_mark() {
        // Some languages set a space before `?` and `!`. Such a mark is a token with no letter or
        // numeral: no token of the count and no mark, but what follows it is in doubt, as after the
        // same mark written against its word, and never clearly inside a sentence.
        let detached = "Is it so ? Yes it is ! Yes we do . Then we left";
        let attached = "Is it so? Yes it is! Yes we do. Then we left";
        let facts = |text: &str| {
            let found = context(&[], &[text]);
            (
                found.tokens(),
                found.written("yes"),
                found.written("then"),
                found.written("it"),
            )
        };
        assert_eq!(facts(detached).0, 12);
        assert_eq!(facts(detached).1, Some([true, false, false, false]));
        assert_eq!(facts(detached).1, facts(attached).1);
        assert_eq!(facts(detached).3, facts(attached).3);
        // A full stop standing alone ends no token: no mark, and what follows is in doubt, where
        // the same full stop written against its word is a sure sentence boundary.
        assert_eq!(facts(detached).2, Some([true, false, false, false]));
        assert_eq!(context(&[], &[detached]).sure(), 0);
        assert_eq!(context(&[], &[attached]).sure(), 1);
        assert!(context(&[], &[detached]).marks(detached).is_empty());
        // No pair is counted across one, and the full stop before one keeps its tag.
        let mut fold = PunktContextFold::new(&splitter(), &["inc"]).expect("a fold");
        fold.add("On 5 ! Mai we met J ? Smith there.")
            .expect("counted");
        assert_eq!(fold.pairs(), 0);
        let text = "We saw the cat. We wrote to Acme Inc. ! The cat sat. We met J. ? Smith there.";
        let found = context(&["inc"], &[text]);
        assert_eq!(
            shown(&found.marks(text)),
            ["S>S:type", "A>A:type", "S>S:type", "S>S:type", "S>S:type"]
        );
        // A token with no letter, numeral or terminator is still nothing at all.
        let dashed = "We saw the cat. We wrote to Acme Inc. — The cat sat.";
        assert_eq!(
            shown(&context(&["inc"], &[dashed]).marks(dashed)),
            ["S>S:type", "A>AS:orthographic", "S>S:type"]
        );
    }

    #[test]
    fn a_count_at_the_end_of_u64_is_refused_and_nothing_is_counted() {
        let mut fold = PunktContextFold::new(&splitter(), &["dr"]).expect("a fold");
        fold.add("One two.").expect("counted");
        fold.tokens = u64::MAX - 2;
        let before = fold.clone();
        // Three more tokens would pass the end; two fit.
        assert!(matches!(
            fold.add("three four five"),
            Err(Error::Overflow { .. })
        ));
        assert_eq!(fold, before);
        fold.add("three four").expect("counted");
        assert_eq!(fold.tokens(), u64::MAX);
        let mut other = PunktContextFold::new(&splitter(), &["dr"]).expect("a fold");
        other.add("One").expect("counted");
        let full = fold.clone();
        assert!(matches!(fold.merge(&other), Err(Error::Overflow { .. })));
        assert_eq!(fold, full);
    }

    #[test]
    fn both_stages_in_one_call_are_the_two_folds() {
        let text = figure_1();
        let learnt = punkt_types(&splitter(), &text)
            .expect("types")
            .abbreviations();
        let marks = punkt_marks(&splitter(), &text).expect("marks");
        assert_eq!(
            marks,
            context(
                &learnt.iter().map(String::as_str).collect::<Vec<_>>(),
                &[&text]
            )
            .marks(&text)
        );
        assert_eq!(punkt_marks(&splitter(), "").expect("marks"), []);
        assert_eq!(punkt_marks(&splitter(), "No stop here").expect("marks"), []);
        // One mark for each token with a final full stop, and one for each ellipsis standing alone.
        let stops = text
            .split_whitespace()
            .filter(|t| {
                let core = t.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '.');
                core.ends_with('.') && (t.chars().any(char::is_alphanumeric) || t.contains(".."))
            })
            .count();
        assert_eq!(marks.len(), stops);
    }

    /// A small generator, so that many texts are tried: SplitMix64, as the crate's seeds are.
    fn seeded_text(seed: u64, tokens: usize) -> String {
        const WORDS: [&str; 24] = [
            "the", "The", "cat", "Cat", "sat", "Smith", "Novak", "j", "J", "b", "7", "12", "1990",
            "inc", "etc", "dr", "Dr", "however", "However", "it", "mat", "and", "u.s", "x",
        ];
        const ENDS: [&str; 10] = ["", "", "", "", ".", ".", "...", "?", ".\"", "!"];
        let mut state = seed;
        let mut next = || {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        let mut text = String::new();
        for _ in 0..tokens {
            let pick = next();
            if pick % 23 == 0 {
                text.push_str("... ");
                continue;
            }
            // Half the sentences start with one of two words, so that the text has starters: `It`,
            // upper-case nowhere else, and `However`, upper-case anywhere.
            if text.ends_with(". ") && !text.ends_with(".. ") && pick % 2 == 0 {
                text.push_str(if pick % 4 == 0 { "However " } else { "It " });
                continue;
            }
            text.push_str(WORDS[(pick % 24) as usize]);
            text.push_str(ENDS[((pick >> 8) % 10) as usize]);
            text.push(' ');
        }
        text
    }

    /// The SHA-256 of every mark of the seeded text of 400 tokens, one line each, for seeds 0 to 5:
    /// the Python package's tests and the npm package's hold the same six, and the Python ones
    /// check each mark against the paper's rules written again.
    const SEEDED: [&str; 6] = [
        "f81b343921071d9d6d2eaad6b67dde2e749dc652a0dbe53a5e6dbdcb4c5ba951",
        "7b9afe63cbe22c0aa1ee2ee4b83aadf36071657ebd5434a57b155dd20d1b1e8f",
        "f33edd35da188537de274f1605fed321b398c55a5178eb3bca6355192323c16f",
        "f2421cf5164d07397288cf61560f387966a7ab7f212786adc952b7b172e7c477",
        "ebadf9abc8b9986704a4302870f624deee8857592ae1ff7a07b07bed42e26a62",
        "0056e6986539e3c2a75228633c836ea766fae47cf277db6968d96c9e05bc418e",
    ];

    #[test]
    fn over_seeded_texts_only_the_changes_of_figure_1_are_made() {
        let mut seen = BTreeSet::new();
        for seed in 0..300u64 {
            let text = seeded_text(seed, 400);
            let context = context(&["inc", "etc", "dr", "u.s", "b"], &[&text]);
            let marks = context.marks(&text);
            if let Some(digest) = SEEDED.get(usize::try_from(seed).expect("a small seed")) {
                let lines: String = marks
                    .iter()
                    .map(|m| {
                        format!(
                            "{} {} {} {} {}\n",
                            m.stop(),
                            m.end(),
                            m.first().as_str(),
                            m.tag().as_str(),
                            m.reason().as_str()
                        )
                    })
                    .collect();
                assert_eq!(hex(&sha256(lines.as_bytes())), *digest, "seed {seed}");
            }
            // The marks are in order, one for each full stop that ends a token's core, and each
            // names a full stop of the text.
            assert!(marks.windows(2).all(|w| w[0].stop() < w[1].stop()));
            for mark in &marks {
                assert_eq!(&text[mark.stop()..=mark.stop()], ".");
                let token_start = text[..mark.stop()].rfind(' ').map_or(0, |i| i + 1);
                let token = &text[token_start..mark.end()];
                let word = lower(token.trim_matches(|c: char| !c.is_alphanumeric()));
                let single =
                    word.chars().count() == 1 || (!word.is_empty() && punkt_is_number(&word));
                let change = (mark.first().as_str(), mark.tag().as_str());
                seen.insert((change, mark.reason().as_str()));
                match change {
                    ("A", "A") | ("E", "E") | ("S", "S") => {}
                    // An abbreviation or an ellipsis may also end its sentence, never a single
                    // letter or a number.
                    ("A", "AS") | ("E", "ES") => assert!(!single, "{token}"),
                    // Only a single letter or a number is made an abbreviation.
                    ("S", "A") => assert!(single, "{token}"),
                    other => panic!("{other:?} at {token}"),
                }
                assert_eq!(
                    mark.tag().ends_sentence(),
                    mark.tag().as_str().ends_with('S')
                );
                // A mark says of itself what its tag says.
                assert_eq!(mark.ends_sentence(), mark.tag().ends_sentence());
                if mark.reason() == PunktReason::TypeStage {
                    assert_eq!(mark.first(), mark.tag());
                }
            }
        }
        // Every change, and every reason, was met.
        for expected in [
            (("A", "AS"), "orthographic"),
            (("A", "AS"), "starter"),
            (("E", "ES"), "orthographic"),
            (("E", "ES"), "starter"),
            (("S", "A"), "collocation"),
            (("S", "A"), "orthographic"),
            (("S", "A"), "initial"),
            (("A", "A"), "collocation"),
            (("A", "A"), "type"),
            (("S", "S"), "type"),
            (("E", "E"), "type"),
        ] {
            assert!(seen.contains(&expected), "{expected:?} in {seen:?}");
        }
    }
}

#[cfg(test)]
mod fold_bytes_tests {
    use super::*;

    const SPLITTER: &str =
        "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\n\
                            initials no\nlist-markers\napostrophes '\njoiners . ,";

    const E1: &[u8] =
        b"record 10\npunkt-fold\nstop 1\n.\nalternative 6\n99/100\nthreshold 4\n3/10\n\
                        tokens 1\n0\nperiods 1\n0\n";
    const E2: &[u8] = b"record 10\npunkt-fold\nstop 1\n.\nalternative 6\n99/100\nthreshold 4\n3/10\n\
                        tokens 1\n7\nperiods 1\n4\ntype 6\n2 0 dr\ntype 6\n0 1 it\ntype 7\n1 0 kay\n\
                        type 7\n0 1 lee\ntype 7\n0 1 met\ntype 10\n1 0 rained\n";
    const E10: &[u8] = b"record 18\npunkt-context-fold\nstop 1\n.\nterminators 5\n! . ?\n\
                         abbreviations 3\ninc\ncollocation 6\n197/25\nstarter 2\n30\nordinals 3\nyes\n\
                         tokens 1\n0\nsure 1\n0\nnumber 5\n0 0 0\n";
    const E11: &[u8] = b"record 18\npunkt-context-fold\nstop 1\n.\nterminators 5\n! . ?\n\
                         abbreviations 0\n\ncollocation 6\n197/25\nstarter 2\n30\nordinals 2\nno\n\
                         tokens 1\n5\nsure 1\n1\nnumber 5\n1 0 0\ntype 7\n1 0 2 a\ntype 9\n2 1 3 the\n\
                         pair 16\n1 ##number## the\n";

    const TYPES: &str = "a Punkt fold read from bytes";
    const TOKENS: &str = "a Punkt context fold read from bytes";

    fn splitter() -> Splitter {
        Splitter::read(SPLITTER).expect("a splitter")
    }

    /// A record written here, apart from the crate's writer: each field its name, its value's
    /// length in bytes, and the value.
    fn rec(fields: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Vec::new();
        for (name, value) in fields {
            out.extend(format!("{name} {}\n{value}\n", value.len()).into_bytes());
        }
        out
    }

    fn e1() -> Vec<(&'static str, &'static str)> {
        vec![
            ("record", "punkt-fold"),
            ("stop", "."),
            ("alternative", "99/100"),
            ("threshold", "3/10"),
            ("tokens", "0"),
            ("periods", "0"),
        ]
    }

    fn e11() -> Vec<(&'static str, &'static str)> {
        vec![
            ("record", "punkt-context-fold"),
            ("stop", "."),
            ("terminators", "! . ?"),
            ("abbreviations", ""),
            ("collocation", "197/25"),
            ("starter", "30"),
            ("ordinals", "no"),
            ("tokens", "5"),
            ("sure", "1"),
            ("number", "1 0 0"),
            ("type", "1 0 2 a"),
            ("type", "2 1 3 the"),
            ("pair", "1 ##number## the"),
        ]
    }

    /// The reason of a refusal, which must be `OutsideDomain` of this operation.
    fn reason<T: std::fmt::Debug>(read: Result<T, Error>, operation: &str) -> String {
        match read {
            Err(Error::OutsideDomain {
                operation: op,
                reason,
            }) => {
                assert_eq!(op, operation, "{reason}");
                reason
            }
            other => panic!("not refused as outside the domain: {other:?}"),
        }
    }

    fn sha(bytes: &[u8]) -> String {
        hex(&sha256(bytes))
    }

    /// Texts drawn by a seed from tokens of several scripts, with every kind the two stages
    /// tell apart.
    fn seeded_texts(seed: u64, texts: usize, tokens: usize) -> Vec<String> {
        const WORDS: [&str; 30] = [
            "Dr.",
            "Lee",
            "met",
            "a",
            "B.",
            "3.",
            "12",
            "x..",
            "...",
            "?",
            "\u{130}.",
            "\u{3a3}\u{3b1}\u{3c2}",
            "\u{df}",
            "\u{2167}.",
            "\u{663}.",
            "the",
            "The",
            "\u{e9}.",
            "-",
            "No!",
            "(dr.)",
            "U.S.A.",
            "end.",
            "\u{548c}",
            "\u{1c5}",
            "It",
            "rained.",
            "I.",
            "7",
            "inc.",
        ];
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        (0..texts)
            .map(|_| {
                let n = (next() % (tokens as u64 + 1)) as usize;
                let words: Vec<&str> = (0..n).map(|_| WORDS[(next() % 30) as usize]).collect();
                words.join(" ")
            })
            .collect()
    }

    #[test]
    fn the_examples_are_written_byte_for_byte_and_named_by_their_digests() {
        let mut fold = PunktFold::new(&splitter());
        assert_eq!(fold.bytes(), E1);
        assert_eq!(E1.len(), 91);
        assert_eq!(
            fold.digest(),
            "c86650f7735dd3719c1e7f5db426ca48e60f3386aecaa60cd3ef7f2a4a11694d"
        );
        assert_eq!(fold.bytes(), rec(&e1()));
        fold.add("Dr. Lee met Dr. Kay. It rained.")
            .expect("counted");
        assert_eq!(fold.bytes(), E2);
        assert_eq!(E2.len(), 183);
        assert_eq!(
            fold.digest(),
            "9e522283971f8053bd2bd8c7932fb5cdff26c42db150bc35c60fb0fa9600e319"
        );
        assert_eq!(PunktFold::read(E2).expect("read"), fold);
        // The functions of the module are the methods, under the names the bindings carry.
        assert_eq!(punkt_fold_bytes(&fold), E2);
        assert_eq!(punkt_fold_digest(&fold), fold.digest());
        assert_eq!(punkt_fold_read(E2).expect("read"), fold);
        assert_eq!(punkt_fold_read(b"record"), PunktFold::read(b"record"));
        // The digest is the SHA-256 of the bytes and of nothing else.
        assert_eq!(fold.digest(), sha(E2));

        let context = PunktContextFold::new(&splitter(), &["inc"]).expect("a fold");
        assert_eq!(context.bytes(), E10);
        assert_eq!(E10.len(), 162);
        assert_eq!(
            context.digest(),
            "63204f22ac165494badc6204bf42cc1d7cf14f264152f7b3ef53054b15e0aab7"
        );
        assert_eq!(PunktContextFold::read(E10).expect("read"), context);
        assert_eq!(punkt_context_fold_bytes(&context), E10);
        assert_eq!(punkt_context_fold_digest(&context), context.digest());
        assert_eq!(punkt_context_fold_read(E10).expect("read"), context);
        assert_eq!(punkt_context_fold_read(E1), PunktContextFold::read(E1));

        // A record that keeps every relation reads, writes back, and can be decided.
        assert_eq!(E11.len(), 215);
        assert_eq!(E11, rec(&e11()));
        let read = PunktContextFold::read(E11).expect("read");
        assert_eq!(read.bytes(), E11);
        assert_eq!(
            read.digest(),
            "8a356ebb7e4730fed264b5e92b6b12248842868c9484fffa45db8115031f7b65"
        );
        assert_eq!((read.tokens(), read.sure(), read.pairs()), (5, 1, 1));
        assert_eq!(read.counts("the"), (2, 1));
        assert_eq!(read.counts("7"), (1, 0));
        match read.result() {
            Ok(context) => assert_eq!(context.tokens(), 5),
            Err(e) => assert!(matches!(
                e,
                Error::Overflow { .. } | Error::OutsideDomain { .. }
            )),
        }
    }

    #[test]
    fn the_largest_counts_and_the_longest_exact_numbers_are_written_and_read() {
        let most = i128::MAX;
        let alternative = Rational::new(1, most).expect("1/(2^127 - 1)");
        let threshold = Rational::new(most, 1).expect("2^127 - 1");
        let mut fold = PunktFold::with(&splitter(), alternative, threshold).expect("a fold");
        fold.add_counts("a", u64::MAX, 0).expect("counted");
        let bytes = fold.bytes();
        assert_eq!(
            bytes,
            rec(&[
                ("record", "punkt-fold"),
                ("stop", "."),
                ("alternative", "1/170141183460469231731687303715884105727"),
                ("threshold", "170141183460469231731687303715884105727"),
                ("tokens", "18446744073709551615"),
                ("periods", "18446744073709551615"),
                ("type", "18446744073709551615 0 a"),
            ])
        );
        assert_eq!(bytes.len(), 236);
        assert_eq!(
            fold.digest(),
            "fa1fed082be81ac86c27ac632d9e3328f9bbdd5dd340490b78ee7ecef4e3874f"
        );
        let mut read = PunktFold::read(&bytes).expect("read");
        assert_eq!(read, fold);
        // A fold that was read is safe to go on with: a count that would leave u64 is refused,
        // and nothing is counted.
        assert!(matches!(read.add("a."), Err(Error::Overflow { .. })));
        assert!(matches!(
            read.add_counts("b", 1, 0),
            Err(Error::Overflow { .. })
        ));
        assert!(matches!(read.add_tokens(1), Err(Error::Overflow { .. })));
        assert!(matches!(read.merge(&fold), Err(Error::Overflow { .. })));
        assert_eq!(read, fold);
        match read.result() {
            Ok(types) => assert_eq!(types.tokens(), u64::MAX),
            Err(e) => assert!(matches!(e, Error::Overflow { .. })),
        }
        // The least threshold the exact numbers hold, or their own refusal of it.
        match Rational::new(i128::MIN, 1) {
            Ok(least) => {
                let fold = PunktFold::with(&splitter(), alternative, least).expect("a fold");
                assert_eq!(PunktFold::read(&fold.bytes()).expect("read"), fold);
            }
            Err(e) => assert!(matches!(
                e,
                Error::Overflow { .. } | Error::OutsideDomain { .. }
            )),
        }
        let least = Rational::new(i128::MIN + 1, 1).expect("-(2^127 - 1)");
        let fold = PunktFold::with(&splitter(), alternative, least).expect("a fold");
        assert_eq!(PunktFold::read(&fold.bytes()).expect("read"), fold);
        assert_eq!(
            fold.threshold().to_string(),
            "-170141183460469231731687303715884105727"
        );

        // The token stage at the end of u64: every count the record's own relations allow.
        let mut fields = e11();
        fields[7] = ("tokens", "18446744073709551615");
        fields[8] = ("sure", "18446744073709551615");
        fields[9] = ("number", "9223372036854775807 9223372036854775807 0");
        fields[10] = ("type", "1 0 2 a");
        fields[11] = ("type", "9223372036854775807 9223372036854775807 15 the");
        fields[12] = ("pair", "9223372036854775807 ##number## the");
        let bytes = rec(&fields);
        let mut read = PunktContextFold::read(&bytes).expect("read");
        assert_eq!(read.bytes(), bytes);
        let before = read.clone();
        assert!(matches!(
            read.add("a the. The"),
            Err(Error::Overflow { .. })
        ));
        assert!(matches!(read.merge(&before), Err(Error::Overflow { .. })));
        assert_eq!(read, before);
        assert_eq!(read.result().expect("the context").tokens(), u64::MAX);
        // Where a ratio leaves `i128`, past the `2^63` tokens below which `result` says it never
        // does: the number token twice, once after each of two sure boundaries, among all the
        // tokens there can be. One token fewer, and every count the same, the ratio is decided.
        let fields = |tokens| {
            rec(&[
                ("record", "punkt-context-fold"),
                ("stop", "."),
                ("terminators", "."),
                ("abbreviations", ""),
                ("collocation", "197/25"),
                ("starter", "30"),
                ("ordinals", "yes"),
                ("tokens", tokens),
                ("sure", "2"),
                ("number", "2 1 2"),
            ])
        };
        let result = |tokens| {
            PunktContextFold::read(&fields(tokens))
                .expect("read")
                .result()
        };
        assert_eq!(
            result("18446744073709551615").err(),
            Some(Error::Overflow {
                operation: OP_PUNKT_TOKEN
            })
        );
        for tokens in [
            "9223372036854775807",
            "9223372036854775808",
            "18446744073709551614",
        ] {
            assert!(result(tokens).is_ok(), "{tokens}");
        }
    }

    #[test]
    fn a_fold_handed_over_at_any_cut_is_the_fold_made_in_one_piece() {
        // The design's example, cut between its two texts.
        let mut begun = PunktFold::new(&splitter());
        begun.add("Dr. Lee met Dr. Kay.").expect("counted");
        let mut carried = PunktFold::read(&begun.bytes()).expect("read");
        carried.add("It rained.").expect("counted");
        assert_eq!(carried.bytes(), E2);

        for seed in 0..40u64 {
            let texts = seeded_texts(seed, 5, 14);
            let abbreviations = ["dr", "inc", "u.s.a"];
            let mut whole = PunktFold::new(&splitter());
            let mut whole_context =
                PunktContextFold::new(&splitter(), &abbreviations).expect("a fold");
            for text in &texts {
                whole.add(text).expect("counted");
                whole_context.add(text).expect("counted");
            }
            // Round trip, and one form: what was read writes the bytes it was read from.
            assert_eq!(
                PunktFold::read(&whole.bytes()).expect("read"),
                whole,
                "{texts:?}"
            );
            assert_eq!(
                PunktContextFold::read(&whole_context.bytes()).expect("read"),
                whole_context,
                "{texts:?}"
            );
            for cut in 0..=texts.len() {
                let mut first = PunktFold::new(&splitter());
                let mut first_context =
                    PunktContextFold::new(&splitter(), &abbreviations).expect("a fold");
                for text in &texts[..cut] {
                    first.add(text).expect("counted");
                    first_context.add(text).expect("counted");
                }
                // Hand-over: written, read, and gone on with.
                let mut carried = PunktFold::read(&first.bytes()).expect("read");
                let mut carried_context =
                    PunktContextFold::read(&first_context.bytes()).expect("read");
                assert_eq!(carried.bytes(), first.bytes());
                assert_eq!(carried_context.bytes(), first_context.bytes());
                let mut rest = PunktFold::new(&splitter());
                let mut rest_context =
                    PunktContextFold::new(&splitter(), &abbreviations).expect("a fold");
                for text in &texts[cut..] {
                    carried.add(text).expect("counted");
                    carried_context.add(text).expect("counted");
                    rest.add(text).expect("counted");
                    rest_context.add(text).expect("counted");
                }
                assert_eq!(carried.digest(), whole.digest(), "{texts:?} cut at {cut}");
                assert_eq!(
                    carried_context.digest(),
                    whole_context.digest(),
                    "{texts:?} cut at {cut}"
                );
                // Merge after hand-over: both parts read back, then merged.
                let mut merged = PunktFold::read(&first.bytes()).expect("read");
                merged
                    .merge(&PunktFold::read(&rest.bytes()).expect("read"))
                    .expect("merged");
                assert_eq!(merged.digest(), whole.digest(), "{texts:?} cut at {cut}");
                let mut merged = PunktContextFold::read(&first_context.bytes()).expect("read");
                merged
                    .merge(&PunktContextFold::read(&rest_context.bytes()).expect("read"))
                    .expect("merged");
                assert_eq!(
                    merged.digest(),
                    whole_context.digest(),
                    "{texts:?} cut at {cut}"
                );
                // The result of a fold that was read is the result of the fold.
                assert_eq!(
                    carried_context
                        .result()
                        .expect("decided")
                        .collocations()
                        .len(),
                    whole_context
                        .result()
                        .expect("decided")
                        .collocations()
                        .len()
                );
            }
        }
    }

    #[test]
    fn folds_that_differ_are_written_differently() {
        let mut a = PunktFold::new(&splitter());
        let mut b = PunktFold::new(&splitter());
        a.add("Dr. Lee").expect("counted");
        b.add("Dr Lee.").expect("counted");
        assert_ne!(a, b);
        assert_ne!(a.bytes(), b.bytes());
        assert_ne!(a.digest(), b.digest());
        // A type counted no times is held, written and read.
        let mut c = PunktFold::new(&splitter());
        c.add_counts("dr", 0, 0).expect("counted");
        assert_ne!(c.bytes(), E1);
        assert_eq!(PunktFold::read(&c.bytes()).expect("read"), c);
        // The settings are part of the value.
        let other = PunktFold::with(
            &splitter(),
            Rational::new(1, 2).expect("1/2"),
            Rational::new(-3, 10).expect("-3/10"),
        )
        .expect("a fold");
        assert_ne!(other.digest(), PunktFold::new(&splitter()).digest());
        assert_eq!(PunktFold::read(&other.bytes()).expect("read"), other);
        let plain = PunktContextFold::with(
            &splitter(),
            &[] as &[&str],
            Rational::new(-1, 3).expect("-1/3"),
            Rational::ZERO,
            false,
        )
        .expect("a fold");
        assert_eq!(PunktContextFold::read(&plain.bytes()).expect("read"), plain);
        assert_ne!(
            plain.digest(),
            PunktContextFold::new(&splitter(), &[] as &[&str])
                .expect("a fold")
                .digest()
        );
    }

    #[test]
    fn a_type_whose_lower_case_ends_in_the_full_stop_is_read_back() {
        // The lower case of `İ` is `i` and a combining dot. Where that dot is the splitter's full
        // stop, a fold made by `add` holds a type that ends in the full stop: `add_counts` would
        // refuse the type, and a read that asked the same refused the library's own fold.
        let dotted =
            Splitter::read(&SPLITTER.replace("terminators . ! ?", "terminators \u{307} . ! ?"))
                .expect("a splitter");
        let texts = [
            "\u{130} met \u{130}\u{307} here.",
            "It rained on \u{130}\u{307}",
        ];
        let mut whole = PunktFold::new(&dotted);
        let mut begun = PunktFold::new(&dotted);
        whole.add(texts[0]).expect("counted");
        whole.add(texts[1]).expect("counted");
        begun.add(texts[0]).expect("counted");
        let type_field = "type 7\n2 1 i\u{307}\n".as_bytes();
        assert!(whole
            .bytes()
            .windows(type_field.len())
            .any(|w| w == type_field));
        assert!(whole.add_counts("i\u{307}", 1, 0).is_err());
        let mut carried = PunktFold::read(&begun.bytes()).expect("a fold the library made");
        carried.add(texts[1]).expect("counted");
        assert_eq!(carried, whole);
        assert_eq!(PunktFold::read(&whole.bytes()).expect("read"), whole);
        // The token stage's fold, of the same texts and with the same full stop.
        let mut context = PunktContextFold::new(&dotted, &[] as &[&str]).expect("a fold");
        context.add(texts[0]).expect("counted");
        context.add(texts[1]).expect("counted");
        assert_eq!(
            PunktContextFold::read(&context.bytes()).expect("read"),
            context
        );
    }

    #[test]
    fn lower_case_twice_is_lower_case_once_for_every_character() {
        // A type is the lower case of a run of characters, and `read` asks that a type be
        // lower-cased: so the lower case of every character must itself be lower-cased, or a
        // fold could hold a type its own bytes are refused for.
        for c in (0..=0x10_FFFF).filter_map(char::from_u32) {
            let once: String = c.to_lowercase().collect();
            assert_eq!(lower(&once), once, "U+{:04X}", c as u32);
            assert!(!once.chars().any(char::is_whitespace) || c.is_whitespace());
        }
    }

    /// A read of bytes that are not a fold's is a typed refusal; a read that succeeds gives a
    /// fold that writes exactly those bytes.
    fn total(bytes: &[u8]) {
        match PunktFold::read(bytes) {
            Ok(fold) => assert_eq!(fold.bytes(), bytes),
            Err(Error::OutsideDomain { operation, .. }) => assert_eq!(operation, TYPES),
            Err(e) => panic!("{e:?}"),
        }
        match PunktContextFold::read(bytes) {
            Ok(fold) => assert_eq!(fold.bytes(), bytes),
            Err(Error::OutsideDomain { operation, .. }) => assert_eq!(operation, TOKENS),
            Err(e) => panic!("{e:?}"),
        }
    }

    #[test]
    fn every_one_byte_change_and_every_truncation_is_refused_or_reads_to_those_bytes() {
        for example in [E1, E2, E10, E11] {
            total(example);
            for at in 0..example.len() {
                total(&example[..at]);
                let mut changed = example.to_vec();
                for value in 0..=255u8 {
                    if value != example[at] {
                        changed[at] = value;
                        total(&changed);
                    }
                }
            }
        }
        // Seeded bytes, and seeded bytes after a true beginning.
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        for round in 0..2000 {
            let mut bytes = if round % 2 == 0 {
                Vec::new()
            } else {
                E11[..120].to_vec()
            };
            for _ in 0..(round % 97) {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push(b"record punkt-fo 0123456789\n./#ae"[(state % 32) as usize]);
            }
            total(&bytes);
        }
    }

    #[test]
    fn what_a_punkt_fold_read_from_bytes_refuses() {
        let change = |at: usize, field: (&'static str, &'static str)| {
            let mut fields = e1();
            fields[at] = field;
            rec(&fields)
        };
        let with =
            |more: &[(&'static str, &'static str)], tokens: &'static str, periods: &'static str| {
                let mut fields = e1();
                fields[4] = ("tokens", tokens);
                fields[5] = ("periods", periods);
                fields.extend_from_slice(more);
                rec(&fields)
            };
        // Not ledger fields.
        for bytes in [
            &b"record"[..],
            b"record 10\npunkt-fold",
            b"record 1\n\xff\n",
            b"\n",
        ] {
            assert_eq!(
                reason(PunktFold::read(bytes), TYPES),
                "its bytes are not ledger fields"
            );
        }
        // Another kind, and nothing at all.
        assert_eq!(
            reason(PunktFold::read(E10), TYPES),
            "its first field is not `record punkt-fold`"
        );
        assert!(reason(PunktFold::read(b""), TYPES).contains("it ends where `record` belongs"));
        // A field missing, out of place, or past the end.
        let mut fields = e1();
        fields.swap(4, 5);
        assert!(reason(PunktFold::read(&rec(&fields)), TYPES).contains("`tokens` belongs"));
        let mut fields = e1();
        fields.remove(3);
        assert!(reason(PunktFold::read(&rec(&fields)), TYPES).contains("`threshold` belongs"));
        let mut fields = e1();
        fields.push(("x", "y"));
        assert!(reason(PunktFold::read(&rec(&fields)), TYPES).contains("where the end belongs"));
        assert!(reason(PunktFold::read(&rec(&e1()[..5])), TYPES)
            .contains("it ends where `periods` belongs"));
        // A number that does not read.
        for tokens in ["-1", "18446744073709551616", "", "1.5", "seven"] {
            assert!(
                reason(PunktFold::read(&change(4, ("tokens", tokens))), TYPES)
                    .contains("`tokens` is not a whole number")
            );
        }
        // Not the one spelling: read as a number, and refused as it is not what is written.
        for (at, field) in [
            (4, ("tokens", "00")),
            (4, ("tokens", "+0")),
            (3, ("threshold", "6/20")),
            (3, ("threshold", "3/10 ")),
            (2, ("alternative", "0.990")),
            (2, ("alternative", "990/1000")),
        ] {
            let said = reason(PunktFold::read(&change(at, field)), TYPES);
            assert!(
                said == "it does not write back to the same bytes"
                    || said.contains("is not an exact number"),
                "{field:?}: {said}"
            );
        }
        // The full stop: one character a splitter takes as a terminator.
        for stop in ["", "..", "a", "7", " ", "\n", ". !"] {
            let said = reason(PunktFold::read(&change(1, ("stop", stop))), TYPES);
            assert!(said.contains("`stop` is not"), "{stop:?}: {said}");
        }
        // The alternative: between 0 and 1.
        for alternative in ["1", "0", "-1/2", "3/2"] {
            assert!(reason(
                PunktFold::read(&change(2, ("alternative", alternative))),
                TYPES
            )
            .contains("not between 0 and 1"));
        }
        // A type the fold could not hold.
        for word in ["1 0 Dr", "1 0 ", "1 0 a b", "1 0  dr", "1 0 a\tb"] {
            let said = reason(PunktFold::read(&with(&[("type", word)], "1", "1")), TYPES);
            assert!(
                said.contains("is not written as a fold holds a type"),
                "{word:?}: {said}"
            );
        }
        // A type that ends in the full stop is read: a fold can hold one (the test above).
        assert!(PunktFold::read(&with(&[("type", "1 0 a.")], "1", "1")).is_ok());
        for value in [
            "1 dr",
            "dr",
            "1  0 dr",
            "-1 0 dr",
            "18446744073709551616 0 dr",
            "1 x dr",
            "",
        ] {
            let said = reason(PunktFold::read(&with(&[("type", value)], "1", "1")), TYPES);
            assert!(
                said.contains("`type` is not two whole numbers and a word"),
                "{value:?}: {said}"
            );
        }
        // Out of order, or twice.
        for types in [
            [("type", "1 0 dr"), ("type", "1 0 dr")],
            [("type", "1 0 dr"), ("type", "1 0 a")],
        ] {
            assert!(reason(PunktFold::read(&with(&types, "2", "2")), TYPES)
                .contains("is out of order or twice"));
        }
        // What a fold's own counting keeps: one forged record for each relation.
        assert!(reason(
            PunktFold::read(&with(&[("type", "1 1 a")], "1", "1")),
            TYPES
        )
        .contains("`tokens` is 1; the types hold 2 tokens"));
        assert!(reason(
            PunktFold::read(&with(&[("type", "1 0 a")], "1", "0")),
            TYPES
        )
        .contains("`periods` is 0; the types hold 1 tokens with a full stop"));
        assert!(reason(
            PunktFold::read(&with(&[("type", "0 1 a")], "1", "1")),
            TYPES
        )
        .contains("`periods` is 1; the types hold 0 tokens with a full stop"));
        let most = "18446744073709551615";
        assert!(reason(
            PunktFold::read(&with(
                &[
                    ("type", "18446744073709551615 0 a"),
                    ("type", "18446744073709551615 0 b")
                ],
                most,
                most
            )),
            TYPES
        )
        .contains("`periods` is 18446744073709551615; the types hold 36893488147419103230"));
        // The controls: each of these reads.
        assert!(PunktFold::read(&with(&[("type", "1 0 a")], "1", "1")).is_ok());
        assert!(PunktFold::read(&with(&[("type", "0 0 a")], "0", "0")).is_ok());
        assert!(PunktFold::read(&with(&[("type", "1 1 a"), ("type", "0 3 b")], "9", "1")).is_ok());
    }

    #[test]
    fn what_a_punkt_context_fold_read_from_bytes_refuses() {
        let change = |changes: &[(usize, (&'static str, &'static str))]| {
            let mut fields = e11();
            for (at, field) in changes {
                fields[*at] = *field;
            }
            rec(&fields)
        };
        let said = |changes: &[(usize, (&'static str, &'static str))]| {
            reason(PunktContextFold::read(&change(changes)), TOKENS)
        };
        assert!(PunktContextFold::read(&change(&[])).is_ok());
        assert_eq!(
            reason(PunktContextFold::read(E1), TOKENS),
            "its first field is not `record punkt-context-fold`"
        );
        assert_eq!(
            reason(PunktContextFold::read(&E11[..E11.len() - 1]), TOKENS),
            "its bytes are not ledger fields"
        );
        // The full stop and the terminators.
        assert!(said(&[(1, ("stop", ".."))]).contains("`stop` is not one character"));
        assert!(said(&[(1, ("stop", ","))]).contains("not among the terminators"));
        assert!(said(&[(2, ("terminators", ". ! ?"))]).contains("not in code-point order"));
        for terminators in ["", "! . a", "! . 7", "! .  ?", "! . .", "!. ?", "! . ?\n"] {
            assert!(
                said(&[(2, ("terminators", terminators))])
                    .contains("`terminators` is not what a splitter takes"),
                "{terminators:?}"
            );
        }
        // The abbreviations, as a fold is given them.
        for abbreviations in ["Inc", "inc.", "inc  ltd", " inc"] {
            assert!(
                said(&[(3, ("abbreviations", abbreviations))]).contains("the abbreviation `"),
                "{abbreviations:?}"
            );
        }
        for abbreviations in ["ltd inc", "inc inc"] {
            assert!(
                said(&[(3, ("abbreviations", abbreviations))]).contains("is out of order or twice")
            );
        }
        assert!(PunktContextFold::read(&change(&[(3, ("abbreviations", "inc ltd"))])).is_ok());
        // The thresholds, the setting and the counts as fields.
        assert!(
            said(&[(4, ("collocation", "7.88x"))]).contains("`collocation` is not an exact number")
        );
        assert_eq!(
            said(&[(5, ("starter", "60/2"))]),
            "it does not write back to the same bytes"
        );
        assert!(said(&[(6, ("ordinals", "true"))]).contains("`ordinals` is not yes or no"));
        assert!(said(&[(7, ("tokens", "-5"))]).contains("`tokens` is not a whole number"));
        assert_eq!(
            said(&[(8, ("sure", "01"))]),
            "it does not write back to the same bytes"
        );
        // Counts no fold could hold: after past count, a fact that is none of the four, an
        // upper-case inside a sentence with no upper-case, a lower-case after a boundary with no
        // lower-case or with no token after one, a fact of a type never counted.
        for number in [
            "1 2 0", "1 0 16", "1 0 4", "1 0 8", "1 1 8", "0 0 1", "1 0", "1 0 0 0", "1 0 256",
            "x 0 0",
        ] {
            assert!(
                said(&[(9, ("number", number))])
                    .contains("`number` is not counts a fold could hold"),
                "{number:?}"
            );
        }
        for value in [
            "1 0 16 a", "1 0 8 a", "1 0 4 a", "1 2 2 a", "0 0 0 a", "1 0 a", "1 0 2",
        ] {
            assert!(
                said(&[(10, ("type", value))])
                    .contains("`type` is not counts a fold could hold and a word"),
                "{value:?}"
            );
        }
        // A lower-case after a sure boundary, with a token after one: read.
        assert!(PunktContextFold::read(&change(&[(11, ("type", "2 1 10 the"))])).is_ok());
        assert!(PunktContextFold::read(&change(&[(11, ("type", "2 1 15 the"))])).is_ok());
        // A type as a fold holds one.
        for value in [
            "1 0 2 A",
            "1 0 2 12",
            "1 0 2 ##number##",
            "1 0 2 ",
            "1 0 2 a b",
            "1 0 2 \u{663}",
        ] {
            assert!(
                said(&[(10, ("type", value))]).contains("is not written as a fold holds a type"),
                "{value:?}"
            );
        }
        assert!(
            said(&[(10, ("type", "1 0 2 the")), (11, ("type", "1 0 2 a"))])
                .contains("is out of order or twice")
        );
        assert!(said(&[(10, ("type", "2 1 3 the"))]).contains("is out of order or twice"));
        // The sums.
        assert!(said(&[(7, ("tokens", "3"))]).contains("`tokens` is 3; the types hold 4 tokens"));
        assert!(said(&[(8, ("sure", "0"))])
            .contains("`sure` is 0; the types hold 1 tokens after a sure boundary"));
        assert!(said(&[(8, ("sure", "6"))]).contains("`sure` is 6;"));
        // The pairs.
        for pair in [
            "0 ##number## the",
            "1 ##number##",
            "1 ##number## the x",
            "x ##number## the",
        ] {
            assert!(
                said(&[(12, ("pair", pair))])
                    .contains("`pair` is not a count of at least 1 and two types"),
                "{pair:?}"
            );
        }
        assert!(said(&[(12, ("pair", "1 ##number## an"))])
            .contains("names a type the fold does not hold"));
        assert!(said(&[(12, ("pair", "1 b the"))]).contains("names a type the fold does not hold"));
        assert!(said(&[(12, ("pair", "1  the"))]).contains("names a type the fold does not hold"));
        assert!(said(&[(9, ("number", "0 0 0"))]).contains("names a type the fold does not hold"));
        assert!(said(&[(12, ("pair", "2 ##number## the"))])
            .contains("the pairs that begin with `##number##` are counted 2 times"));
        assert!(said(&[
            (9, ("number", "3 0 0")),
            (10, ("type", "1 0 2 a")),
            (12, ("pair", "3 ##number## a")),
            (7, ("tokens", "6"))
        ])
        .contains("the pairs that end in `a` are counted 3 times"));
        let mut fields = e11();
        fields.push(("pair", "1 ##number## the"));
        assert!(reason(PunktContextFold::read(&rec(&fields)), TOKENS)
            .contains("is out of order or twice"));
        let mut fields = e11();
        fields.push(("pair", "1 ##number## a"));
        assert!(reason(PunktContextFold::read(&rec(&fields)), TOKENS)
            .contains("is out of order or twice"));
        let mut fields = e11();
        fields.push(("type", "1 0 2 zed"));
        assert!(
            reason(PunktContextFold::read(&rec(&fields)), TOKENS).contains("where the end belongs")
        );
        // Two pairs of one first type, in order, each within its counts: read.
        let mut fields = e11();
        fields[7] = ("tokens", "9");
        fields[9] = ("number", "2 0 0");
        fields[12] = ("pair", "1 ##number## a");
        fields.push(("pair", "1 ##number## the"));
        fields.push(("pair", "1 a ##number##"));
        assert!(PunktContextFold::read(&rec(&fields)).is_ok());
    }

    /// The reader judges every mark once, so a record of many terminators takes time in its
    /// length: 320,000 marks, 1.6 MB, read in milliseconds where a repeat test against every
    /// earlier mark took seconds in a release build and minutes in a debug one.
    #[test]
    fn a_type_of_full_stops_alone_is_refused() {
        // No call makes one: `add`'s word is the lower case of a run that begins with an
        // alphanumeric, and `add_counts` refuses a word that ends in the full stop. Its length
        // would be 0, which `result()` divides by.
        let head = b"record 10\npunkt-fold\nstop 1\n.\nalternative 6\n99/100\nthreshold 4\n3/10\n";
        for (tokens, periods, ty) in [
            ("2", "1", "1 1 ."),
            ("1", "1", "1 0 ."),
            ("4", "1", "1 3 ..."),
        ] {
            let mut b = head.to_vec();
            b.extend(
                format!(
                    "tokens {}\n{tokens}\nperiods {}\n{periods}\ntype {}\n{ty}\n",
                    tokens.len(),
                    periods.len(),
                    ty.len()
                )
                .into_bytes(),
            );
            let refused = PunktFold::read(&b).unwrap_err();
            assert!(
                matches!(&refused, Error::OutsideDomain { reason, .. }
                    if reason.contains("is not written as a fold holds a type")),
                "{ty}: {refused:?}"
            );
        }
        // A type that holds a letter beside the full stop still reads.
        let mut b = head.to_vec();
        b.extend(b"tokens 1\n1\nperiods 1\n1\ntype 6\n1 0 .a\n");
        assert!(PunktFold::read(&b).is_ok());
    }

    #[test]
    fn a_context_fold_of_many_terminators_reads_in_linear_time() {
        let marks: Vec<String> = (0u32..=0x10FFFF)
            .filter_map(char::from_u32)
            .filter(|c| !c.is_alphanumeric() && !c.is_whitespace())
            .take(320_000)
            .map(|c| c.to_string())
            .collect();
        let joined = marks.join(" ");
        let fields = [
            ("record", "punkt-context-fold"),
            ("stop", marks[0].as_str()),
            ("terminators", joined.as_str()),
            ("abbreviations", ""),
            ("collocation", "197/25"),
            ("starter", "30"),
            ("ordinals", "yes"),
            ("tokens", "0"),
            ("sure", "0"),
            ("number", "0 0 0"),
        ];
        let bytes = rec(&fields);
        let start = std::time::Instant::now();
        let fold = PunktContextFold::read(&bytes).expect("a fold of 320,000 terminators");
        let took = start.elapsed();
        assert_eq!(fold.bytes(), bytes);
        let bound = if cfg!(debug_assertions) {
            20_000
        } else {
            1_000
        };
        assert!(took < std::time::Duration::from_millis(bound), "{took:?}");
    }
}
