//! `lex`: sentences, words and terms, by lists and rules the caller hands in, the hashing trick,
//! the abbreviations a text's own counts give, and the likelihood ratio that compares two counts.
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
use crate::ground::text::{hex, sha256};
use crate::Error;

const OP_HASH: &str = "the hashing trick";
const OP_PIECES: &str = "pieces";
const OP_VOCABULARY: &str = "a vocabulary";
const OP_TILING: &str = "text tiling";
const OP_SPLITTER: &str = "a splitter's abbreviations";
const OP_PUNKT: &str = "Punkt's type stage";
const OP_DUNNING: &str = "the log-likelihood ratio";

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
/// which decides each full stop from the token after it.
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
        let bad = |reason: &str| refuse(OP_PUNKT, format!("the type `{word}` {reason}"));
        if word.is_empty() || word.chars().any(char::is_whitespace) {
            return Err(bad("is empty or holds a space"));
        }
        if lower(word) != word {
            return Err(bad("is not lower-cased"));
        }
        if word.ends_with(self.stop) {
            return Err(bad("is written without its final full stop"));
        }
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
