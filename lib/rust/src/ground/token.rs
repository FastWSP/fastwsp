//! `token`: words, sentences and the words of an identifier, as offsets that tile the text.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - TOKEN-SPAN words and sentences as offsets that tile the text: [`Tokens`], [`words`], [`sentences`], [`check_words`], [`check_sentences`], [`MAX_PIECES`], [`GAP`], [`WORD`], [`NUMBER`], implemented
//! - TOKEN-NAMES an identifier cut into words by a delivered rule table: [`NameRules`], [`name`], [`name_words`], [`check_name`], [`MAX_RULES`], [`NAME_START`], [`NAME_CUT`], implemented
//!
//! **A tiling.** A [`Tokens`] cuts a text into pieces that leave nothing out: the first starts at
//! 0, each starts where the one before ends, and the last ends at the text's length. A piece is a
//! token, with a label, or a gap, the stretch between two tokens, with the label [`GAP`]. So
//! every byte of the text lies in exactly one piece, and the place of one answer (a word) can be
//! looked up in another (a sentence) by [`Tokens::at`]. The value holds offsets and labels and no
//! text.
//!
//! **The rules are the splitter's, and the lists are delivered.** [`words`] and [`sentences`]
//! give the offsets of exactly what [`Splitter::words`] and [`Splitter::split`] give as text:
//! not one rule is added, and the lists are the splitter's own. [`name`] cuts an identifier by a
//! [`NameRules`], a table the caller hands in: which characters part words, and between which
//! classes of character a word begins. A class is one of five the standard library decides (a
//! letter, an upper-case letter, a lower-case letter, a digit, any character); no writing style
//! has a name here, and nothing about a language is held.
//!
//! **Each answer can be checked apart.** [`check_words`], [`check_sentences`] and
//! [`check_name`] read the text, the delivered value and the answer, and call none of the
//! functions that made it. Offsets are bytes of UTF-8; [`Tokens::convert`] gives the same pieces
//! in scalar values or UTF-16 units. A value has one byte form, written by [`Tokens::bytes`],
//! named by [`Tokens::digest`] and read back by [`Tokens::read`]: the line `token-spans 1`, then
//! little-endian fields, as the byte forms of `span` are.

use crate::ground::lex::Splitter;
use crate::ground::span::{Span, Unit, UnitIndex};
use crate::ground::text::{hex, sha256};
use crate::Error;

/// The most pieces one [`Tokens`] may hold, gaps included, `2^22`: 48 MiB of pieces where an
/// offset is 8 bytes.
pub const MAX_PIECES: usize = 1 << 22;

/// The most separators, and the most cut rules, a [`NameRules`] may hold.
pub const MAX_RULES: usize = 64;

/// The label of a piece that is no token: the stretch between two tokens.
pub const GAP: u32 = 0;

/// The label [`words`] gives a word that starts with a letter.
pub const WORD: u32 = 1;

/// The label [`words`] gives a word that starts with a digit.
pub const NUMBER: u32 = 2;

/// The label [`name`] gives the first word of a run: one at the start of the name or after a gap.
pub const NAME_START: u32 = 1;

/// The label [`name`] gives a word begun by cut rule `k` is `NAME_CUT + k`.
pub const NAME_CUT: u32 = 2;

const HEADER: &str = "token-spans 1\n";

const OP_TOKENS: &str = "tokens";
const OP_READ: &str = "tokens read from bytes";
const OP_WORDS: &str = "word offsets";
const OP_SENTENCES: &str = "sentence offsets";
const OP_NAME: &str = "an identifier's words";

const LETTER: u8 = 1;
const UPPER: u8 = 2;
const LOWER: u8 = 4;
const DIGIT: u8 = 8;
const ANY: u8 = 16;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// A whole number of up to eight bytes, little-endian.
fn le(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .rev()
        .fold(0, |value, &byte| (value << 8) | u64::from(byte))
}

// TOKEN-SPAN

/// A text cut into pieces that tile it (TOKEN-SPAN): tokens, each with a label, and the gaps
/// between them, each with the label [`GAP`].
///
/// The pieces are never empty, the first starts at 0, each starts where the one before ends and
/// the last ends at the length; no two gaps stand side by side, while two tokens may. The offsets
/// are counted in one [`Unit`], and the value holds no text: 12 bytes a piece on a 64-bit
/// platform.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::Splitter;
/// use fastwsp::ground::token::{self, Tokens, GAP, NUMBER, WORD};
///
/// let splitter = Splitter::read(
///     "splitter\nterminators . ! ?\nclosers\nopeners\nabbreviations\ninitials no\n\
///      list-markers\napostrophes '\njoiners . ,",
/// )?;
/// let text = "It's 2.5 m.";
/// let words = token::words(&splitter, text)?;
/// let labels: Vec<u32> = words.pieces().iter().map(|piece| piece.label()).collect();
/// assert_eq!(labels, [WORD, GAP, NUMBER, GAP, WORD, GAP]);
/// let texts: Vec<&str> = words.tokens().iter().map(|t| &text[t.start()..t.end()]).collect();
/// assert_eq!(texts, ["It's", "2.5", "m"]);
/// // Byte 6 is in piece 2, the number; the bytes read back as the same value.
/// assert_eq!(words.at(6), Some(2));
/// assert_eq!(Tokens::read(&words.bytes())?, words);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tokens {
    unit: Unit,
    len: usize,
    ends: Vec<usize>,
    labels: Vec<u32>,
}

impl Tokens {
    /// The tiling of a text of `len` units by `pieces`, in order, a gap being a piece with the
    /// label [`GAP`].
    ///
    /// Refused with `OutsideDomain`: a piece that does not start where the one before ends (the
    /// first at 0), an empty piece, two gaps side by side, pieces that do not end at `len`, and
    /// more than [`MAX_PIECES`] pieces.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::span::{Span, Unit};
    /// use fastwsp::ground::token::Tokens;
    ///
    /// let pieces = [Span::new(0, 2, 1)?, Span::new(2, 3, 0)?, Span::new(3, 5, 1)?];
    /// let tokens = Tokens::new(Unit::Byte, 5, &pieces)?;
    /// assert_eq!((tokens.len(), tokens.count(), tokens.tokens().len()), (5, 3, 2));
    /// // A hole between two pieces is refused.
    /// assert!(Tokens::new(Unit::Byte, 5, &[pieces[0], pieces[2]]).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(unit: Unit, len: usize, pieces: &[Span]) -> Result<Tokens, Error> {
        if pieces.len() > MAX_PIECES {
            return Err(refuse(
                OP_TOKENS,
                format!("{} pieces, and at most {MAX_PIECES} are held", pieces.len()),
            ));
        }
        let mut ends = Vec::with_capacity(pieces.len());
        let mut labels: Vec<u32> = Vec::with_capacity(pieces.len());
        let mut at = 0;
        for (i, piece) in pieces.iter().enumerate() {
            if piece.start() != at {
                return Err(refuse(
                    OP_TOKENS,
                    format!(
                        "piece {i} starts at {}, where the pieces before it end at {at}",
                        piece.start()
                    ),
                ));
            }
            if piece.is_empty() {
                return Err(refuse(OP_TOKENS, format!("piece {i} is empty")));
            }
            if piece.label() == GAP && labels.last() == Some(&GAP) {
                return Err(refuse(
                    OP_TOKENS,
                    format!("piece {i} and the piece before it are both gaps"),
                ));
            }
            at = piece.end();
            ends.push(at);
            labels.push(piece.label());
        }
        if at != len {
            return Err(refuse(
                OP_TOKENS,
                format!("the pieces end at {at} and the length is {len}"),
            ));
        }
        Ok(Tokens {
            unit,
            len,
            ends,
            labels,
        })
    }

    /// The unit its offsets are counted in.
    pub fn unit(&self) -> Unit {
        self.unit
    }

    /// The text's length, in that unit.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether the text is empty: then there is no piece.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// How many pieces it holds, gaps included.
    pub fn count(&self) -> usize {
        self.ends.len()
    }

    /// Piece `i`, a gap with the label [`GAP`]; `None` past the last.
    pub fn piece(&self, i: usize) -> Option<Span> {
        let end = *self.ends.get(i)?;
        let label = *self.labels.get(i)?;
        let before = i.checked_sub(1).and_then(|k| self.ends.get(k));
        Span::new(before.copied().unwrap_or(0), end, label).ok()
    }

    /// Every piece, in order.
    pub fn pieces(&self) -> Vec<Span> {
        (0..self.count()).filter_map(|i| self.piece(i)).collect()
    }

    /// The pieces that are not gaps, in order.
    pub fn tokens(&self) -> Vec<Span> {
        (0..self.count())
            .filter_map(|i| self.piece(i))
            .filter(|piece| piece.label() != GAP)
            .collect()
    }

    /// The index of the one piece that holds `offset`, `start ≤ offset < end`; `None` at the
    /// length and past it. It is a binary search of the ends.
    pub fn at(&self, offset: usize) -> Option<usize> {
        if offset >= self.len {
            return None;
        }
        Some(self.ends.partition_point(|&end| end <= offset))
    }

    /// The same pieces with every offset counted in `to`: each end is
    /// [`UnitIndex::convert`] of it, the labels and the count unchanged. `text` is the text the
    /// tokens and the index were made from.
    ///
    /// Refused with whatever [`UnitIndex::convert`] refuses, passed on unchanged: an index of
    /// another text, an end past the text, an end inside a character. That holds where `to` is
    /// the value's own unit too: every end is still checked against the index, and an equal value
    /// is returned.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::span::{Span, Unit, UnitIndex};
    /// use fastwsp::ground::token::Tokens;
    ///
    /// // "é" is two bytes, one scalar value and one UTF-16 unit.
    /// let text = "é b";
    /// let bytes = Tokens::new(
    ///     Unit::Byte,
    ///     4,
    ///     &[Span::new(0, 2, 1)?, Span::new(2, 3, 0)?, Span::new(3, 4, 1)?],
    /// )?;
    /// let index = UnitIndex::new(text, 16)?;
    /// let scalars = bytes.convert(text, &index, Unit::Scalar)?;
    /// assert_eq!(scalars.pieces()[2], Span::new(2, 3, 1)?);
    /// assert_eq!(scalars.convert(text, &index, Unit::Byte)?, bytes);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn convert(&self, text: &str, index: &UnitIndex, to: Unit) -> Result<Tokens, Error> {
        let mut ends = Vec::with_capacity(self.ends.len());
        for &end in &self.ends {
            ends.push(index.convert(text, end, self.unit, to)?);
        }
        Ok(Tokens {
            unit: to,
            len: index.convert(text, self.len, self.unit, to)?,
            ends,
            labels: self.labels.clone(),
        })
    }

    /// The bytes, `31 + 12 · pieces` of them: the line `token-spans 1`, one byte for the unit
    /// (0 byte, 1 scalar, 2 utf16), the length and the number of pieces, 8 bytes each, then each
    /// piece's end, 8 bytes, and its label, 4 bytes, every number little-endian. A piece's start
    /// is not written: it is the end before it.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(31 + 12 * self.ends.len());
        out.extend_from_slice(HEADER.as_bytes());
        out.push(
            Unit::ALL
                .iter()
                .position(|unit| *unit == self.unit)
                .map_or(0, |at| at as u8),
        );
        out.extend_from_slice(&(self.len as u64).to_le_bytes());
        out.extend_from_slice(&(self.ends.len() as u64).to_le_bytes());
        for (end, label) in self.ends.iter().zip(&self.labels) {
            out.extend_from_slice(&(*end as u64).to_le_bytes());
            out.extend_from_slice(&label.to_le_bytes());
        }
        out
    }

    /// The SHA-256 of [`Tokens::bytes`], in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The value whose bytes these are. It reads structure, not truth: whether the pieces are
    /// the words of a text is [`check_words`]'s question.
    ///
    /// Refused with `OutsideDomain`, the reason naming the field: bytes [`Tokens::bytes`] would
    /// not write (another header or length, a unit that is not 0, 1 or 2, more than
    /// [`MAX_PIECES`] pieces, an end that is not past the end before it, a last end that is not
    /// the length, two gaps side by side). Refused with `Overflow`: a number past the
    /// platform's `usize`.
    pub fn read(bytes: &[u8]) -> Result<Tokens, Error> {
        let body = bytes
            .strip_prefix(HEADER.as_bytes())
            .ok_or_else(|| refuse(OP_READ, format!("the header is not {HEADER:?}")))?;
        let (Some(head), Some(pieces)) = (body.get(..17), body.get(17..)) else {
            return Err(refuse(
                OP_READ,
                "the bytes end inside the unit, the length or the number of pieces",
            ));
        };
        let size = |field: &[u8]| {
            usize::try_from(le(field)).map_err(|_| Error::Overflow { operation: OP_READ })
        };
        let unit = *Unit::ALL.get(usize::from(head[0])).ok_or_else(|| {
            refuse(
                OP_READ,
                format!("the unit is {}, where 0, 1 and 2 are units", head[0]),
            )
        })?;
        let len = size(&head[1..9])?;
        let n = le(&head[9..17]);
        if n > MAX_PIECES as u64 {
            return Err(refuse(
                OP_READ,
                format!("the number of pieces is {n}, and at most {MAX_PIECES} are held"),
            ));
        }
        let n = n as usize;
        if pieces.len() != 12 * n {
            return Err(refuse(
                OP_READ,
                format!(
                    "{} bytes, where {n} pieces take {}",
                    bytes.len(),
                    31 + 12 * n
                ),
            ));
        }
        let mut ends = Vec::with_capacity(n);
        let mut labels: Vec<u32> = Vec::with_capacity(n);
        let mut last = 0;
        for (k, piece) in pieces.as_chunks::<12>().0.iter().enumerate() {
            let end = size(&piece[..8])?;
            let label = le(&piece[8..]) as u32;
            if end <= last {
                return Err(refuse(
                    OP_READ,
                    format!("the end of piece {k} is {end}, not past the end before it, {last}"),
                ));
            }
            if label == GAP && labels.last() == Some(&GAP) {
                return Err(refuse(
                    OP_READ,
                    format!("piece {k} and the piece before it are both gaps"),
                ));
            }
            last = end;
            ends.push(end);
            labels.push(label);
        }
        if last != len {
            return Err(refuse(
                OP_READ,
                format!("the last end is {last} and the length is {len}"),
            ));
        }
        Ok(Tokens {
            unit,
            len,
            ends,
            labels,
        })
    }
}

