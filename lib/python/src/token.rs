//! The binding of `fastwsp::ground::token`.

use super::span::{PySpan, PyUnitIndex};
use super::{refused, Count, PySplitter};
use fastwsp::ground::{span, token};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// A unit of offsets by its name: `"byte"`, `"scalar"` or `"utf16"`.
fn token_unit(name: &str) -> PyResult<span::Unit> {
    span::Unit::named(name).map_err(refused)
}

/// The crate's intervals as a list of `Span`.
fn token_spans(spans: Vec<span::Span>) -> Vec<PySpan> {
    spans.into_iter().map(PySpan).collect()
}

/// A text cut into pieces that tile it (TOKEN-SPAN): tokens, each a `Span` with a label, and the
/// gaps between them, each a `Span` with the label 0. `Tokens(unit, length, pieces)` takes the
/// unit the offsets are counted in (`"byte"`, `"scalar"` or `"utf16"`), the text's length in that
/// unit and the pieces in order. The pieces are never empty, the first starts at 0, each starts
/// where the one before ends and the last ends at the length; no two gaps stand side by side.
/// Refused with `OutsideDomain`: pieces that do not tile the length so, and more than 2^22
/// pieces. `words`, `sentences` and `name` give byte offsets; `convert(text, index, target)`
/// gives the same pieces in another unit (`"scalar"` is how a `str` is indexed). `bytes()`,
/// `digest()` and `Tokens.read(data)` write it, name it and read it back. It holds no text.
#[pyclass(frozen, eq, module = "fastwsp.ground.token", name = "Tokens")]
#[derive(PartialEq, Eq)]
struct PyTokens(token::Tokens);

#[pymethods]
impl PyTokens {
    #[new]
    fn new(unit: &str, length: Count<usize>, pieces: Vec<PyRef<'_, PySpan>>) -> PyResult<Self> {
        let pieces: Vec<span::Span> = pieces.iter().map(|piece| piece.0).collect();
        token::Tokens::new(token_unit(unit)?, length.0, &pieces)
            .map(Self)
            .map_err(refused)
    }

    /// The unit its offsets are counted in: `"byte"`, `"scalar"` or `"utf16"`.
    #[getter]
    fn unit(&self) -> &'static str {
        self.0.unit().name()
    }

    /// The text's length, in that unit.
    #[getter]
    fn length(&self) -> usize {
        self.0.len()
    }

    /// How many pieces it holds, gaps included.
    #[getter]
    fn count(&self) -> usize {
        self.0.count()
    }

    /// Piece `i`, a gap with the label 0; `None` past the last.
    fn piece(&self, i: Count<usize>) -> Option<PySpan> {
        self.0.piece(i.0).map(PySpan)
    }

    /// Every piece, in order.
    fn pieces(&self) -> Vec<PySpan> {
        token_spans(self.0.pieces())
    }

    /// The pieces that are not gaps, in order.
    fn tokens(&self) -> Vec<PySpan> {
        token_spans(self.0.tokens())
    }

    /// The index of the one piece that holds `offset`; `None` at the length and past it.
    fn at(&self, offset: Count<usize>) -> Option<usize> {
        self.0.at(offset.0)
    }

    /// The same pieces with every offset counted in `target`, by a `UnitIndex` of the same text.
    /// Refused with whatever `UnitIndex.convert` refuses: an index of another text, an end past
    /// the text, an end inside a character, and that also where `target` is the value's own unit.
    fn convert(&self, text: &str, index: &PyUnitIndex, target: &str) -> PyResult<Self> {
        self.0
            .convert(text, &index.0, token_unit(target)?)
            .map(Self)
            .map_err(refused)
    }

    /// The bytes, 31 + 12 a piece: the line `token-spans 1`, one byte for the unit, the length
    /// and the number of pieces, 8 bytes each, then each piece's end, 8 bytes, and its label, 4
    /// bytes, every number little-endian.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The value whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write. It reads structure: whether the pieces are the words of a text is `check_words`'s
    /// question.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        token::Tokens::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Tokens(unit={:?}, length={}, count={})",
            self.0.unit().name(),
            self.0.len(),
            self.0.count()
        )
    }
}

/// The words of a text as offsets (TOKEN-SPAN): the words `splitter.words(text)` gives, each
/// where it stands, in bytes of UTF-8, and the stretches between them as gaps. A word that starts
/// with a letter has the label 1, one that starts with a digit the label 2, a gap the label 0. A
/// token's text, each apostrophe replaced by the first one listed and then lower-cased, is the
/// word the splitter gives in that place. Refused with `OutsideDomain`: a text that gives more
/// than 2^22 pieces.
#[pyfunction]
fn token_words(splitter: &PySplitter, text: &str) -> PyResult<PyTokens> {
    token::words(&splitter.0, text)
        .map(PyTokens)
        .map_err(refused)
}

