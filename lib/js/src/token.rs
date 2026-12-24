//! The binding of `fastwsp::ground::token`.

use super::span::{JsSpan, JsUnitIndex};
use super::{count, frozen, list, outside, refused, show, JsSplitter, Out};
use fastwsp::ground::{span, token};
use js_sys::Reflect;
use wasm_bindgen::prelude::*;

/// A unit of offsets by its name: `"byte"`, `"scalar"` or `"utf16"`.
fn token_unit(name: &str) -> Out<span::Unit> {
    span::Unit::named(name).map_err(refused)
}

/// Pieces as the crate's intervals: an array of `Span`s, or of records with `start`, `end` and
/// `label`. They are read through their properties, so a caller's `Span` stays usable.
fn token_pieces(v: &JsValue) -> Out<Vec<span::Span>> {
    list(v, "pieces")?
        .iter()
        .map(|item| {
            if !item.is_object() {
                return Err(outside("pieces", format!("{} is not a span", show(item))));
            }
            let field = |name: &str| Reflect::get(item, &JsValue::from_str(name));
            span::Span::new(
                count(&field("start")?)?,
                count(&field("end")?)?,
                count(&field("label")?)?,
            )
            .map_err(refused)
        })
        .collect()
}

/// The crate's intervals as a frozen array of `Span`.
fn token_spans(spans: Vec<span::Span>) -> JsValue {
    frozen(spans.into_iter().map(|piece| JsValue::from(JsSpan(piece))))
}

/// A text cut into pieces that tile it (TOKEN-SPAN): tokens, each a `Span` with a label, and the
/// gaps between them, each a `Span` with the label 0. `new Tokens(unit, length, pieces)` takes
/// the unit the offsets are counted in (`"byte"`, `"scalar"` or `"utf16"`), the text's length in
/// that unit and the pieces in order. The pieces are never empty, the first starts at 0, each
/// starts where the one before ends and the last ends at the length; no two gaps stand side by
/// side. Refused with `OutsideDomain`: pieces that do not tile the length so, and more than 2^22
/// pieces. `words`, `sentences` and `name` give byte offsets; `convert(text, index, target)`
/// gives the same pieces in another unit (`"utf16"` is how a string is indexed). `bytes()`,
/// `digest()` and `Tokens.read(data)` write it, name it and read it back. It holds no text.
#[wasm_bindgen(js_name = Tokens)]
pub struct JsTokens(token::Tokens);

#[wasm_bindgen(js_class = Tokens)]
impl JsTokens {
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "\"byte\" | \"scalar\" | \"utf16\"")] unit: &str,
        #[wasm_bindgen(unchecked_param_type = "number")] length: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly Span[]")] pieces: JsValue,
    ) -> Out<JsTokens> {
        token::Tokens::new(token_unit(unit)?, count(&length)?, &token_pieces(&pieces)?)
            .map(JsTokens)
            .map_err(refused)
    }

    /// The unit its offsets are counted in: `"byte"`, `"scalar"` or `"utf16"`.
    #[wasm_bindgen(getter, unchecked_return_type = "\"byte\" | \"scalar\" | \"utf16\"")]
    pub fn unit(&self) -> String {
        self.0.unit().name().into()
    }

    /// The text's length, in that unit.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
    }

    /// How many pieces it holds, gaps included.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.0.count()
    }

    /// Piece `i`, a gap with the label 0; `undefined` past the last.
    pub fn piece(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] i: JsValue,
    ) -> Out<Option<JsSpan>> {
        Ok(self.0.piece(count(&i)?).map(JsSpan))
    }

    /// Every piece, in order.
    #[wasm_bindgen(unchecked_return_type = "readonly Span[]")]
    pub fn pieces(&self) -> JsValue {
        token_spans(self.0.pieces())
    }

    /// The pieces that are not gaps, in order.
    #[wasm_bindgen(unchecked_return_type = "readonly Span[]")]
    pub fn tokens(&self) -> JsValue {
        token_spans(self.0.tokens())
    }

    /// The index of the one piece that holds `offset`; `undefined` at the length and past it.
    pub fn at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] offset: JsValue,
    ) -> Out<Option<usize>> {
        Ok(self.0.at(count(&offset)?))
    }

    /// The same pieces with every offset counted in `target`, by a `UnitIndex` of the same text.
    /// Refused with whatever `UnitIndex.convert` refuses: an index of another text, an end past
    /// the text, an end inside a character, and that also where `target` is the value's own unit.
    pub fn convert(
        &self,
        text: &str,
        index: &JsUnitIndex,
        #[wasm_bindgen(unchecked_param_type = "\"byte\" | \"scalar\" | \"utf16\"")] target: &str,
    ) -> Out<JsTokens> {
        self.0
            .convert(text, &index.0, token_unit(target)?)
            .map(JsTokens)
            .map_err(refused)
    }

    /// The bytes, 31 + 12 a piece: the line `token-spans 1`, one byte for the unit, the length
    /// and the number of pieces, 8 bytes each, then each piece's end, 8 bytes, and its label, 4
    /// bytes, every number little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The value whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write; with `Overflow`: a number past 2^32 - 1, which no offset here can be. It reads
    /// structure: whether the pieces are the words of a text is `checkWords`'s question.
    pub fn read(data: &[u8]) -> Out<JsTokens> {
        token::Tokens::read(data).map(JsTokens).map_err(refused)
    }
}