/// The pieces of a text as they are found, in order: each one's end and label, in bytes.
struct Found {
    ends: Vec<usize>,
    labels: Vec<u32>,
    operation: &'static str,
}

impl Found {
    fn new(operation: &'static str) -> Self {
        Self {
            ends: Vec::new(),
            labels: Vec::new(),
            operation,
        }
    }

    fn push(&mut self, end: usize, label: u32) -> Result<(), Error> {
        if self.ends.len() >= MAX_PIECES {
            return Err(refuse(
                self.operation,
                format!("the text gives more than {MAX_PIECES} pieces"),
            ));
        }
        self.ends.push(end);
        self.labels.push(label);
        Ok(())
    }

    /// A gap from the last piece's end to `start`, if they are not the same place.
    fn gap_to(&mut self, start: usize) -> Result<(), Error> {
        if start > self.ends.last().copied().unwrap_or(0) {
            self.push(start, GAP)?;
        }
        Ok(())
    }

    fn tokens(mut self, len: usize) -> Tokens {
        self.ends.shrink_to_fit();
        self.labels.shrink_to_fit();
        Tokens {
            unit: Unit::Byte,
            len,
            ends: self.ends,
            labels: self.labels,
        }
    }
}

/// A splitter's apostrophes and its joiners, as its text lists them.
fn joins(splitter: &Splitter) -> (Vec<char>, Vec<char>) {
    let text = splitter.text();
    let list = |name: &str| -> Vec<char> {
        text.split('\n')
            .filter_map(|line| line.strip_prefix(name))
            .flat_map(|items| items.split(' ').filter_map(|item| item.chars().next()))
            .collect()
    };
    (list("apostrophes"), list("joiners"))
}

/// The words of a text as offsets (TOKEN-SPAN): the words [`Splitter::words`] gives, each where
/// it stands, in bytes, and the stretches between them as gaps.
///
/// A word that starts with a letter is a [`WORD`]: a run of letters, with an apostrophe of the
/// splitter inside it between two letters. One that starts with a digit is a [`NUMBER`]: a run of
/// digits, with a joiner of the splitter inside it between two digits. Every other character is
/// in a gap. A token's text, each apostrophe replaced by the first one listed and then
/// lower-cased, is the word [`Splitter::words`] gives in that place.
///
/// Refused with `OutsideDomain`: a text that gives more than [`MAX_PIECES`] pieces.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::Splitter;
/// use fastwsp::ground::token::{check_words, words, NUMBER, WORD};
///
/// let splitter = Splitter::read(
///     "splitter\nterminators . ! ?\nclosers\nopeners\nabbreviations\ninitials no\n\
///      list-markers\napostrophes '\njoiners . ,",
/// )?;
/// let text = "1,000.5x";
/// let found = words(&splitter, text)?;
/// // Two tokens that abut: a number, then a word.
/// let seen: Vec<(usize, usize, u32)> =
///     found.pieces().iter().map(|p| (p.start(), p.end(), p.label())).collect();
/// assert_eq!(seen, [(0, 7, NUMBER), (7, 8, WORD)]);
/// assert!(check_words(&splitter, text, &found));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn words(splitter: &Splitter, text: &str) -> Result<Tokens, Error> {
    let (apostrophes, joiners) = joins(splitter);
    let letter = |c: char| c.is_alphabetic() && !c.is_numeric();
    let mut found = Found::new(OP_WORDS);
    let mut at = 0;
    while let Some(first) = text.get(at..).and_then(|rest| rest.chars().next()) {
        let number = first.is_numeric();
        if !number && !letter(first) {
            at += first.len_utf8();
            continue;
        }
        let inside = |c: char| if number { c.is_numeric() } else { letter(c) };
        let joining: &[char] = if number { &joiners } else { &apostrophes };
        found.gap_to(at)?;
        let mut end = at + first.len_utf8();
        loop {
            let mut ahead = text.get(end..).unwrap_or("").chars();
            match (ahead.next(), ahead.next()) {
                (Some(c), _) if inside(c) => end += c.len_utf8(),
                (Some(c), Some(next)) if joining.contains(&c) && inside(next) => {
                    end += c.len_utf8();
                }
                _ => break,
            }
        }
        found.push(end, if number { NUMBER } else { WORD })?;
        at = end;
    }
    found.gap_to(text.len())?;
    Ok(found.tokens(text.len()))
}

/// The sentences of a text as offsets (TOKEN-SPAN): the sentences [`Splitter::split`] gives,
/// each where it stands, in bytes, labelled with the number of its paragraph counted from 1, and
/// the white space between them as gaps.
///
/// The splitter rewrites line ends, trims lines and joins them by one space, and it neither
/// drops, adds nor reorders a character that is not white space. So sentence `k` is found by
/// counting: it starts at the next character that is not white space and ends after as many of
/// them as the splitter's sentence `k` holds. A token's text is that sentence once every run of
/// white space that holds a line break is read as one space.
///
/// Refused with `OutsideDomain`: a text that gives more than [`MAX_PIECES`] pieces. The call
/// holds what [`Splitter::split`] holds while it runs; the value it returns holds no text.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::Splitter;
/// use fastwsp::ground::token::{check_sentences, sentences};
///
/// let splitter = Splitter::read(
///     "splitter\nterminators . ! ?\nclosers\nopeners\nabbreviations dr\ninitials no\n\
///      list-markers\napostrophes\njoiners",
/// )?;
/// let text = "Dr. Lee came. It\nrained!\n\nDid it?";
/// let found = sentences(&splitter, text)?;
/// let seen: Vec<(&str, u32)> =
///     found.tokens().iter().map(|t| (&text[t.start()..t.end()], t.label())).collect();
/// assert_eq!(seen, [("Dr. Lee came.", 1), ("It\nrained!", 1), ("Did it?", 2)]);
/// assert!(check_sentences(&splitter, text, &found));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn sentences(splitter: &Splitter, text: &str) -> Result<Tokens, Error> {
    let split = splitter.split(text);
    let mut found = Found::new(OP_SENTENCES);
    let mut characters = text.char_indices();
    for (p, paragraph) in split.paragraphs().iter().enumerate() {
        let label = u32::try_from(p + 1)
            .map_err(|_| refuse(OP_SENTENCES, "the text has more than 2^32 - 1 paragraphs"))?;
        for sentence in paragraph {
            let mut left = sentence.chars().filter(|c| !c.is_whitespace()).count();
            let mut token: Option<(usize, usize)> = None;
            while left > 0 {
                let Some((at, c)) = characters.next() else {
                    break;
                };
                if c.is_whitespace() {
                    continue;
                }
                token = Some((token.map_or(at, |(start, _)| start), at + c.len_utf8()));
                left -= 1;
            }
            if let Some((start, end)) = token {
                found.gap_to(start)?;
                found.push(end, label)?;
            }
        }
    }
    found.gap_to(text.len())?;
    Ok(found.tokens(text.len()))
}

/// Whether `tokens` holds the words of `text` under `splitter` (TOKEN-SPAN).
///
/// It tests, in this order: that the offsets are bytes, the length is the text's and every end
/// is a character boundary; that every label is [`GAP`], [`WORD`] or [`NUMBER`]; that the
/// tokens' texts, each apostrophe replaced by the first one listed and then lower-cased, are the
/// words [`Splitter::words`] gives, one for one; that a token is a [`WORD`] exactly when it
/// starts with a letter and a [`NUMBER`] exactly when it starts with a digit; and that the
/// splitter finds no word in a gap. It calls [`Splitter::words`], which gives text and no
/// offsets, and never [`words`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::Splitter;
/// use fastwsp::ground::span::{Span, Unit};
/// use fastwsp::ground::token::{check_words, words, Tokens, WORD};
///
/// let splitter = Splitter::read(
///     "splitter\nterminators .\nclosers\nopeners\nabbreviations\ninitials no\n\
///      list-markers\napostrophes\njoiners",
/// )?;
/// assert!(check_words(&splitter, "to be", &words(&splitter, "to be")?));
/// // One token over the whole text is not its words.
/// let forged = Tokens::new(Unit::Byte, 5, &[Span::new(0, 5, WORD)?])?;
/// assert!(!check_words(&splitter, "to be", &forged));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_words(splitter: &Splitter, text: &str, tokens: &Tokens) -> bool {
    if tokens.unit != Unit::Byte || tokens.len != text.len() {
        return false;
    }
    if tokens.ends.iter().any(|&end| !text.is_char_boundary(end)) {
        return false;
    }
    if tokens
        .labels
        .iter()
        .any(|&l| l != GAP && l != WORD && l != NUMBER)
    {
        return false;
    }
    let listed = splitter.text();
    let apostrophes: Vec<char> = listed
        .split('\n')
        .find_map(|line| line.strip_prefix("apostrophes"))
        .map_or_else(Vec::new, |line| {
            line.chars().filter(|c| *c != ' ').collect()
        });
    let expected = splitter.words(text);
    let mut expected = expected.iter();
    let mut start = 0;
    for (&end, &label) in tokens.ends.iter().zip(&tokens.labels) {
        let Some(piece) = text.get(start..end) else {
            return false;
        };
        start = end;
        if label == GAP {
            if !splitter.words(piece).is_empty() {
                return false;
            }
            continue;
        }
        let first = piece.chars().next();
        let digit = first.is_some_and(char::is_numeric);
        let letter = first.is_some_and(|c| c.is_alphabetic() && !c.is_numeric());
        if (label == NUMBER) != digit || (label == WORD) != letter {
            return false;
        }
        let word: String = piece
            .chars()
            .map(|c| match apostrophes.first() {
                Some(first) if apostrophes.contains(&c) => *first,
                _ => c,
            })
            .flat_map(char::to_lowercase)
            .collect();
        if expected.next() != Some(&word) {
            return false;
        }
    }
    expected.next().is_none()
}

/// A text with every run of white space that holds a line break read as one space, as the
/// splitter joins lines.
fn squeeze(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut held = String::new();
    let mut broken = false;
    for c in text.chars().chain(std::iter::once('\0')) {
        if c.is_whitespace() {
            broken |= c == '\n' || c == '\r';
            held.push(c);
            continue;
        }
        if broken {
            out.push(' ');
        } else {
            out.push_str(&held);
        }
        held.clear();
        broken = false;
        out.push(c);
    }
    out.pop();
    out
}

