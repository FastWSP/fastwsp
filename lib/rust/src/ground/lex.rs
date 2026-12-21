//! `lex`: sentences, words and terms, by lists and rules the caller hands in, and the hashing
//! trick.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - LEX-SPLIT sentences and words by fixed rules over delivered lists: [`Splitter`], [`Pieces`], implemented
//! - LEX-PORTER suffix stripping by rules in Porter's notation: [`SuffixRules`], [`TermMap`], implemented
//! - LEX-HASHING the hashing trick, on FNV-1a: [`hashed_counts`], [`fnv1a64`], [`Vocabulary`], implemented
//! - LEX-TEXTTILING TextTiling's block comparison, gap scores in fixed point: [`block_scores`], implemented
//! - LEX-TEXTTILING-DEPTH TextTiling's depths and boundaries, on any exact gap scores: [`tile`], [`Tiling`], [`Cutoff`], implemented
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
//!
//! A text value's lines are separated by line breaks; a final line break is optional on reading
//! and always written. Items on a line are separated by spaces, and extra spaces are allowed on
//! reading; [`Splitter::bytes`] and the others write the one canonical form, so a value's digest
//! does not depend on how it was spaced.

use std::collections::{BTreeMap, BTreeSet};

use crate::ground::num::Rational;
use crate::ground::seed::fnv1a;
use crate::ground::text::{hex, sha256};
use crate::Error;

const OP_HASH: &str = "the hashing trick";
const OP_PIECES: &str = "pieces";
const OP_VOCABULARY: &str = "a vocabulary";
const OP_TILING: &str = "text tiling";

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

/// Items that are one character each, distinct and not spaces.
fn chars(items: &[&str], what: &str) -> Result<Vec<char>, String> {
    let mut out = Vec::new();
    for item in items {
        let mut cs = item.chars();
        match (cs.next(), cs.next()) {
            (Some(c), None) if !c.is_whitespace() => {
                if out.contains(&c) {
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