/// The words of a text as offsets (TOKEN-SPAN): the words `splitter.words(text)` gives, each
/// where it stands, in bytes of UTF-8, and the stretches between them as gaps. A word that starts
/// with a letter has the label 1, one that starts with a digit the label 2, a gap the label 0. A
/// token's text, each apostrophe replaced by the first one listed and then lower-cased, is the
/// word the splitter gives in that place. Refused with `OutsideDomain`: a text that gives more
/// than 2^22 pieces.
#[wasm_bindgen]
pub fn token_words(splitter: &JsSplitter, text: &str) -> Out<JsTokens> {
    token::words(&splitter.0, text)
        .map(JsTokens)
        .map_err(refused)
}

/// The sentences of a text as offsets (TOKEN-SPAN): the sentences `splitter.split(text)` gives,
/// each where it stands, in bytes of UTF-8, labelled with the number of its paragraph counted
/// from 1, and the white space between them as gaps, label 0. A token's text is that sentence
/// once every run of white space that holds a line break is read as one space. Refused with
/// `OutsideDomain`: a text that gives more than 2^22 pieces.
#[wasm_bindgen]
pub fn token_sentences(splitter: &JsSplitter, text: &str) -> Out<JsTokens> {
    token::sentences(&splitter.0, text)
        .map(JsTokens)
        .map_err(refused)
}

/// Whether `tokens` holds the words of `text` under `splitter` (TOKEN-SPAN). It reads the text,
/// the splitter and the answer, compares the tokens with the words `splitter.words` gives as
/// text, and never calls `words`.
#[wasm_bindgen]
pub fn token_check_words(splitter: &JsSplitter, text: &str, tokens: &JsTokens) -> bool {
    token::check_words(&splitter.0, text, &tokens.0)
}

/// Whether `tokens` holds the sentences of `text` under `splitter` (TOKEN-SPAN). It reads the
/// text, the splitter and the answer, compares the tokens with the sentences `splitter.split`
/// gives as text, and never calls `sentences`.
#[wasm_bindgen]
pub fn token_check_sentences(splitter: &JsSplitter, text: &str, tokens: &JsTokens) -> bool {
    token::check_sentences(&splitter.0, text, &tokens.0)
}

/// How an identifier is cut into words (TOKEN-NAMES): the characters that part words, and the
/// cut rules, read with `NameRules.read(text)` from three lines: `names`, then `separators` and
/// its characters, then `cuts` and its rules. A cut is `LEFT|RIGHT`, each side one to four class
/// letters: `a` a letter, `U` an upper-case letter, `l` a lower-case letter, `9` a digit, `x` any
/// character. The order of the cuts is their rank. Refused with `GrammarError`, every wrong line
/// named: a text that is not such a table, and more than 64 of either. `text()`, `bytes()` and
/// `digest()` write it and name it. Nothing about a writing style is built in.
#[wasm_bindgen(js_name = NameRules)]
pub struct JsNameRules(token::NameRules);

#[wasm_bindgen(js_class = NameRules)]
impl JsNameRules {
    pub fn read(text: &str) -> Out<JsNameRules> {
        token::NameRules::read(text)
            .map(JsNameRules)
            .map_err(refused)
    }

    /// Its text, in the one canonical form: three lines, no line feed at the end.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The separators, as written, in order, each a string of one character.
    pub fn separators(&self) -> Vec<String> {
        self.0.separators().iter().map(char::to_string).collect()
    }

    /// How many cut rules it holds.
    #[wasm_bindgen(getter)]
    pub fn cuts(&self) -> usize {
        self.0.cuts()
    }

    /// Cut rule `k` as written, such as `l|U`; `undefined` past the last.
    pub fn cut(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] k: JsValue,
    ) -> Out<Option<String>> {
        Ok(self.0.cut(count(&k)?).map(str::to_string))
    }
}

/// An identifier cut into words (TOKEN-NAMES), as offsets in bytes of UTF-8 that tile it. A
/// stretch of separators is one gap, label 0. Between two characters of a stretch without one, a
/// rule holds when the characters on its two sides are of the classes it writes; the stretch is
/// cut wherever a rule holds. The first word of a stretch has the label 1; a word that begins at
/// a cut has the label 2 + k, k being the first rule of the table that holds there. Refused with
/// `OutsideDomain`: a text that gives more than 2^22 pieces.
#[wasm_bindgen]
pub fn token_name(rules: &JsNameRules, text: &str) -> Out<JsTokens> {
    token::name(&rules.0, text).map(JsTokens).map_err(refused)
}

/// The words of an identifier in one normal form (TOKEN-NAMES): each token's text, lower-cased
/// character by character, in order. Refused with `OutsideDomain`: tokens not counted in bytes,
/// a length that is not the text's, and an end that is not a character boundary of the text.
#[wasm_bindgen]
pub fn token_name_words(text: &str, tokens: &JsTokens) -> Out<Vec<String>> {
    token::name_words(text, &tokens.0).map_err(refused)
}

/// Whether `tokens` holds the words of the identifier `text` under `rules` (TOKEN-NAMES). It
/// reads each rule from its text, by a matcher of its own, and never calls `name`.
#[wasm_bindgen]
pub fn token_check_name(rules: &JsNameRules, text: &str, tokens: &JsTokens) -> bool {
    token::check_name(&rules.0, text, &tokens.0)
}