/// The sentences of a text as offsets (TOKEN-SPAN): the sentences `splitter.split(text)` gives,
/// each where it stands, in bytes of UTF-8, labelled with the number of its paragraph counted
/// from 1, and the white space between them as gaps, label 0. A token's text is that sentence
/// once every run of white space that holds a line break is read as one space. Refused with
/// `OutsideDomain`: a text that gives more than 2^22 pieces.
#[pyfunction]
fn token_sentences(splitter: &PySplitter, text: &str) -> PyResult<PyTokens> {
    token::sentences(&splitter.0, text)
        .map(PyTokens)
        .map_err(refused)
}

/// Whether `tokens` holds the words of `text` under `splitter` (TOKEN-SPAN). It reads the text,
/// the splitter and the answer, compares the tokens with the words `splitter.words` gives as
/// text, and never calls `words`.
#[pyfunction]
fn token_check_words(splitter: &PySplitter, text: &str, tokens: &PyTokens) -> bool {
    token::check_words(&splitter.0, text, &tokens.0)
}

/// Whether `tokens` holds the sentences of `text` under `splitter` (TOKEN-SPAN). It reads the
/// text, the splitter and the answer, compares the tokens with the sentences `splitter.split`
/// gives as text, and never calls `sentences`.
#[pyfunction]
fn token_check_sentences(splitter: &PySplitter, text: &str, tokens: &PyTokens) -> bool {
    token::check_sentences(&splitter.0, text, &tokens.0)
}

/// How an identifier is cut into words (TOKEN-NAMES): the characters that part words, and the
/// cut rules, read with `NameRules.read(text)` from three lines: `names`, then `separators` and
/// its characters, then `cuts` and its rules. A cut is `LEFT|RIGHT`, each side one to four class
/// letters: `a` a letter, `U` an upper-case letter, `l` a lower-case letter, `9` a digit, `x` any
/// character. The order of the cuts is their rank. Refused with `GrammarError`, every wrong line
/// named: a text that is not such a table, and more than 64 of either. `text()`, `bytes()` and
/// `digest()` write it and name it. Nothing about a writing style is built in.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.token", name = "NameRules")]
#[derive(PartialEq, Eq, Hash)]
struct PyNameRules(token::NameRules);

#[pymethods]
impl PyNameRules {
    #[staticmethod]
    fn read(text: &str) -> PyResult<Self> {
        token::NameRules::read(text).map(Self).map_err(refused)
    }

    /// Its text, in the one canonical form: three lines, no line feed at the end.
    fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The separators, as written, in order, each a string of one character.
    fn separators(&self) -> Vec<String> {
        self.0.separators().iter().map(char::to_string).collect()
    }

    /// How many cut rules it holds.
    #[getter]
    fn cuts(&self) -> usize {
        self.0.cuts()
    }

    /// Cut rule `k` as written, such as `l|U`; `None` past the last.
    fn cut(&self, k: Count<usize>) -> Option<String> {
        self.0.cut(k.0).map(str::to_string)
    }

    fn __repr__(&self) -> String {
        format!("NameRules(digest={:?})", self.0.digest())
    }
}

/// An identifier cut into words (TOKEN-NAMES), as offsets in bytes of UTF-8 that tile it. A
/// stretch of separators is one gap, label 0. Between two characters of a stretch without one, a
/// rule holds when the characters on its two sides are of the classes it writes; the stretch is
/// cut wherever a rule holds. The first word of a stretch has the label 1; a word that begins at
/// a cut has the label 2 + k, k being the first rule of the table that holds there. Refused with
/// `OutsideDomain`: a text that gives more than 2^22 pieces.
#[pyfunction]
fn token_name(rules: &PyNameRules, text: &str) -> PyResult<PyTokens> {
    token::name(&rules.0, text).map(PyTokens).map_err(refused)
}

/// The words of an identifier in one normal form (TOKEN-NAMES): each token's text, lower-cased
/// character by character, in order. Refused with `OutsideDomain`: tokens not counted in bytes,
/// a length that is not the text's, and an end that is not a character boundary of the text.
#[pyfunction]
fn token_name_words(text: &str, tokens: &PyTokens) -> PyResult<Vec<String>> {
    token::name_words(text, &tokens.0).map_err(refused)
}

/// Whether `tokens` holds the words of the identifier `text` under `rules` (TOKEN-NAMES). It
/// reads each rule from its text, by a matcher of its own, and never calls `name`.
#[pyfunction]
fn token_check_name(rules: &PyNameRules, text: &str, tokens: &PyTokens) -> bool {
    token::check_name(&rules.0, text, &tokens.0)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("token_Tokens", py.get_type::<PyTokens>())?;
    m.add("token_NameRules", py.get_type::<PyNameRules>())?;
    m.add_function(wrap_pyfunction!(token_words, m)?)?;
    m.add_function(wrap_pyfunction!(token_sentences, m)?)?;
    m.add_function(wrap_pyfunction!(token_check_words, m)?)?;
    m.add_function(wrap_pyfunction!(token_check_sentences, m)?)?;
    m.add_function(wrap_pyfunction!(token_name, m)?)?;
    m.add_function(wrap_pyfunction!(token_name_words, m)?)?;
    m.add_function(wrap_pyfunction!(token_check_name, m)?)?;
    Ok(())
}