/// Whether `tokens` holds the sentences of `text` under `splitter` (TOKEN-SPAN).
///
/// It tests, in this order: that the offsets are bytes, the length is the text's and every end
/// is a character boundary; that every gap is white space alone; that each token's text, with
/// every run of white space that holds a line break read as one space, is the sentence
/// [`Splitter::split`] gives in that place, one for one; and that each label is the number of
/// that sentence's paragraph, counted from 1. It calls [`Splitter::split`], which gives text
/// and no offsets, and never [`sentences`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::lex::Splitter;
/// use fastwsp::ground::span::{Span, Unit};
/// use fastwsp::ground::token::{check_sentences, sentences, Tokens};
///
/// let splitter = Splitter::read(
///     "splitter\nterminators .\nclosers\nopeners\nabbreviations\ninitials no\n\
///      list-markers\napostrophes\njoiners",
/// )?;
/// let text = "It came. It went.";
/// assert!(check_sentences(&splitter, text, &sentences(&splitter, text)?));
/// // Two sentences given as one are refused.
/// let merged = Tokens::new(Unit::Byte, 17, &[Span::new(0, 17, 1)?])?;
/// assert!(!check_sentences(&splitter, text, &merged));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_sentences(splitter: &Splitter, text: &str, tokens: &Tokens) -> bool {
    if tokens.unit != Unit::Byte || tokens.len != text.len() {
        return false;
    }
    if tokens.ends.iter().any(|&end| !text.is_char_boundary(end)) {
        return false;
    }
    let split = splitter.split(text);
    let mut expected = split
        .paragraphs()
        .iter()
        .enumerate()
        .flat_map(|(p, paragraph)| paragraph.iter().map(move |sentence| (p, sentence)));
    let mut start = 0;
    for (&end, &label) in tokens.ends.iter().zip(&tokens.labels) {
        let Some(piece) = text.get(start..end) else {
            return false;
        };
        start = end;
        if label == GAP {
            if !piece.chars().all(char::is_whitespace) {
                return false;
            }
            continue;
        }
        match expected.next() {
            Some((p, sentence))
                if u32::try_from(p + 1) == Ok(label) && squeeze(piece) == *sentence => {}
            _ => return false,
        }
    }
    expected.next().is_none()
}

// TOKEN-NAMES

/// The classes a character is of, as the bits a cut rule asks for.
fn classes(c: char) -> u8 {
    let letter = c.is_alphabetic() && !c.is_numeric();
    let mut bits = ANY;
    if letter {
        bits |= LETTER;
        if c.is_uppercase() {
            bits |= UPPER;
        }
        if c.is_lowercase() {
            bits |= LOWER;
        }
    }
    if c.is_numeric() {
        bits |= DIGIT;
    }
    bits
}

/// One side of a cut rule as the bit each of its class letters asks for, if it is one to four
/// class letters.
fn side(letters: &str) -> Option<Vec<u8>> {
    let bits: Option<Vec<u8>> = letters
        .chars()
        .map(|class| match class {
            'a' => Some(LETTER),
            'U' => Some(UPPER),
            'l' => Some(LOWER),
            '9' => Some(DIGIT),
            'x' => Some(ANY),
            _ => None,
        })
        .collect();
    bits.filter(|bits| (1..=4).contains(&bits.len()))
}

/// A line `name item item …`: its items, or why not.
fn items<'a>(line: &'a str, name: &str) -> Result<Vec<&'a str>, String> {
    let mut words = line.split(' ').filter(|word| !word.is_empty());
    match words.next() {
        Some(word) if word == name => Ok(words.collect()),
        _ => Err(format!("this line is `{name}` and its items")),
    }
}

/// How an identifier is cut into words (TOKEN-NAMES): the characters that part words, and the
/// cut rules, each naming the classes of character between which a word begins. The table is a
/// value the caller hands in; nothing about a writing style is built in.
///
/// Its text is three lines joined by one line feed, with none at the end:
///
/// ```text
/// names
/// separators _ - .
/// cuts l|U U|Ul a|9 9|a
/// ```
///
/// A separator is one character that is not white space, listed once. A cut is `LEFT|RIGHT`,
/// each side one to four class letters, listed once: `a` a letter, `U` an upper-case letter, `l`
/// a lower-case letter, `9` a digit, `x` any character, each as the standard library decides it.
/// The order of the cuts is their rank and is kept. Either list may be empty (the key alone), and
/// each holds at most [`MAX_RULES`]. On reading, extra spaces and one final line feed are
/// allowed; [`NameRules::text`] writes the one canonical form, so the digest does not depend on
/// the spacing.
///
/// # Example
///
/// ```
/// use fastwsp::ground::token::{name, name_words, NameRules};
///
/// let rules = NameRules::read("names\nseparators _ - .\ncuts l|U U|Ul a|9 9|a")?;
/// assert_eq!((rules.separators(), rules.cuts(), rules.cut(1)), (&['_', '-', '.'][..], 4, Some("U|Ul")));
/// for written in ["fooBar", "FooBar", "foo_bar", "FOO__BAR", "foo-bar", "foo.bar"] {
///     assert_eq!(name_words(written, &name(&rules, written)?)?, ["foo", "bar"]);
/// }
/// assert_eq!(NameRules::read(&rules.text())?, rules);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NameRules {
    separators: Vec<char>,
    cuts: Vec<String>,
    /// Each cut as the bits its sides ask for: the left side from the boundary backwards, the
    /// right side from the boundary on.
    sides: Vec<(Vec<u8>, Vec<u8>)>,
}

impl NameRules {
    /// Read a table from its text, refusing it whole with `GrammarError`, every wrong line named
    /// with its number: a first line that is not `names`, a number of lines that is not three, a
    /// carriage return, a separator that is not one character, is white space or is listed
    /// twice, a cut that is not `LEFT|RIGHT` with one to four class letters a side or is listed
    /// twice, and more than [`MAX_RULES`] of either.
    pub fn read(text: &str) -> Result<NameRules, Error> {
        let wrong = |line: usize, reason: &str| Error::GrammarError {
            errors: vec![(line, reason.to_string())],
        };
        let lines: Vec<&str> = text
            .strip_suffix('\n')
            .unwrap_or(text)
            .split('\n')
            .collect();
        if let Some(n) = lines.iter().position(|line| line.contains('\r')) {
            return Err(wrong(n + 1, "lines end with a line feed alone"));
        }
        let [head, second, third] = lines.as_slice() else {
            let head = lines.first().copied().unwrap_or("");
            return Err(if head.trim_matches(' ') == "names" {
                wrong(
                    lines.len(),
                    "a name table has 2 lines after its first: separators, cuts",
                )
            } else {
                wrong(1, "the first line is `names`")
            });
        };
        if head.trim_matches(' ') != "names" {
            return Err(wrong(1, "the first line is `names`"));
        }
        let mut errors = Vec::new();
        let mut rules = NameRules {
            separators: Vec::new(),
            cuts: Vec::new(),
            sides: Vec::new(),
        };
        let separators = items(second, "separators").and_then(|listed| {
            for item in &listed {
                let mut cs = item.chars();
                match (cs.next(), cs.next()) {
                    (Some(c), None) if !c.is_whitespace() => {
                        if rules.separators.contains(&c) {
                            return Err(format!("separators: `{c}` is listed twice"));
                        }
                        rules.separators.push(c);
                    }
                    (Some(c), None) => return Err(format!("separators: `{c}` is white space")),
                    _ => return Err(format!("separators: `{item}` is not one character")),
                }
            }
            if listed.len() > MAX_RULES {
                return Err(format!(
                    "separators: {} are listed, and at most {MAX_RULES} are held",
                    listed.len()
                ));
            }
            Ok(())
        });
        if let Err(reason) = separators {
            errors.push((2, reason));
        }
        let cuts = items(third, "cuts").and_then(|listed| {
            for item in &listed {
                let sides = item
                    .split_once('|')
                    .and_then(|(left, right)| Some((side(left)?, side(right)?)));
                let Some((mut left, right)) = sides else {
                    return Err(format!(
                        "cuts: `{item}` is not `LEFT|RIGHT`, each side one to four of the classes U l a 9 x"
                    ));
                };
                if rules.cuts.iter().any(|cut| cut.as_str() == *item) {
                    return Err(format!("cuts: `{item}` is listed twice"));
                }
                left.reverse();
                rules.cuts.push((*item).to_string());
                rules.sides.push((left, right));
            }
            if listed.len() > MAX_RULES {
                return Err(format!(
                    "cuts: {} are listed, and at most {MAX_RULES} are held",
                    listed.len()
                ));
            }
            Ok(())
        });
        if let Err(reason) = cuts {
            errors.push((3, reason));
        }
        if errors.is_empty() {
            Ok(rules)
        } else {
            Err(Error::GrammarError { errors })
        }
    }

    /// Its text, in the one canonical form: three lines, the entries parted by one space, no
    /// line feed at the end.
    pub fn text(&self) -> String {
        let mut out = String::from("names\nseparators");
        for c in &self.separators {
            out.push(' ');
            out.push(*c);
        }
        out.push_str("\ncuts");
        for cut in &self.cuts {
            out.push(' ');
            out.push_str(cut);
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

    /// The separators, as written, in order.
    pub fn separators(&self) -> &[char] {
        &self.separators
    }

    /// How many cut rules it holds.
    pub fn cuts(&self) -> usize {
        self.cuts.len()
    }

    /// Cut rule `k` as written, such as `l|U`; `None` past the last.
    pub fn cut(&self, k: usize) -> Option<&str> {
        self.cuts.get(k).map(String::as_str)
    }

    /// The first rule that holds between `before` and `after`, the two parts of one run.
    fn first_cut(&self, before: &str, after: &str) -> Option<usize> {
        let (mut back, mut on) = ([0u8; 4], [0u8; 4]);
        let (mut behind, mut ahead) = (0, 0);
        for (slot, c) in back.iter_mut().zip(before.chars().rev()) {
            *slot = classes(c);
            behind += 1;
        }
        for (slot, c) in on.iter_mut().zip(after.chars()) {
            *slot = classes(c);
            ahead += 1;
        }
        self.sides.iter().position(|(left, right)| {
            left.len() <= behind
                && right.len() <= ahead
                && left.iter().zip(&back).all(|(asked, has)| asked & has != 0)
                && right.iter().zip(&on).all(|(asked, has)| asked & has != 0)
        })
    }
}

/// An identifier cut into words (TOKEN-NAMES), as offsets in bytes that tile it.
///
/// A maximal stretch of separators is one gap. A maximal stretch without one is a run. Between
/// two characters of a run, a rule `LEFT|RIGHT` holds when the characters before the boundary, as
/// many as `LEFT` has letters, and the characters after it, as many as `RIGHT` has, all lie in
/// the run and are of the classes written, in order. The run is cut wherever a rule holds. The
/// first word of a run carries [`NAME_START`]; a word that begins at a cut carries
/// [`NAME_CUT`]` + k`, `k` being the first rule in the table's order that holds there.
///
/// Refused with `OutsideDomain`: a text that gives more than [`MAX_PIECES`] pieces.
///
/// # Example
///
/// ```
/// use fastwsp::ground::token::{check_name, name, NameRules, NAME_CUT, NAME_START};
///
/// let rules = NameRules::read("names\nseparators _ - .\ncuts l|U U|Ul a|9 9|a")?;
/// let found = name(&rules, "HTTPServer2Go")?;
/// let seen: Vec<(usize, usize, u32)> =
///     found.pieces().iter().map(|p| (p.start(), p.end(), p.label())).collect();
/// // HTTP, then Server by rule 1, 2 by rule 2 and Go by rule 3.
/// assert_eq!(
///     seen,
///     [(0, 4, NAME_START), (4, 10, NAME_CUT + 1), (10, 11, NAME_CUT + 2), (11, 13, NAME_CUT + 3)]
/// );
/// assert!(check_name(&rules, "HTTPServer2Go", &found));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn name(rules: &NameRules, text: &str) -> Result<Tokens, Error> {
    let separator = |c: &char| rules.separators.contains(c);
    let mut found = Found::new(OP_NAME);
    let mut rest = text;
    let mut at = 0;
    while !rest.is_empty() {
        let gap: usize = rest.chars().take_while(separator).map(char::len_utf8).sum();
        if gap > 0 {
            found.push(at + gap, GAP)?;
        }
        let (_, tail) = rest.split_at(gap);
        let length: usize = tail
            .chars()
            .take_while(|c| !separator(c))
            .map(char::len_utf8)
            .sum();
        let (run, after) = tail.split_at(length);
        let start = at + gap;
        let mut label = NAME_START;
        for (cut, _) in run.char_indices().skip(1) {
            let (before, behind) = run.split_at(cut);
            if let Some(k) = rules.first_cut(before, behind) {
                found.push(start + cut, label)?;
                label = NAME_CUT + k as u32;
            }
        }
        if length > 0 {
            found.push(start + length, label)?;
        }
        at = start + length;
        rest = after;
    }
    Ok(found.tokens(text.len()))
}

/// The words of an identifier in one normal form (TOKEN-NAMES): each token's text, lower-cased
/// character by character, in order. Under one table, a name written in several ways gives the
/// same list.
///
/// Refused with `OutsideDomain`: tokens not counted in bytes, a length that is not the text's,
/// and an end that is not a character boundary of the text.
///
/// # Example
///
/// ```
/// use fastwsp::ground::token::{name, name_words, NameRules};
///
/// let rules = NameRules::read("names\nseparators _\ncuts l|U a|9 9|a")?;
/// assert_eq!(name_words("x86_64", &name(&rules, "x86_64")?)?, ["x", "86", "64"]);
/// // The tokens of another name do not fit this one.
/// assert!(name_words("x86", &name(&rules, "x86_64")?).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn name_words(text: &str, tokens: &Tokens) -> Result<Vec<String>, Error> {
    if tokens.unit != Unit::Byte {
        return Err(refuse(
            OP_NAME,
            format!(
                "the tokens are counted in {}, not in bytes",
                tokens.unit.name()
            ),
        ));
    }
    if tokens.len != text.len() {
        return Err(refuse(
            OP_NAME,
            format!(
                "the tokens cover {} bytes and the text has {}",
                tokens.len,
                text.len()
            ),
        ));
    }
    let mut out = Vec::new();
    let mut start = 0;
    for (&end, &label) in tokens.ends.iter().zip(&tokens.labels) {
        let piece = text
            .get(start..end)
            .ok_or_else(|| refuse(OP_NAME, format!("byte {end} is inside a character")))?;
        if label != GAP {
            out.push(piece.chars().flat_map(char::to_lowercase).collect());
        }
        start = end;
    }
    Ok(out)
}

/// Whether the rule written `rule` holds between `before` and `after`, no character it reads
/// being a separator: the checker's own reading of a rule, from its text.
fn rule_holds(rule: &str, separators: &[char], before: &str, after: &str) -> bool {
    let is = |class: char, c: char| {
        let letter = c.is_alphabetic() && !c.is_numeric();
        !separators.contains(&c)
            && match class {
                'a' => letter,
                'U' => letter && c.is_uppercase(),
                'l' => letter && c.is_lowercase(),
                '9' => c.is_numeric(),
                'x' => true,
                _ => false,
            }
    };
    let Some((left, right)) = rule.split_once('|') else {
        return false;
    };
    let (mut back, mut on) = (before.chars().rev(), after.chars());
    left.chars()
        .rev()
        .all(|class| back.next().is_some_and(|c| is(class, c)))
        && right
            .chars()
            .all(|class| on.next().is_some_and(|c| is(class, c)))
}

/// Whether `tokens` holds the words of the identifier `text` under `rules` (TOKEN-NAMES).
///
/// It tests, in this order: that the offsets are bytes, the length is the text's and every end
/// is a character boundary; that every label is [`GAP`], [`NAME_START`] or [`NAME_CUT`]` + k`
/// with `k` a rule of the table; that a gap is separators alone and a token holds none; that a
/// token at the start or after a gap carries [`NAME_START`]; that where two tokens meet, the rule
/// named holds and no earlier one; and that inside a token no rule holds anywhere. It reads each
/// rule from its text, by a matcher of its own, and never calls [`name`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::span::{Span, Unit};
/// use fastwsp::ground::token::{check_name, name, NameRules, Tokens, NAME_START};
///
/// let rules = NameRules::read("names\nseparators _\ncuts l|U")?;
/// assert!(check_name(&rules, "fooBar", &name(&rules, "fooBar")?));
/// // The cut left out: a rule holds inside the one token.
/// let whole = Tokens::new(Unit::Byte, 6, &[Span::new(0, 6, NAME_START)?])?;
/// assert!(!check_name(&rules, "fooBar", &whole));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_name(rules: &NameRules, text: &str, tokens: &Tokens) -> bool {
    if tokens.unit != Unit::Byte || tokens.len != text.len() {
        return false;
    }
    if tokens.ends.iter().any(|&end| !text.is_char_boundary(end)) {
        return false;
    }
    let known = |label: u32| {
        label == GAP
            || label == NAME_START
            || label
                .checked_sub(NAME_CUT)
                .is_some_and(|k| (k as usize) < rules.cuts())
    };
    if !tokens.labels.iter().all(|&label| known(label)) {
        return false;
    }
    let separators = rules.separators();
    let first_rule = |at: usize| {
        let (before, after) = text.split_at(at);
        (0..rules.cuts()).find(|&k| {
            rules
                .cut(k)
                .is_some_and(|rule| rule_holds(rule, separators, before, after))
        })
    };
    let mut start = 0;
    let mut after_token = false;
    for (&end, &label) in tokens.ends.iter().zip(&tokens.labels) {
        let Some(piece) = text.get(start..end) else {
            return false;
        };
        if label == GAP {
            if !piece.chars().all(|c| separators.contains(&c)) {
                return false;
            }
        } else {
            if piece.chars().any(|c| separators.contains(&c)) {
                return false;
            }
            let named = if after_token {
                label.checked_sub(NAME_CUT).map(|k| k as usize)
            } else {
                None
            };
            if after_token != (label != NAME_START) || (after_token && first_rule(start) != named) {
                return false;
            }
            if piece
                .char_indices()
                .skip(1)
                .any(|(inner, _)| first_rule(start + inner).is_some())
            {
                return false;
            }
        }
        after_token = label != GAP;
        start = end;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: &str =
        "splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations dr\n\
                     initials yes\nlist-markers -\napostrophes ' ’\njoiners . ,";
    const N: &str = "names\nseparators _ - .\ncuts l|U U|Ul a|9 9|a";

    fn splitter() -> Splitter {
        Splitter::read(S).expect("the splitter of the examples reads")
    }

    fn table() -> NameRules {
        NameRules::read(N).expect("the table of the examples reads")
    }

    /// A value as `start..end:label`, the pieces parted by one space.
    fn shown(tokens: &Tokens) -> String {
        tokens
            .pieces()
            .iter()
            .map(|p| format!("{}..{}:{}", p.start(), p.end(), p.label()))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn made(unit: Unit, len: usize, pieces: &[(usize, usize, u32)]) -> Result<Tokens, Error> {
        let spans: Vec<Span> = pieces
            .iter()
            .map(|&(start, end, label)| Span::new(start, end, label).expect("a span"))
            .collect();
        Tokens::new(unit, len, &spans)
    }

    fn outside(result: Result<Tokens, Error>, operation: &str) -> String {
        match result {
            Err(Error::OutsideDomain {
                operation: named,
                reason,
            }) => {
                assert_eq!(named, operation);
                reason
            }
            other => panic!("expected OutsideDomain of {operation}, found {other:?}"),
        }
    }

    /// Every text of at most `most` characters over `alphabet`.
    fn every_text(alphabet: &[char], most: usize, mut each: impl FnMut(&str)) {
        for len in 0..=most {
            let mut digits = vec![0usize; len];
            loop {
                let text: String = digits.iter().map(|&d| alphabet[d]).collect();
                each(&text);
                let mut i = 0;
                while i < len {
                    digits[i] += 1;
                    if digits[i] < alphabet.len() {
                        break;
                    }
                    digits[i] = 0;
                    i += 1;
                }
                if i == len {
                    break;
                }
            }
        }
    }

    /// The tiling laws of a value over a text, in bytes.
    fn tiles(tokens: &Tokens, text: &str) {
        assert_eq!((tokens.unit(), tokens.len()), (Unit::Byte, text.len()));
        assert_eq!(tokens.is_empty(), text.is_empty());
        let pieces = tokens.pieces();
        assert_eq!(pieces.len(), tokens.count());
        let mut at = 0;
        let mut joined = String::new();
        for (i, piece) in pieces.iter().enumerate() {
            assert_eq!(piece.start(), at, "{text:?}");
            assert!(piece.end() > piece.start(), "{text:?}");
            assert!(i == 0 || piece.label() != GAP || pieces[i - 1].label() != GAP);
            joined += &text[piece.start()..piece.end()];
            at = piece.end();
            assert_eq!(tokens.piece(i), Some(*piece));
            assert_eq!(tokens.at(piece.start()), Some(i));
            assert_eq!(tokens.at(piece.end() - 1), Some(i));
        }
        assert_eq!((at, joined.as_str()), (text.len(), text));
        assert_eq!(tokens.piece(pieces.len()), None);
        assert_eq!(tokens.at(text.len()), None);
        assert_eq!(tokens.at(usize::MAX), None);
        let kept: Vec<Span> = pieces
            .iter()
            .copied()
            .filter(|p| p.label() != GAP)
            .collect();
        assert_eq!(tokens.tokens(), kept);
    }

    /// A text with each run of white space that holds a line break as one space, written apart
    /// from the module's own.
    fn squeezed(text: &str) -> String {
        let cs: Vec<char> = text.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        while i < cs.len() {
            let mut j = i;
            while j < cs.len() && cs[j].is_whitespace() {
                j += 1;
            }
            if j == i {
                out.push(cs[i]);
                i += 1;
            } else if cs[i..j].iter().any(|c| matches!(c, '\n' | '\r')) {
                out.push(' ');
                i = j;
            } else {
                out.extend(&cs[i..j]);
                i = j;
            }
        }
        out
    }

    /// The laws of words and of sentences on one text.
    fn laws_of_a_text(sp: &Splitter, apostrophes: &[char], text: &str) {
        let w = words(sp, text).expect("words");
        tiles(&w, text);
        let as_words: Vec<String> = w
            .tokens()
            .iter()
            .map(|t| {
                text[t.start()..t.end()]
                    .chars()
                    .map(|c| {
                        if apostrophes.contains(&c) {
                            apostrophes[0]
                        } else {
                            c
                        }
                    })
                    .flat_map(char::to_lowercase)
                    .collect()
            })
            .collect();
        assert_eq!(as_words, sp.words(text), "the words of {text:?}");
        for piece in w.pieces() {
            let part = &text[piece.start()..piece.end()];
            let first = part.chars().next().expect("a piece is not empty");
            match piece.label() {
                GAP => assert!(sp.words(part).is_empty(), "a gap of {text:?}"),
                WORD => assert!(
                    first.is_alphabetic() && !first.is_numeric(),
                    "a label of {text:?}"
                ),
                NUMBER => assert!(first.is_numeric(), "a label of {text:?}"),
                other => panic!("label {other} in the words of {text:?}"),
            }
        }
        assert!(check_words(sp, text, &w), "the checker on {text:?}");

        let s = sentences(sp, text).expect("sentences");
        tiles(&s, text);
        let split = sp.split(text);
        let mut expected = Vec::new();
        for (p, paragraph) in split.paragraphs().iter().enumerate() {
            for sentence in paragraph {
                expected.push((sentence.clone(), p as u32 + 1));
            }
        }
        let got: Vec<(String, u32)> = s
            .tokens()
            .iter()
            .map(|t| (squeezed(&text[t.start()..t.end()]), t.label()))
            .collect();
        assert_eq!(got, expected, "the sentences of {text:?}");
        for piece in s.pieces() {
            let part = &text[piece.start()..piece.end()];
            if piece.label() == GAP {
                assert!(
                    part.chars().all(char::is_whitespace),
                    "white space of {text:?}"
                );
            } else {
                assert!(
                    !part.starts_with(char::is_whitespace),
                    "white space of {text:?}"
                );
                assert!(
                    !part.ends_with(char::is_whitespace),
                    "white space of {text:?}"
                );
            }
        }
        assert!(check_sentences(sp, text, &s), "the checker on {text:?}");
        for word in w.tokens() {
            let holder = s.at(word.start()).expect("a word lies in the text");
            assert_eq!(s.at(word.end() - 1), Some(holder), "the join of {text:?}");
            assert_ne!(
                s.piece(holder).map(|p| p.label()),
                Some(GAP),
                "the join of {text:?}"
            );
        }
    }

    #[test]
    fn the_worked_words_are_the_ones_the_splitter_gives() {
        // The splitter's own example: `"It's 2.5 m."` gives `it's`, `2.5`, `m`.
        let (sp, text) = (splitter(), "It's 2.5 m.");
        let w = words(&sp, text).unwrap();
        assert_eq!(shown(&w), "0..4:1 4..5:0 5..8:2 8..9:0 9..10:1 10..11:0");
        assert_eq!((w.len(), w.count()), (11, 6));
        let bytes = w.bytes();
        assert_eq!(bytes.len(), 103);
        assert_eq!(
            bytes.iter().map(|b| format!("{b:02x}")).collect::<String>(),
            concat!(
                "746f6b656e2d7370616e7320310a",
                "00",
                "0b00000000000000",
                "0600000000000000",
                "040000000000000001000000",
                "050000000000000000000000",
                "080000000000000002000000",
                "090000000000000000000000",
                "0a0000000000000001000000",
                "0b0000000000000000000000"
            )
        );
        assert_eq!(
            w.digest(),
            "3005040053a748a721dd88cd517e1bdb20eccd274501aeec2ea3ae4b2f22d659"
        );
        assert_eq!(w.digest(), hex(&sha256(&w.bytes())));
        assert_eq!(sp.words(text), ["it's", "2.5", "m"]);
        laws_of_a_text(&sp, &['\'', '’'], text);
    }

    #[test]
    fn the_empty_text_has_no_piece() {
        let digest = "dc955754c488912be4d3cb5a6ff0994022fb62facfc3b8d561279a06b270d42a";
        let all = [
            words(&splitter(), "").unwrap(),
            sentences(&splitter(), "").unwrap(),
            name(&table(), "").unwrap(),
        ];
        for tokens in all {
            assert!(tokens.is_empty());
            assert_eq!((tokens.count(), tokens.len()), (0, 0));
            assert_eq!(tokens.pieces(), []);
            assert_eq!(tokens.tokens(), []);
            assert_eq!((tokens.piece(0), tokens.at(0)), (None, None));
            let mut bytes = b"token-spans 1\n".to_vec();
            bytes.extend_from_slice(&[0; 17]);
            assert_eq!(tokens.bytes(), bytes);
            assert_eq!(tokens.digest(), digest);
            assert_eq!(Tokens::read(&bytes).unwrap(), tokens);
        }
        assert!(check_words(
            &splitter(),
            "",
            &words(&splitter(), "").unwrap()
        ));
        assert!(check_sentences(
            &splitter(),
            "",
            &sentences(&splitter(), "").unwrap()
        ));
        assert!(check_name(&table(), "", &name(&table(), "").unwrap()));
        assert_eq!(
            name_words("", &name(&table(), "").unwrap()).unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn gaps_alone_one_token_alone_and_joins_that_do_not_join() {
        let sp = splitter();
        let rows = [
            (
                "  ",
                "0..2:0",
                43,
                "c2f5b75ac0cbd5b82d125c16bab8c6ccecf328ccb5cbc900eb345fe836585e5a",
            ),
            (
                "a",
                "0..1:1",
                43,
                "ce2418af33b1ceb9373afc35d85089ceecde28ac70f8b195c259bbf5edb99532",
            ),
            (
                "3.",
                "0..1:2 1..2:0",
                55,
                "507eba07ab36feddbc5bce3ac01299555e3694d170589dfa93c20cd2eb71ca5f",
            ),
            (
                "'a''b 1..2",
                "0..1:0 1..2:1 2..4:0 4..5:1 5..6:0 6..7:2 7..9:0 9..10:2",
                127,
                "b5ca64cd71ebcfa25e7eafeb207b0f1433db8fbe01d47926e38760d54db0151a",
            ),
        ];
        for (text, pieces, size, digest) in rows {
            let w = words(&sp, text).unwrap();
            assert_eq!(shown(&w), pieces, "{text:?}");
            assert_eq!(
                (w.bytes().len(), w.digest().as_str()),
                (size, digest),
                "{text:?}"
            );
            laws_of_a_text(&sp, &['\'', '’'], text);
        }
    }

    #[test]
    fn characters_of_two_and_three_bytes_keep_their_offsets() {
        // U+00E9 is two bytes and U+2019 three.
        let (sp, text) = (splitter(), "café n’est 1,000.5x");
        let w = words(&sp, text).unwrap();
        assert_eq!(w.len(), 22);
        assert_eq!(
            shown(&w),
            "0..5:1 5..6:0 6..13:1 13..14:0 14..21:2 21..22:1"
        );
        assert_eq!(sp.words(text), ["café", "n'est", "1,000.5", "x"]);
        assert_eq!(w.bytes().len(), 103);
        assert_eq!(
            w.digest(),
            "02119816329ce17d5237275594fb14a3176d0155eee268de52b9ec9d0ed4ad76"
        );
        laws_of_a_text(&sp, &['\'', '’'], text);
    }

    #[test]
    fn the_worked_sentences_are_the_ones_the_splitter_gives() {
        let sp = splitter();
        let text = "Dr. Lee came. It rained!\nDid it?\n\n- one item. Two.\n";
        let s = sentences(&sp, text).unwrap();
        assert_eq!(
            sp.split(text).paragraphs(),
            [
                vec![
                    "Dr. Lee came.".to_string(),
                    "It rained!".into(),
                    "Did it?".into()
                ],
                vec!["- one item.".to_string(), "Two.".into()]
            ]
        );
        assert_eq!(
            shown(&s),
            "0..13:1 13..14:0 14..24:1 24..25:0 25..32:1 32..34:0 34..45:2 45..46:0 46..50:2 50..51:0"
        );
        assert_eq!(s.bytes().len(), 151);
        assert_eq!(
            s.digest(),
            "1e25578b323bbf8c8a4e8a1d644aea41debfbb3a33c4b29f478ac6880000c4f0"
        );
        laws_of_a_text(&sp, &['\'', '’'], text);

        let blank = sentences(&sp, " \n ").unwrap();
        assert!(sp.split(" \n ").paragraphs().is_empty());
        assert_eq!(
            (shown(&blank).as_str(), blank.bytes().len()),
            ("0..3:0", 43)
        );
        assert_eq!(
            blank.digest(),
            "c339d99ee5f2d08623a6fd29bc0c55cd0aa28d3221bc34407d0b3a530c668214"
        );

        // The squeeze turns ` \t\r\n  ` into one space and keeps the two spaces after `a`.
        let text = "a  b \t\r\n  c. D";
        let one = sentences(&sp, text).unwrap();
        assert_eq!(sp.split(text).paragraphs(), [vec!["a  b c. D".to_string()]]);
        assert_eq!((shown(&one).as_str(), one.bytes().len()), ("0..14:1", 43));
        assert_eq!(
            one.digest(),
            "8728d80b1fae8276da355ecdfd64f461bd63399422c4557bfc72e29559c753a3"
        );
        assert_eq!(squeeze(text), "a  b c. D");
        laws_of_a_text(&sp, &['\'', '’'], text);
    }

    #[test]
    fn the_squeeze_reads_only_a_run_with_a_line_break_as_one_space() {
        for text in [
            "",
            " ",
            "\n",
            "a",
            " a ",
            "a \n b",
            "a\r\n\r\nb",
            "\ta  b\n",
            "a\u{2028}b \r c",
        ] {
            assert_eq!(squeeze(text), squeezed(text), "{text:?}");
        }
        assert_eq!(squeeze("a \n b  c\r"), "a b  c ");
    }

    #[test]
    fn the_worked_names_are_cut_by_the_table() {
        let rules = table();
        let rows = [
            (
                "fooBar",
                "0..3:1 3..6:2",
                "foo bar",
                "b8090417ac326f21828889f537956764562164322a43aa976c75f04a0e4a922b",
            ),
            (
                "HTTPServer2Go",
                "0..4:1 4..10:3 10..11:4 11..13:5",
                "http server 2 go",
                "2ed1720ad2acf0b29b30da4aa9d362d25c1bca3b20ea71056f76d78733e3a9d4",
            ),
            (
                "foo_bar",
                "0..3:1 3..4:0 4..7:1",
                "foo bar",
                "a3aafcb4ed2de26c3136db000b1513711a2203ecdf8e1a0bb5ffaefb868baf4a",
            ),
            (
                "FOO__BAR",
                "0..3:1 3..5:0 5..8:1",
                "foo bar",
                "b97f93fee52420ecd005600dccb7caa62b51cad0c65a491d2005799722f7bef6",
            ),
            (
                "_",
                "0..1:0",
                "",
                "25158561510689f434f55c581b4c660f6a86a175ab13ee94fde6f87f1a4452f7",
            ),
            (
                "x86_64",
                "0..1:1 1..3:4 3..4:0 4..6:1",
                "x 86 64",
                "26830cbddc4813062812b38468a3fcf73851d971fa23dd66aa5b405ab22431d4",
            ),
            (
                "report.final.PDF",
                "0..6:1 6..7:0 7..12:1 12..13:0 13..16:1",
                "report final pdf",
                "e44492c9a8535f7b272223f14240d56c8e3b97fc3cf1056f5fb26c3232f25abd",
            ),
            (
                "étéChaud",
                "0..5:1 5..10:2",
                "été chaud",
                "52fe8d227ce52225230507b85ef561e454ff89c1f9bccf547cab431a7d80f52c",
            ),
        ];
        for (text, pieces, in_words, digest) in rows {
            let found = name(&rules, text).unwrap();
            tiles(&found, text);
            assert_eq!(shown(&found), pieces, "{text}");
            assert_eq!(
                name_words(text, &found).unwrap().join(" "),
                in_words,
                "{text}"
            );
            assert_eq!(found.digest(), digest, "{text}");
            assert!(check_name(&rules, text, &found), "{text}");
        }
        // One normal form of six ways of writing.
        for text in [
            "fooBar", "FooBar", "foo_bar", "FOO__BAR", "foo-bar", "foo.bar",
        ] {
            assert_eq!(
                name_words(text, &name(&rules, text).unwrap()).unwrap(),
                ["foo", "bar"]
            );
        }
    }

    #[test]
    fn the_units_are_converted_end_by_end() {
        let sp = splitter();
        let text = "café n’est 1,000.5x";
        let index = UnitIndex::new(text, 4).unwrap();
        let w = words(&sp, text).unwrap();
        for unit in [Unit::Scalar, Unit::Utf16] {
            let there = w.convert(text, &index, unit).unwrap();
            assert_eq!((there.unit(), there.len()), (unit, 19));
            assert_eq!(
                shown(&there),
                "0..4:1 4..5:0 5..10:1 10..11:0 11..18:2 18..19:1"
            );
            assert_eq!(there.convert(text, &index, Unit::Byte).unwrap(), w);
            assert_eq!(Tokens::read(&there.bytes()).unwrap(), there);
        }
        // A character of four bytes is one scalar value and two UTF-16 units.
        let text = "a😀b 1";
        let index = UnitIndex::new(text, 1).unwrap();
        let w = words(&sp, text).unwrap();
        assert_eq!(
            (w.len(), shown(&w).as_str()),
            (8, "0..1:1 1..5:0 5..6:1 6..7:0 7..8:2")
        );
        let scalars = w.convert(text, &index, Unit::Scalar).unwrap();
        assert_eq!(
            (scalars.len(), shown(&scalars).as_str()),
            (5, "0..1:1 1..2:0 2..3:1 3..4:0 4..5:2")
        );
        let units = w.convert(text, &index, Unit::Utf16).unwrap();
        assert_eq!(
            (units.len(), shown(&units).as_str()),
            (6, "0..1:1 1..3:0 3..4:1 4..5:0 5..6:2")
        );
        // Each offset is the index's conversion of it, and the way back is the value.
        for (there, unit) in [(&scalars, Unit::Scalar), (&units, Unit::Utf16)] {
            for (a, b) in w.pieces().iter().zip(there.pieces()) {
                assert_eq!(
                    index.convert(text, a.end(), Unit::Byte, unit).unwrap(),
                    b.end()
                );
                assert_eq!(a.label(), b.label());
            }
            assert_eq!(there.convert(text, &index, Unit::Byte).unwrap(), w);
            assert_eq!(scalars.convert(text, &index, unit).unwrap(), *there);
        }
        // To its own unit: an equal value.
        assert_eq!(w.convert(text, &index, Unit::Byte).unwrap(), w);
        // The unit is part of the bytes: the same numbers in another unit are another value.
        assert_ne!(
            scalars.digest(),
            made(
                Unit::Byte,
                5,
                &[(0, 1, 1), (1, 2, 0), (2, 3, 1), (3, 4, 0), (4, 5, 2)]
            )
            .unwrap()
            .digest()
        );
    }

    #[test]
    fn a_conversion_passes_on_what_the_index_refuses() {
        let text = "a😀b 1";
        let index = UnitIndex::new(text, 2).unwrap();
        let w = words(&splitter(), text).unwrap();
        // An index of another text.
        let other = UnitIndex::new("another text", 2).unwrap();
        let refused = w.convert(text, &other, Unit::Scalar).unwrap_err();
        assert_eq!(
            refused,
            other
                .convert(text, 1, Unit::Byte, Unit::Scalar)
                .unwrap_err()
        );
        assert!(matches!(
            refused,
            Error::OutsideDomain {
                operation: "a unit index",
                ..
            }
        ));
        // A hand-made value with an end inside the four-byte character, to another unit and to
        // its own.
        let inside = made(Unit::Byte, 8, &[(0, 3, 1), (3, 8, 0)]).unwrap();
        for to in [Unit::Scalar, Unit::Utf16, Unit::Byte] {
            assert_eq!(
                inside.convert(text, &index, to).unwrap_err(),
                index.convert(text, 3, Unit::Byte, to).unwrap_err()
            );
        }
        // UTF-16 offset 2 is between the two units of the character.
        let between = made(Unit::Utf16, 6, &[(0, 2, 1), (2, 6, 0)]).unwrap();
        assert!(between.convert(text, &index, Unit::Byte).is_err());
        // A value longer than the text.
        let long = made(Unit::Byte, 9, &[(0, 9, 1)]).unwrap();
        assert!(long.convert(text, &index, Unit::Scalar).is_err());
        // The empty value against the index of a text that is not empty: the lengths differ.
        let empty = words(&splitter(), "").unwrap();
        assert!(empty.convert("", &index, Unit::Scalar).is_err());
        let none = UnitIndex::new("", 1).unwrap();
        assert_eq!(
            empty.convert("", &none, Unit::Utf16).unwrap().unit(),
            Unit::Utf16
        );
    }

    #[test]
    fn every_short_text_keeps_the_laws() {
        // Every law of words and of sentences, on every text of up to 5 characters over these
        // seven, of up to 4 over a wider twelve with a tab, a carriage return and a list marker,
        // and of up to 4 over twelve with white space of other kinds.
        let sp = splitter();
        let mut seen = 0;
        every_text(&['a', 'A', '.', '1', ' ', '\n', '\''], 5, |text| {
            laws_of_a_text(&sp, &['\'', '’'], text);
            seen += 1;
        });
        assert_eq!(seen, 1 + 7 + 49 + 343 + 2401 + 16807);
        every_text(
            &[
                'a', 'D', '.', '-', ',', '1', ' ', '\t', '\r', '\n', 'é', '’',
            ],
            4,
            |text| {
                laws_of_a_text(&sp, &['\'', '’'], text);
            },
        );
        // A no-break space, the line and the paragraph separator, a next line, a form feed and
        // an ideographic space are white space; a zero-width space and U+FEFF are not.
        every_text(
            &[
                'a', '.', ' ', '\n', '\u{a0}', '\u{2028}', '\u{2029}', '\u{85}', '\u{c}',
                '\u{3000}', '\u{200b}', '\u{feff}',
            ],
            4,
            |text| {
                laws_of_a_text(&sp, &['\'', '’'], text);
            },
        );
    }

    #[test]
    fn the_laws_hold_under_other_lists() {
        // No apostrophe and no joiner, no abbreviation, and a splitter whose lists are wide.
        let bare = Splitter::read(
            "splitter\nterminators .\nclosers\nopeners\nabbreviations\ninitials no\nlist-markers\napostrophes\njoiners",
        )
        .unwrap();
        let wide = Splitter::read(
            "splitter\nterminators ! .\nclosers )\nopeners (\nabbreviations a aa\ninitials no\n\
             list-markers 9. A)\napostrophes - '\njoiners , :",
        )
        .unwrap();
        every_text(&['a', 'A', '.', '1', ' ', '\n', '\'', '-'], 4, |text| {
            laws_of_a_text(&bare, &[], text);
            laws_of_a_text(&wide, &['-', '\''], text);
        });
        for text in [
            "1. One. Two!\nA) three (four). Five",
            "it-s 1:2,3 a'b-c",
            "a-'b",
        ] {
            laws_of_a_text(&wide, &['-', '\''], text);
        }
        // The answer is a function of the text and the splitter's text alone.
        let again = Splitter::read(&wide.text()).unwrap();
        let text = "1. One. Two!\nA) three (four). Five";
        assert_eq!(
            words(&wide, text).unwrap().bytes(),
            words(&again, text).unwrap().bytes()
        );
        assert_eq!(
            sentences(&wide, text).unwrap().bytes(),
            sentences(&again, text).unwrap().bytes()
        );
    }

    /// The pieces of a name read off the definition, character by character.
    fn name_by_definition(
        separators: &[char],
        cuts: &[&str],
        text: &str,
    ) -> Vec<(usize, usize, u32)> {
        let cs: Vec<(usize, char)> = text.char_indices().collect();
        let byte = |k: usize| cs.get(k).map_or(text.len(), |(b, _)| *b);
        let is = |class: char, c: char| {
            let letter = c.is_alphabetic() && !c.is_numeric();
            match class {
                'a' => letter,
                'U' => letter && c.is_uppercase(),
                'l' => letter && c.is_lowercase(),
                '9' => c.is_numeric(),
                _ => class == 'x',
            }
        };
        let mut out = Vec::new();
        let mut i = 0;
        while i < cs.len() {
            let gap = separators.contains(&cs[i].1);
            let mut j = i;
            while j < cs.len() && separators.contains(&cs[j].1) == gap {
                j += 1;
            }
            if gap {
                out.push((byte(i), byte(j), GAP));
            } else {
                let (mut start, mut label) = (i, NAME_START);
                for b in i + 1..j {
                    let holds = |rule: &&str| {
                        let (left, right) = rule.split_once('|').expect("a rule has two sides");
                        let (left, right): (Vec<char>, Vec<char>) =
                            (left.chars().collect(), right.chars().collect());
                        b - i >= left.len()
                            && j - b >= right.len()
                            && left
                                .iter()
                                .enumerate()
                                .all(|(x, &class)| is(class, cs[b - left.len() + x].1))
                            && right
                                .iter()
                                .enumerate()
                                .all(|(x, &class)| is(class, cs[b + x].1))
                    };
                    if let Some(k) = cuts.iter().position(holds) {
                        out.push((byte(start), byte(b), label));
                        start = b;
                        label = NAME_CUT + k as u32;
                    }
                }
                out.push((byte(start), byte(j), label));
            }
            i = j;
        }
        out
    }

    #[test]
    fn every_short_name_is_cut_as_the_definition_says() {
        // The laws of a name on every name of up to 6 characters over these five, under four
        // tables: the examples', one with no rule, one with wider rules, one that cuts everywhere.
        let tables: [(&[char], &[&str]); 4] = [
            (&['_', '-', '.'], &["l|U", "U|Ul", "a|9", "9|a"]),
            (&[], &[]),
            (&['_'], &["aa|aa", "x|U", "9|x", "lU|l", "xxxx|9"]),
            (&['A'], &["x|x"]),
        ];
        for (separators, cuts) in tables {
            let mut text = String::from("names\nseparators");
            for c in separators {
                text.push(' ');
                text.push(*c);
            }
            text += "\ncuts";
            for cut in cuts {
                text.push(' ');
                text += cut;
            }
            let rules = NameRules::read(&text).unwrap();
            assert_eq!(rules.text(), text);
            every_text(&['a', 'A', '1', '_', '-'], 6, |written| {
                let found = name(&rules, written).unwrap();
                tiles(&found, written);
                let pieces: Vec<(usize, usize, u32)> = found
                    .pieces()
                    .iter()
                    .map(|p| (p.start(), p.end(), p.label()))
                    .collect();
                assert_eq!(
                    pieces,
                    name_by_definition(separators, cuts, written),
                    "{written:?} under {text:?}"
                );
                assert!(
                    check_name(&rules, written, &found),
                    "{written:?} under {text:?}"
                );
                if separators.is_empty() && cuts.is_empty() && !written.is_empty() {
                    assert_eq!(pieces, [(0, written.len(), NAME_START)]);
                }
            });
        }
        // Outside ASCII: classes are the standard library's.
        let rules = table();
        for written in ["étéChaud", "ÉtéÉté", "naïveÜber2x", "Ωmega_ß9", "x²y", "ǅa"] {
            let found = name(&rules, written).unwrap();
            let pieces: Vec<(usize, usize, u32)> = found
                .pieces()
                .iter()
                .map(|p| (p.start(), p.end(), p.label()))
                .collect();
            assert_eq!(
                pieces,
                name_by_definition(&['_', '-', '.'], &["l|U", "U|Ul", "a|9", "9|a"], written)
            );
            assert!(check_name(&rules, written, &found), "{written}");
        }
    }

    #[test]
    fn a_name_table_is_a_value_with_one_text() {
        let rules = table();
        assert_eq!(rules.text(), N);
        assert_eq!(rules.bytes().len(), 44);
        assert_eq!(
            rules.digest(),
            "0c33e69c7343bc314b4ebafcf7924870f88605e459ae3810338079a6d0cea10c"
        );
        assert_eq!(rules.digest(), hex(&sha256(&rules.bytes())));
        assert_eq!(rules.separators(), ['_', '-', '.']);
        assert_eq!(rules.cuts(), 4);
        assert_eq!(
            (
                rules.cut(0),
                rules.cut(3),
                rules.cut(4),
                rules.cut(usize::MAX)
            ),
            (Some("l|U"), Some("9|a"), None, None)
        );
        assert_eq!(NameRules::read(&rules.text()).unwrap(), rules);
        // Extra spaces and one final line feed read as the same value.
        let spaced =
            NameRules::read(" names \nseparators  _ -  .\ncuts   l|U U|Ul  a|9 9|a \n").unwrap();
        assert_eq!(spaced, rules);
        assert_eq!(spaced.digest(), rules.digest());
        let none = NameRules::read("names\nseparators\ncuts").unwrap();
        assert_eq!(
            (none.text().as_str(), none.cuts(), none.separators().len()),
            ("names\nseparators\ncuts", 0, 0)
        );
        // The order of the cuts is their rank: another order is another value.
        let other = NameRules::read("names\nseparators _ - .\ncuts U|Ul l|U a|9 9|a").unwrap();
        assert_ne!(other, rules);
        assert_ne!(other.digest(), rules.digest());
        // The most of each that is held.
        let most: Vec<String> = (0..MAX_RULES)
            .map(|k| {
                let class = |d: usize| ["U", "l", "a", "9"][d % 4];
                format!("{}{}{}|x", class(k), class(k / 4), class(k / 16))
            })
            .collect();
        let full = NameRules::read(&format!("names\nseparators\ncuts {}", most.join(" "))).unwrap();
        assert_eq!(full.cuts(), MAX_RULES);
        assert_eq!(full.cut(MAX_RULES - 1), Some(most[MAX_RULES - 1].as_str()));
    }

    #[test]
    fn a_name_table_that_is_not_one_is_refused_with_its_lines() {
        let lines = |text: &str| match NameRules::read(text) {
            Err(Error::GrammarError { errors }) => errors,
            other => panic!("expected GrammarError for {text:?}, found {other:?}"),
        };
        let numbers = |text: &str| lines(text).iter().map(|(n, _)| *n).collect::<Vec<_>>();
        assert_eq!(
            lines("names\nseparators _ _\ncuts"),
            [(2, "separators: `_` is listed twice".to_string())]
        );
        for cut in [
            "l|", "|U", "lU", "q|U", "l|Q", "lllll|U", "l|UUUUU", "l|U|x", "|", "l||U",
        ] {
            let errors = lines(&format!("names\nseparators\ncuts {cut}"));
            assert_eq!(errors.len(), 1, "{cut}");
            assert_eq!(errors[0].0, 3, "{cut}");
            assert!(errors[0].1.contains(cut), "{cut}");
        }
        assert_eq!(numbers("names\nseparators\ncuts l|U a|9 l|U"), [3]);
        assert_eq!(numbers("names\nseparators ab\ncuts"), [2]);
        assert_eq!(numbers("names\nseparators a\tb\ncuts"), [2]);
        assert_eq!(numbers("names\nseparators \u{a0}\ncuts"), [2]);
        // One character of white space is refused as white space, not as more than one character.
        for space in ['\u{a0}', '\t', '\u{3000}'] {
            assert_eq!(
                lines(&format!("names\nseparators {space}\ncuts")),
                [(2, format!("separators: `{space}` is white space"))]
            );
        }
        // Both lines wrong: both named.
        assert_eq!(numbers("names\nseparators __\ncuts l"), [2, 3]);
        assert_eq!(numbers("names\ncuts\nseparators"), [2, 3]);
        // Two lines only, four lines, none, another first line, a carriage return.
        assert_eq!(numbers("names\nseparators _"), [2]);
        assert_eq!(numbers("names\nseparators _\ncuts\ncuts"), [4]);
        assert_eq!(numbers("names\nseparators _\ncuts\n\n"), [4]);
        assert_eq!(numbers(""), [1]);
        assert_eq!(numbers("name\nseparators\ncuts"), [1]);
        assert_eq!(numbers("splitter"), [1]);
        assert_eq!(numbers("names\r\nseparators\r\ncuts"), [1]);
        assert_eq!(numbers("names\nseparators\ncuts l|U\r"), [3]);
        // 65 of either.
        let cuts: Vec<String> = (0..=MAX_RULES)
            .map(|k| {
                let class = |d: usize| ["U", "l", "a", "9"][d % 4];
                format!(
                    "{}{}{}{}|x",
                    class(k),
                    class(k / 4),
                    class(k / 16),
                    class(k / 64)
                )
            })
            .collect();
        assert_eq!(
            numbers(&format!("names\nseparators\ncuts {}", cuts.join(" "))),
            [3]
        );
        let separators: Vec<String> = (0..=MAX_RULES)
            .map(|k| {
                char::from_u32(0x100 + k as u32)
                    .expect("a character")
                    .to_string()
            })
            .collect();
        assert_eq!(
            numbers(&format!("names\nseparators {}\ncuts", separators.join(" "))),
            [2]
        );
        assert!(NameRules::read(&format!(
            "names\nseparators {}\ncuts",
            separators[1..].join(" ")
        ))
        .is_ok());
    }

    #[test]
    fn tokens_that_do_not_tile_are_refused() {
        let reason = |len: usize, pieces: &[(usize, usize, u32)]| {
            outside(made(Unit::Byte, len, pieces), "tokens")
        };
        // A hole, pieces past the length and short of it, an empty piece, two gaps, a start past 0.
        assert!(reason(5, &[(0, 2, 1), (3, 5, 1)]).contains("piece 1 starts at 3"));
        assert!(reason(4, &[(0, 5, 1)]).contains("end at 5"));
        assert!(reason(6, &[(0, 5, 1)]).contains("the length is 6"));
        assert!(reason(5, &[(0, 2, 1), (2, 2, 1), (2, 5, 1)]).contains("piece 1 is empty"));
        assert!(reason(5, &[(0, 2, 0), (2, 5, 0)]).contains("both gaps"));
        assert!(reason(5, &[(1, 5, 1)]).contains("piece 0 starts at 1"));
        assert!(reason(5, &[(0, 3, 1), (2, 5, 1)]).contains("piece 1 starts at 2"));
        assert!(reason(1, &[]).contains("the length is 1"));
        assert!(reason(0, &[(0, 0, 1)]).contains("empty"));
        // Two tokens may abut, and so may a gap and a token; the labels are the caller's.
        let abut = made(
            Unit::Scalar,
            5,
            &[(0, 2, 2), (2, 3, 1), (3, 4, 0), (4, 5, u32::MAX)],
        )
        .unwrap();
        assert_eq!(
            (abut.unit(), abut.count(), abut.tokens().len()),
            (Unit::Scalar, 4, 3)
        );
        assert_eq!(made(Unit::Utf16, 0, &[]).unwrap().count(), 0);
        // The largest length: one piece to the end of the address space.
        let all = made(Unit::Byte, usize::MAX, &[(0, usize::MAX, 1)]).unwrap();
        assert_eq!(
            (all.len(), all.at(usize::MAX - 1), all.at(usize::MAX)),
            (usize::MAX, Some(0), None)
        );
        assert_eq!(Tokens::read(&all.bytes()).unwrap(), all);
        assert_eq!(all.piece(usize::MAX), None);
        // More pieces than are held.
        let many: Vec<Span> = (0..=MAX_PIECES)
            .map(|i| Span::new(i, i + 1, 1).unwrap())
            .collect();
        assert!(
            outside(Tokens::new(Unit::Byte, MAX_PIECES + 1, &many), "tokens")
                .contains("at most 4194304")
        );
        let most = Tokens::new(Unit::Byte, MAX_PIECES, &many[..MAX_PIECES]).unwrap();
        assert_eq!(most.count(), MAX_PIECES);
        assert_eq!(most.at(MAX_PIECES - 1), Some(MAX_PIECES - 1));
        assert_eq!(Tokens::read(&most.bytes()).unwrap(), most);
    }

    #[test]
    fn bytes_that_are_not_the_form_are_refused() {
        let good = words(&splitter(), "It's 2.5 m.").unwrap().bytes();
        assert_eq!(Tokens::read(&good).unwrap().bytes(), good);
        let reason = |bytes: &[u8]| outside(Tokens::read(bytes), "tokens read from bytes");
        // Every truncation, and a byte too many.
        for cut in 0..good.len() {
            reason(&good[..cut]);
        }
        let mut long = good.clone();
        long.push(0);
        assert!(reason(&long).contains("104 bytes, where 6 pieces take 103"));
        // Another header, a unit that is none, a wrong length, a wrong count.
        let with = |at: usize, byte: u8| {
            let mut bytes = good.clone();
            bytes[at] = byte;
            bytes
        };
        assert!(reason(&with(0, b'T')).contains("header"));
        assert!(reason(&with(14, 3)).contains("the unit is 3"));
        assert!(reason(&with(14, 255)).contains("the unit is 255"));
        assert!(reason(&with(15, 12)).contains("the length is 12"));
        assert!(reason(&with(23, 5)).contains("5 pieces take 91"));
        assert!(reason(&with(23, 7)).contains("7 pieces take 115"));
        // An end not past the end before it, an end of 0, two gaps side by side.
        assert!(reason(&with(31 + 12, 4)).contains("the end of piece 1 is 4"));
        assert!(reason(&with(31, 0)).contains("the end of piece 0 is 0"));
        assert!(reason(&with(31 + 8, 0)).contains("piece 1 and the piece before it are both gaps"));
        // A length of 0 with pieces, and pieces with none.
        let mut empty = b"token-spans 1\n".to_vec();
        empty.extend_from_slice(&[0; 17]);
        assert!(Tokens::read(&empty).unwrap().is_empty());
        empty[15] = 1;
        assert!(reason(&empty).contains("the length is 1"));
        // A number of pieces past what is held, whatever the bytes that follow.
        let mut many = good.clone();
        many[23..31].copy_from_slice(&(MAX_PIECES as u64 + 1).to_le_bytes());
        assert!(reason(&many).contains("at most 4194304"));
        many[23..31].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(reason(&many).contains("at most 4194304"));
        // The units read back, and a label of any 32 bits.
        for (code, unit) in [(0, Unit::Byte), (1, Unit::Scalar), (2, Unit::Utf16)] {
            assert_eq!(Tokens::read(&with(14, code)).unwrap().unit(), unit);
        }
        let labelled = Tokens::read(&with(31 + 8 + 3, 0xff)).unwrap();
        assert_eq!(labelled.piece(0).unwrap().label(), 0xff00_0001);
        // A length past the platform's word is an overflow, where the platform has a shorter one.
        if usize::BITS < 64 {
            let mut wide = b"token-spans 1\n".to_vec();
            wide.push(0);
            wide.extend_from_slice(&(1u64 << 40).to_le_bytes());
            wide.extend_from_slice(&0u64.to_le_bytes());
            assert!(matches!(Tokens::read(&wide), Err(Error::Overflow { .. })));
        }
    }

    #[test]
    fn a_text_of_too_many_pieces_is_refused() {
        // `"a "` 2,097,152 times is the largest that passes: 4,194,304 pieces.
        let most = "a ".repeat(MAX_PIECES / 2);
        let sp = splitter();
        let w = words(&sp, &most).unwrap();
        assert_eq!((w.count(), w.len()), (MAX_PIECES, most.len()));
        assert_eq!(w.at(most.len() - 1), Some(MAX_PIECES - 1));
        let over = "a ".repeat(MAX_PIECES / 2 + 1);
        assert!(outside(words(&sp, &over), "word offsets").contains("more than 4194304 pieces"));
        // Names: a word and a separator, as often.
        let rules = table();
        let most = "a_".repeat(MAX_PIECES / 2);
        assert_eq!(name(&rules, &most).unwrap().count(), MAX_PIECES);
        let over = "a_".repeat(MAX_PIECES / 2 + 1);
        assert!(outside(name(&rules, &over), "an identifier's words")
            .contains("more than 4194304 pieces"));
        // Sentences: a paragraph of one sentence and the blank line after it, as often.
        let most = "a\n\n".repeat(MAX_PIECES / 2);
        let s = sentences(&sp, &most).unwrap();
        assert_eq!(s.count(), MAX_PIECES);
        assert_eq!(
            s.piece(MAX_PIECES - 2).map(|p| p.label()),
            Some((MAX_PIECES / 2) as u32)
        );
        let over = "a\n\n".repeat(MAX_PIECES / 2 + 1);
        assert!(
            outside(sentences(&sp, &over), "sentence offsets").contains("more than 4194304 pieces")
        );
    }

    #[test]
    fn the_words_of_a_name_are_refused_where_the_tokens_do_not_fit() {
        let rules = table();
        let found = name(&rules, "étéChaud").unwrap();
        let reason = |text: &str, tokens: &Tokens| match name_words(text, tokens) {
            Err(Error::OutsideDomain {
                operation: "an identifier's words",
                reason,
            }) => reason,
            other => panic!("expected a refusal, found {other:?}"),
        };
        // Not in bytes, another length, an end inside a character.
        let index = UnitIndex::new("étéChaud", 8).unwrap();
        let scalars = found.convert("étéChaud", &index, Unit::Scalar).unwrap();
        assert!(reason("étéChaud", &scalars).contains("scalar"));
        assert!(reason("étéChau", &found).contains("10 bytes and the text has 9"));
        let inside = made(Unit::Byte, 10, &[(0, 1, 1), (1, 10, 1)]).unwrap();
        assert!(reason("étéChaud", &inside).contains("byte 1 is inside a character"));
        // The tokens of any tiling in bytes are lower-cased, a gap left out.
        let any = made(Unit::Byte, 10, &[(0, 5, 7), (5, 6, 0), (6, 10, 9)]).unwrap();
        assert_eq!(name_words("ÉTÉCHAUD", &any).unwrap(), ["été", "haud"]);
        // Lower case is taken character by character, and may be longer than the original.
        let dotted = name(&rules, "İx").unwrap();
        assert_eq!(name_words("İx", &dotted).unwrap(), ["i\u{307}x"]);
    }

    #[test]
    fn a_forged_answer_of_words_is_refused() {
        let (sp, text) = (splitter(), "It's 2.5 m.");
        let honest = [
            (0, 4, 1),
            (4, 5, 0),
            (5, 8, 2),
            (8, 9, 0),
            (9, 10, 1),
            (10, 11, 0),
        ];
        assert!(check_words(
            &sp,
            text,
            &made(Unit::Byte, 11, &honest).unwrap()
        ));
        let forged: [&[(usize, usize, u32)]; 9] = [
            // An end moved by one byte, either way.
            &[(0, 5, 1), (5, 8, 2), (8, 9, 0), (9, 10, 1), (10, 11, 0)],
            &[
                (0, 3, 1),
                (3, 5, 0),
                (5, 8, 2),
                (8, 9, 0),
                (9, 10, 1),
                (10, 11, 0),
            ],
            // A token merged with the gap beside it, and with the token after that.
            &[(0, 4, 1), (4, 8, 2), (8, 9, 0), (9, 10, 1), (10, 11, 0)],
            &[(0, 8, 1), (8, 9, 0), (9, 10, 1), (10, 11, 0)],
            // A token split in two.
            &[
                (0, 2, 1),
                (2, 4, 1),
                (4, 5, 0),
                (5, 8, 2),
                (8, 9, 0),
                (9, 10, 1),
                (10, 11, 0),
            ],
            &[
                (0, 4, 1),
                (4, 5, 0),
                (5, 6, 2),
                (6, 8, 2),
                (8, 9, 0),
                (9, 10, 1),
                (10, 11, 0),
            ],
            // WORD and NUMBER exchanged, a label that is neither, a word given as a gap.
            &[
                (0, 4, 2),
                (4, 5, 0),
                (5, 8, 1),
                (8, 9, 0),
                (9, 10, 1),
                (10, 11, 0),
            ],
            &[
                (0, 4, 3),
                (4, 5, 0),
                (5, 8, 2),
                (8, 9, 0),
                (9, 10, 1),
                (10, 11, 0),
            ],
            &[(0, 4, 1), (4, 5, 0), (5, 8, 2), (8, 11, 0)],
        ];
        for pieces in forged {
            assert!(
                !check_words(&sp, text, &made(Unit::Byte, 11, pieces).unwrap()),
                "{pieces:?}"
            );
        }
        // The length changed, the unit changed with the same numbers, the words of another text.
        let mut longer = honest.to_vec();
        longer[5] = (10, 12, 0);
        assert!(!check_words(
            &sp,
            text,
            &made(Unit::Byte, 12, &longer).unwrap()
        ));
        assert!(!check_words(
            &sp,
            text,
            &made(Unit::Scalar, 11, &honest).unwrap()
        ));
        assert!(!check_words(
            &sp,
            text,
            &made(Unit::Utf16, 11, &honest).unwrap()
        ));
        assert!(!check_words(
            &sp,
            "It's 2,5 m!",
            &words(&sp, "Its' 2.5 m.").unwrap()
        ));
        assert!(!check_words(&sp, text, &words(&sp, "").unwrap()));
        // An end inside a character, and on the boundary after it.
        let text = "café n’est";
        let honest = words(&sp, text).unwrap();
        assert_eq!(shown(&honest), "0..5:1 5..6:0 6..13:1");
        assert!(check_words(&sp, text, &honest));
        assert!(!check_words(
            &sp,
            text,
            &made(Unit::Byte, 13, &[(0, 4, 1), (4, 6, 0), (6, 13, 1)]).unwrap()
        ));
        assert!(!check_words(
            &sp,
            text,
            &made(Unit::Byte, 13, &[(0, 6, 1), (6, 13, 1)]).unwrap()
        ));
        assert!(!check_words(
            &sp,
            text,
            &made(
                Unit::Byte,
                13,
                &[(0, 5, 1), (5, 6, 0), (6, 8, 1), (8, 13, 1)]
            )
            .unwrap()
        ));
        // Another splitter: its apostrophes differ, so the words do.
        let bare = Splitter::read(
            "splitter\nterminators .\nclosers\nopeners\nabbreviations\ninitials no\nlist-markers\napostrophes\njoiners",
        )
        .unwrap();
        assert!(!check_words(&bare, text, &honest));
        assert!(check_words(&bare, text, &words(&bare, text).unwrap()));
    }

    #[test]
    fn a_forged_answer_of_sentences_is_refused() {
        let sp = splitter();
        let text = "Dr. Lee came. It rained!\nDid it?\n\n- one item. Two.\n";
        let honest = [
            (0, 13, 1),
            (13, 14, 0),
            (14, 24, 1),
            (24, 25, 0),
            (25, 32, 1),
            (32, 34, 0),
            (34, 45, 2),
            (45, 46, 0),
            (46, 50, 2),
            (50, 51, 0),
        ];
        assert!(check_sentences(
            &sp,
            text,
            &made(Unit::Byte, 51, &honest).unwrap()
        ));
        let with = |at: usize, piece: (usize, usize, u32)| {
            let mut pieces = honest.to_vec();
            pieces[at] = piece;
            made(Unit::Byte, 51, &pieces).unwrap()
        };
        // A label raised by one, lowered to that of the paragraph before, a sentence as a gap.
        assert!(!check_sentences(&sp, text, &with(4, (25, 32, 2))));
        assert!(!check_sentences(&sp, text, &with(6, (34, 45, 1))));
        assert!(!check_sentences(&sp, text, &with(8, (46, 50, 3))));
        // Two sentences merged, in one paragraph and across two.
        let merged = [
            (0, 24, 1),
            (24, 25, 0),
            (25, 32, 1),
            (32, 34, 0),
            (34, 45, 2),
            (45, 46, 0),
            (46, 50, 2),
            (50, 51, 0),
        ];
        assert!(!check_sentences(
            &sp,
            text,
            &made(Unit::Byte, 51, &merged).unwrap()
        ));
        let across = [
            (0, 13, 1),
            (13, 14, 0),
            (14, 24, 1),
            (24, 25, 0),
            (25, 45, 1),
            (45, 46, 0),
            (46, 50, 2),
            (50, 51, 0),
        ];
        assert!(!check_sentences(
            &sp,
            text,
            &made(Unit::Byte, 51, &across).unwrap()
        ));
        // An end moved by one byte: the token takes the white space, or loses its full stop.
        let wider = [
            (0, 14, 1),
            (14, 24, 1),
            (24, 25, 0),
            (25, 32, 1),
            (32, 34, 0),
            (34, 45, 2),
            (45, 46, 0),
            (46, 50, 2),
            (50, 51, 0),
        ];
        assert!(!check_sentences(
            &sp,
            text,
            &made(Unit::Byte, 51, &wider).unwrap()
        ));
        let mut shorter = honest.to_vec();
        shorter[0] = (0, 12, 1);
        shorter[1] = (12, 14, 0);
        assert!(!check_sentences(
            &sp,
            text,
            &made(Unit::Byte, 51, &shorter).unwrap()
        ));
        // A sentence split in two, the last gap given to the last sentence.
        let mut split = honest.to_vec();
        split.splice(0..1, [(0, 3, 1), (3, 13, 1)]);
        assert!(!check_sentences(
            &sp,
            text,
            &made(Unit::Byte, 51, &split).unwrap()
        ));
        let mut tail = honest.to_vec();
        tail.truncate(8);
        tail.push((46, 51, 2));
        assert!(!check_sentences(
            &sp,
            text,
            &made(Unit::Byte, 51, &tail).unwrap()
        ));
        // The unit changed, the length changed, the sentences of another text.
        assert!(!check_sentences(
            &sp,
            text,
            &made(Unit::Scalar, 51, &honest).unwrap()
        ));
        let mut longer = honest.to_vec();
        longer[9] = (50, 52, 0);
        assert!(!check_sentences(
            &sp,
            text,
            &made(Unit::Byte, 52, &longer).unwrap()
        ));
        assert!(!check_sentences(&sp, text, &sentences(&sp, "").unwrap()));
        assert!(!check_sentences(&sp, "a b", &words(&sp, "a b").unwrap()));
        // An end inside a character.
        let text = "éa. É.";
        assert_eq!(
            shown(&sentences(&sp, text).unwrap()),
            "0..4:1 4..5:0 5..8:1"
        );
        assert!(!check_sentences(
            &sp,
            text,
            &made(Unit::Byte, 8, &[(0, 1, 1), (1, 5, 0), (5, 8, 1)]).unwrap()
        ));
    }

    #[test]
    fn a_forged_answer_of_a_name_is_refused() {
        let rules = table();
        let text = "HTTPServer2Go";
        let honest = [(0, 4, 1), (4, 10, 3), (10, 11, 4), (11, 13, 5)];
        assert!(check_name(
            &rules,
            text,
            &made(Unit::Byte, 13, &honest).unwrap()
        ));
        let forged: [&[(usize, usize, u32)]; 9] = [
            // A cut labelled with a rule that does not hold there, and with the start's label.
            &[(0, 4, 1), (4, 10, 2), (10, 11, 4), (11, 13, 5)],
            &[(0, 4, 1), (4, 10, 3), (10, 11, 5), (11, 13, 5)],
            &[(0, 4, 1), (4, 10, 1), (10, 11, 4), (11, 13, 5)],
            // A label that names no rule of the table, and a gap that holds no separator.
            &[(0, 4, 1), (4, 10, 6), (10, 11, 4), (11, 13, 5)],
            &[(0, 4, 1), (4, 10, 0), (10, 11, 1), (11, 13, 5)],
            // A cut removed, and a cut added where no rule holds.
            &[(0, 10, 1), (10, 11, 4), (11, 13, 5)],
            &[(0, 2, 1), (2, 4, 2), (4, 10, 3), (10, 11, 4), (11, 13, 5)],
            // The first token labelled as a cut, and a cut moved by one byte.
            &[(0, 4, 3), (4, 10, 3), (10, 11, 4), (11, 13, 5)],
            &[(0, 5, 1), (5, 10, 3), (10, 11, 4), (11, 13, 5)],
        ];
        for pieces in forged {
            assert!(
                !check_name(&rules, text, &made(Unit::Byte, 13, pieces).unwrap()),
                "{pieces:?}"
            );
        }
        assert!(!check_name(
            &rules,
            text,
            &made(Unit::Scalar, 13, &honest).unwrap()
        ));
        assert!(!check_name(
            &rules,
            "HTTPServer2G",
            &made(Unit::Byte, 13, &honest).unwrap()
        ));
        // A later rule that also holds: under `l|U a|U` both hold between `o` and `B`.
        let both = NameRules::read("names\nseparators _\ncuts l|U a|U").unwrap();
        assert_eq!(shown(&name(&both, "fooBar").unwrap()), "0..3:1 3..6:2");
        assert!(check_name(
            &both,
            "fooBar",
            &made(Unit::Byte, 6, &[(0, 3, 1), (3, 6, 2)]).unwrap()
        ));
        assert!(!check_name(
            &both,
            "fooBar",
            &made(Unit::Byte, 6, &[(0, 3, 1), (3, 6, 3)]).unwrap()
        ));
        // A separator given to a word, a gap cut in two by a token of separators, a word as a gap.
        let text = "foo__bar";
        assert_eq!(shown(&name(&rules, text).unwrap()), "0..3:1 3..5:0 5..8:1");
        for pieces in [
            &[(0, 4, 1), (4, 5, 0), (5, 8, 1)][..],
            &[(0, 3, 1), (3, 4, 0), (4, 8, 1)],
            &[(0, 3, 1), (3, 4, 0), (4, 5, 1), (5, 8, 1)],
            &[(0, 3, 0), (3, 5, 1), (5, 8, 0)],
            &[(0, 8, 1)],
        ] {
            assert!(
                !check_name(&rules, text, &made(Unit::Byte, 8, pieces).unwrap()),
                "{pieces:?}"
            );
        }
        // A rule never reaches across a separator: `a|9` does not hold between `x_` and `1`.
        let text = "x_1";
        assert_eq!(shown(&name(&rules, text).unwrap()), "0..1:1 1..2:0 2..3:1");
        assert!(!check_name(
            &rules,
            text,
            &made(Unit::Byte, 3, &[(0, 1, 1), (1, 2, 0), (2, 3, 4)]).unwrap()
        ));
        // An end inside a character.
        let text = "étéChaud";
        assert!(!check_name(
            &rules,
            text,
            &made(Unit::Byte, 10, &[(0, 1, 1), (1, 5, 1), (5, 10, 2)]).unwrap()
        ));
        // Another table: the same pieces are not its answer.
        let other = NameRules::read("names\nseparators _\ncuts U|Ul l|U").unwrap();
        assert!(!check_name(
            &other,
            "HTTPServer2Go",
            &made(Unit::Byte, 13, &honest).unwrap()
        ));
    }

    #[test]
    fn the_answers_are_functions_of_the_text_and_the_delivered_value() {
        // The same input gives the same bytes, and a table read again cuts alike.
        let sp = splitter();
        let text = "Dr. Lee's 2.5 cats came. It rained!";
        assert_eq!(
            words(&sp, text).unwrap(),
            words(&Splitter::read(&sp.text()).unwrap(), text).unwrap()
        );
        assert_eq!(
            sentences(&sp, text).unwrap().digest(),
            sentences(&Splitter::read(&sp.text()).unwrap(), text)
                .unwrap()
                .digest()
        );
        let rules = table();
        let again = NameRules::read(&rules.text()).unwrap();
        assert_eq!(
            name(&rules, "parseHTTPHeader_v2").unwrap().bytes(),
            name(&again, "parseHTTPHeader_v2").unwrap().bytes()
        );
        assert_eq!(
            shown(&name(&rules, "parseHTTPHeader_v2").unwrap()),
            "0..5:1 5..9:2 9..15:3 15..16:0 16..17:1 17..18:4"
        );
        // A value is its bytes: equal values, equal digests; another label, another digest.
        let a = made(Unit::Byte, 3, &[(0, 3, 1)]).unwrap();
        let b = made(Unit::Byte, 3, &[(0, 3, 2)]).unwrap();
        assert_eq!(a, a.clone());
        assert_ne!(a, b);
        assert_ne!(a.digest(), b.digest());
        assert_eq!(a.digest(), hex(&sha256(&a.bytes())));
    }
}
