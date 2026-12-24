//! `scan`: a table of names, and every place its names stand in a text of bytes.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SCAN-TRIE a static table of names with shared prefixes: both lookups and the longest prefix: [`Names`], [`MAX_NODES`], implemented
//! - SCAN-AHO-CORASICK every occurrence of every name of a table in a text, in one pass, across chunks: [`Matcher`], [`ScanState`], [`Hit`], [`hits_bytes`], [`hits_digest`], [`verify`], implemented
//!
//! **A name is a string of bytes.** Nothing here knows a character, a word or a language: no case
//! is folded, nothing is normalised, and every offset counts bytes. A [`Names`] table numbers its
//! names in increasing byte order, whatever order they were given in, and is named by the SHA-256
//! digest of its bytes.
//!
//! **The table** is Fredkin's trie memory (1960, pp. 490–492): a node for each beginning of a
//! name, names that begin alike sharing nodes, and a name read by following its path from the
//! root. It is made once from all its names, where trie memory is written and deleted one word
//! at a time, and a node holds only the children it has, in byte order, where Fredkin's register
//! holds a cell for every character.
//!
//! A [`Matcher`] is Aho and Corasick's pattern matching machine (1975): it reads a text once and
//! gives every occurrence of every name as a [`Hit`], where it starts, where it ends and which
//! name it is. The table is the machine's goto function (p. 334). At each node the matcher holds
//! the failure function, a link to the longest proper suffix that is a node (their Lemma 1,
//! p. 337), and the output function as a linked list (their Theorem 4, p. 338), a link to the
//! nearest such suffix that is a name; the hits that end at a position are read off that second
//! chain. Leaving the chain out would lose exactly the names that end inside longer ones. The
//! moves are their Algorithm 1 (p. 334), with failures; the next-move function of their
//! Algorithm 4 (p. 339) is not made.
//!
//! **The boundary rule** is data handed in: a class of byte values. An occurrence stands when the
//! byte before it and the byte after it are both outside the class, or the text ends there. With
//! no class every occurrence stands. The rule reads those two neighbours and nothing else. Under
//! a class, the second link goes to the nearest suffix that is a name and stands inside the
//! node, its byte before being one of the node's own, so that a byte settles in one step for its
//! node and one for each hit it gives.
//!
//! A text may arrive in chunks, cut anywhere: a [`ScanState`] carries the scan between them, and
//! is written as bytes that name no node, so another build can take it over. Each call of
//! [`Matcher::push`] works under a budget of hits and says how much of the chunk it read, so the
//! work done is never lost. [`verify`] checks a list of hits against the text and the names
//! alone: it never touches the matcher.

use crate::ground::text::{hex, sha256, Sha256};
use crate::Error;

/// The most nodes a table may hold, 16,777,216 (2^24): the root and one node for every distinct
/// prefix of a name. A limit above it is refused.
pub const MAX_NODES: u32 = 1 << 24;

/// No node, and no name.
const NONE: u32 = u32::MAX;
/// The eight bytes every state begins with.
const STATE_HEAD: &[u8; 8] = b"scan   \n";
/// The eight bytes every matcher begins with.
const MATCHER_HEAD: &[u8; 8] = b"matcher\n";

const OP_NEW: &str = "a table of names";
const OP_READ: &str = "a table of names read from bytes";
const OP_SCAN: &str = "a scan";
const OP_READ_STATE: &str = "a scan's state read from bytes";

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// A head line: the text, then the fewest spaces that make the line and its line feed fill a
/// multiple of 8 bytes, then the line feed.
fn head(mut line: String) -> String {
    while !(line.len() + 1).is_multiple_of(8) {
        line.push(' ');
    }
    line.push('\n');
    line
}

/// A decimal number with no leading zero, as a head line writes it.
fn number(word: &str) -> Option<usize> {
    if word.is_empty()
        || !word.bytes().all(|b| b.is_ascii_digit())
        || (word.len() > 1 && word.starts_with('0'))
    {
        return None;
    }
    word.parse().ok()
}

/// The `u64` written little-endian at `at`, or 0 where the bytes end before it.
fn le(bytes: &[u8], at: usize) -> u64 {
    bytes
        .get(at..)
        .and_then(|rest| rest.first_chunk::<8>())
        .map_or(0, |chunk| u64::from_le_bytes(*chunk))
}

/// Bytes as a message shows them.
fn shown(bytes: &[u8]) -> String {
    format!("{:?}", String::from_utf8_lossy(bytes))
}

/// A static table of names: strings of bytes, each of at least one byte, no two equal.
///
/// The names are numbered from 0 in increasing byte order (a name sorts before every longer name
/// it begins), so the table of the same names is the same table in whatever order they were
/// given. It answers a name's number, a number's name, and the longest name that begins a text.
/// Names that begin alike share nodes: [`Names::nodes`] is 1 more than the number of distinct
/// prefixes, and the table holds at most `13·nodes + 4·len + 4` bytes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::scan::Names;
/// let table = Names::new(&["he", "she", "his", "hers"], 100)?;
/// assert_eq!((table.len(), table.nodes()), (4, 10));
/// assert_eq!(table.number(b"hers"), Some(1));
/// assert_eq!(table.name(3), Some(b"she".to_vec()));
/// assert_eq!(table.longest_prefix(b"hers and his"), Some(1));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Names {
    /// The children of node `v` are the nodes `start[v]..start[v + 1]`, in the order of their bytes.
    start: Vec<u32>,
    /// The byte that leads into each node. The root's is unread.
    label: Vec<u8>,
    /// Each node's parent. The root's is itself.
    parent: Vec<u32>,
    /// The number of the name that ends at each node, or `NONE`.
    name_of: Vec<u32>,
    /// The node each name ends at.
    node_of: Vec<u32>,
}

impl Names {
    /// The table of `names`, holding at most `limit` nodes. Refused with `OutsideDomain`: a name
    /// of no bytes, a name given twice, a `limit` above [`MAX_NODES`], which is 16,777,216, and
    /// names that need more than `limit` nodes. While it is made it takes at most
    /// `37·nodes + 20·len + 4` bytes beside the names it is given.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Names;
    /// let table = Names::new(&["b", "ab", "a"], 4)?;
    /// assert_eq!(table.name(0), Some(b"a".to_vec()));
    /// assert!(Names::new(&["ab"], 2).is_err());
    /// assert!(Names::new(&["a", "a"], 9).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new<N: AsRef<[u8]>>(names: &[N], limit: u32) -> Result<Names, Error> {
        if limit > MAX_NODES {
            return Err(past_most(OP_NEW, limit));
        }
        let mut sorted: Vec<&[u8]> = names.iter().map(AsRef::as_ref).collect();
        if sorted.iter().any(|name| name.is_empty()) {
            return Err(refuse(OP_NEW, "a name of no bytes"));
        }
        sorted.sort_unstable();
        if let Some(pair) = sorted.windows(2).find(|pair| pair[0] == pair[1]) {
            return Err(refuse(
                OP_NEW,
                format!("the name {} is given twice", shown(pair[0])),
            ));
        }
        let common = |i: usize| match i {
            0 => 0,
            _ => sorted[i - 1]
                .iter()
                .zip(sorted[i])
                .take_while(|(a, b)| a == b)
                .count(),
        };
        let nodes = (0..sorted.len()).fold(1usize, |nodes, i| {
            nodes.saturating_add(sorted[i].len() - common(i))
        });
        if nodes > limit as usize {
            return Err(too_many(OP_NEW, nodes, limit));
        }
        let mut shared = Vec::with_capacity(sorted.len());
        let mut rest = Vec::with_capacity(sorted.len());
        let mut tail = Vec::with_capacity(nodes - 1);
        for (i, name) in sorted.iter().enumerate() {
            let same = common(i);
            shared.push(same as u32);
            rest.push((name.len() - same) as u32);
            tail.extend_from_slice(&name[same..]);
        }
        drop(sorted);
        Ok(build(&shared, &rest, &tail))
    }

    /// How many names the table holds.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Names;
    /// assert_eq!(Names::new(&["he", "she"], 9)?.len(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn len(&self) -> usize {
        self.node_of.len()
    }

    /// Whether the table holds no name.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Names;
    /// assert!(Names::new::<&str>(&[], 1)?.is_empty());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn is_empty(&self) -> bool {
        self.node_of.is_empty()
    }

    /// How many nodes the table holds: 1 for the root, and 1 for every distinct prefix of a name
    /// that is not empty.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Names;
    /// assert_eq!(Names::new(&["ab", "ac"], 9)?.nodes(), 4);
    /// assert_eq!(Names::new::<&str>(&[], 1)?.nodes(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn nodes(&self) -> usize {
        self.label.len()
    }

    /// The number of `name`, or `None` where it is not a name of the table.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Names;
    /// let table = Names::new(&["he", "she"], 9)?;
    /// assert_eq!(table.number(b"she"), Some(1));
    /// assert_eq!(table.number(b"sh"), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn number(&self, name: &[u8]) -> Option<u32> {
        let node = name.iter().try_fold(0, |node, &b| self.child(node, b))?;
        Some(self.name_of[node as usize]).filter(|&number| number != NONE)
    }

    /// The name numbered `number`, or `None` where the table holds no such number.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Names;
    /// let table = Names::new(&["he", "she"], 9)?;
    /// assert_eq!(table.name(0), Some(b"he".to_vec()));
    /// assert_eq!(table.name(2), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn name(&self, number: u32) -> Option<Vec<u8>> {
        let node = *self.node_of.get(usize::try_from(number).ok()?)?;
        Some(self.path(node))
    }

    /// The number of the longest name that begins `text`, or `None` where no name does.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Names;
    /// let table = Names::new(&["he", "hers"], 9)?;
    /// assert_eq!(table.longest_prefix(b"hers"), Some(1));
    /// assert_eq!(table.longest_prefix(b"her"), Some(0));
    /// assert_eq!(table.longest_prefix(b"she"), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn longest_prefix(&self, text: &[u8]) -> Option<u32> {
        let (mut node, mut longest) = (0, None);
        for &b in text {
            let Some(next) = self.child(node, b) else {
                break;
            };
            node = next;
            if self.name_of[node as usize] != NONE {
                longest = Some(self.name_of[node as usize]);
            }
        }
        longest
    }

    /// The bytes: a text line `names <count> <tail>`, padded with spaces so that the line and its
    /// line feed fill a multiple of 8 bytes; then for each name in order two `u64`, little-endian:
    /// how many leading bytes it shares with the name before, and how many more it has; then the
    /// tail, each name's remaining bytes in order.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Names;
    /// let bytes = Names::new(&["he", "she", "his", "hers"], 100)?.bytes();
    /// assert_eq!(bytes.len(), 89);
    /// assert!(bytes.starts_with(b"names 4 9      \n"));
    /// assert!(bytes.ends_with(b"hersisshe"));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let (count, tail) = (self.len(), self.nodes() - 1);
        let line = head(format!("names {count} {tail}"));
        let (mut pair, mut end) = (line.len(), line.len() + 16 * count);
        let mut out = vec![0; end + tail];
        out[..pair].copy_from_slice(line.as_bytes());
        // The nodes in the order of the names, held by no stack: down to a first child, or up
        // to the nearest node that has a next sibling. `low` is the least depth passed since
        // the name before, which is how many bytes this name shares with it.
        let (mut node, mut depth, mut low) = (0usize, 0u64, 0u64);
        loop {
            if node != 0 {
                out[end] = self.label[node];
                end += 1;
            }
            if self.name_of[node] != NONE {
                out[pair..pair + 8].copy_from_slice(&low.to_le_bytes());
                out[pair + 8..pair + 16].copy_from_slice(&(depth - low).to_le_bytes());
                pair += 16;
                low = depth;
            }
            if self.start[node] < self.start[node + 1] {
                node = self.start[node] as usize;
                depth += 1;
                continue;
            }
            loop {
                if node == 0 {
                    return out;
                }
                let above = self.parent[node] as usize;
                if node + 1 < self.start[above + 1] as usize {
                    node += 1;
                    low = low.min(depth - 1);
                    break;
                }
                node = above;
                depth -= 1;
            }
        }
    }

    /// The SHA-256 of the bytes, in lower-case hex.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Names;
    /// let table = Names::new(&["he", "she", "his", "hers"], 100)?;
    /// assert_eq!(
    ///     table.digest(),
    ///     "0bfa3ff5fcc957afc742d40d11105cbe3fa5101592e116e90524272af5f44080"
    /// );
    /// assert_eq!(table.digest(), Names::new(&["hers", "his", "she", "he"], 100)?.digest());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The table whose bytes these are, holding at most `limit` nodes. Refused with
    /// `OutsideDomain`: a `limit` above [`MAX_NODES`], which is 16,777,216, more nodes than
    /// `limit` (known from the head line, before anything is made), and any bytes
    /// that [`Names::bytes`] would not write: a head line that is not exactly as written, a
    /// length that is not the head's, a name of no bytes, a name out of order or given twice, and
    /// a count of shared bytes that is not the whole shared beginning.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Names;
    /// let table = Names::new(&["he", "she", "his", "hers"], 100)?;
    /// assert_eq!(Names::read(&table.bytes(), 10)?, table);
    /// assert!(Names::read(&table.bytes(), 9).is_err());
    /// assert!(Names::read(b"names 1 1\n", 10).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8], limit: u32) -> Result<Names, Error> {
        if limit > MAX_NODES {
            return Err(past_most(OP_READ, limit));
        }
        let feed = bytes
            .iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| refuse(OP_READ, "there is no head line"))?;
        let text = std::str::from_utf8(&bytes[..feed])
            .map_err(|_| refuse(OP_READ, "the head is not text"))?;
        let unread = || {
            refuse(
                OP_READ,
                format!("the head {text:?} is not `names <count> <tail>`"),
            )
        };
        let words: Vec<&str> = text.trim_end_matches(' ').split(' ').collect();
        let [word, count, tail] = words[..] else {
            return Err(unread());
        };
        let (Some(count), Some(tail)) = (number(count), number(tail)) else {
            return Err(unread());
        };
        let line = head(format!("names {count} {tail}"));
        if word != "names" || !bytes.starts_with(line.as_bytes()) {
            return Err(unread());
        }
        let need = count
            .checked_mul(16)
            .and_then(|pairs| pairs.checked_add(tail))
            .and_then(|body| body.checked_add(line.len()));
        if need != Some(bytes.len()) {
            return Err(refuse(
                OP_READ,
                format!(
                    "{} bytes, which is not what the head {text:?} says",
                    bytes.len()
                ),
            ));
        }
        if tail >= limit as usize {
            return Err(too_many(OP_READ, tail.saturating_add(1), limit));
        }
        let (pairs, tail) = bytes[line.len()..].split_at(16 * count);
        let mut shared = Vec::with_capacity(count);
        let mut rest = Vec::with_capacity(count);
        // The name before, and where the tail has been read to.
        let (mut before, mut at): (Vec<u8>, usize) = (Vec::new(), 0);
        for i in 0..count {
            let (same, more) = (le(pairs, 16 * i), le(pairs, 16 * i + 8));
            let wrong = |why: &str| refuse(OP_READ, format!("name {i} {why}"));
            if same > before.len() as u64 {
                return Err(wrong("shares more bytes than the name before has"));
            }
            if more == 0 {
                return Err(wrong(
                    "has no bytes of its own: it is empty, a repeat or out of order",
                ));
            }
            if more > (tail.len() - at) as u64 {
                return Err(wrong("runs past the end of the tail"));
            }
            let (same, more) = (same as usize, more as usize);
            if let Some(&was) = before.get(same) {
                if tail[at] == was {
                    return Err(wrong("shares more bytes with the name before than it says"));
                }
                if tail[at] < was {
                    return Err(wrong("is not after the name before"));
                }
            }
            before.truncate(same);
            before.extend_from_slice(&tail[at..at + more]);
            at += more;
            shared.push(same as u32);
            rest.push(more as u32);
        }
        if at != tail.len() {
            return Err(refuse(
                OP_READ,
                "the names do not use the whole of the tail",
            ));
        }
        drop(before);
        Ok(build(&shared, &rest, tail))
    }

    /// The child of `node` by the byte `b`.
    fn child(&self, node: u32, b: u8) -> Option<u32> {
        let (from, to) = (
            self.start[node as usize] as usize,
            self.start[node as usize + 1] as usize,
        );
        let found = self.label[from..to].binary_search(&b).ok()?;
        Some((from + found) as u32)
    }

    /// The bytes that lead from the root to `node`.
    fn path(&self, mut node: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        while node != 0 {
            bytes.push(self.label[node as usize]);
            node = self.parent[node as usize];
        }
        bytes.reverse();
        bytes
    }
}

fn past_most(operation: &'static str, limit: u32) -> Error {
    refuse(
        operation,
        format!("the limit {limit} is above the most nodes a table may hold, {MAX_NODES}"),
    )
}

fn too_many(operation: &'static str, nodes: usize, limit: u32) -> Error {
    refuse(
        operation,
        format!("the names need {nodes} nodes and the limit is {limit}"),
    )
}

/// The table of the names given in increasing order, each as how many bytes it shares with the
/// name before and how many more it has, those remaining bytes being `tail` in order. The nodes
/// are numbered breadth first, so the children of a node are neighbours in the order of their
/// bytes and every node comes after the shorter ones.
fn build(shared: &[u32], rest: &[u32], tail: &[u8]) -> Names {
    let nodes = tail.len() + 1;
    // First in the order of the names: node `v + 1` is led into by `tail[v]`.
    let mut above: Vec<u32> = Vec::with_capacity(nodes);
    let mut named: Vec<u32> = Vec::with_capacity(nodes);
    above.push(0);
    named.push(NONE);
    let mut path: Vec<u32> = vec![0];
    for (i, (&same, &more)) in shared.iter().zip(rest).enumerate() {
        path.truncate(same as usize + 1);
        for _ in 0..more {
            let node = above.len() as u32;
            above.push(path.last().copied().unwrap_or(0));
            named.push(NONE);
            path.push(node);
        }
        if let Some(last) = named.last_mut() {
            *last = i as u32;
        }
    }
    drop(path);
    // The children of each node, in that order: `kids[first[v + 1]..first[v + 2]]`.
    let mut first: Vec<u32> = vec![0; nodes + 2];
    for &up in &above[1..] {
        first[up as usize + 2] += 1;
    }
    for v in 2..nodes + 2 {
        first[v] += first[v - 1];
    }
    let mut kids: Vec<u32> = vec![0; nodes - 1];
    for v in (1..nodes).rev() {
        let end = &mut first[above[v] as usize + 2];
        *end -= 1;
        kids[*end as usize] = v as u32;
    }
    // Then breadth first. `order` is the earlier number of each node.
    let mut order: Vec<u32> = Vec::with_capacity(nodes);
    let mut start: Vec<u32> = Vec::with_capacity(nodes + 1);
    let mut label: Vec<u8> = Vec::with_capacity(nodes);
    let mut parent: Vec<u32> = Vec::with_capacity(nodes);
    let mut name_of: Vec<u32> = Vec::with_capacity(nodes);
    let mut node_of: Vec<u32> = vec![0; shared.len()];
    order.push(0);
    label.push(0);
    parent.push(0);
    name_of.push(NONE);
    let mut at = 0;
    while at < order.len() {
        let was = order[at] as usize;
        start.push(order.len() as u32);
        let to = first.get(was + 3).map_or(kids.len(), |&end| end as usize);
        for &kid in &kids[first[was + 2] as usize..to] {
            let name = named[kid as usize];
            if name != NONE {
                node_of[name as usize] = order.len() as u32;
            }
            order.push(kid);
            label.push(tail[kid as usize - 1]);
            parent.push(at as u32);
            name_of.push(name);
        }
        at += 1;
    }
    start.push(order.len() as u32);
    Names {
        start,
        label,
        parent,
        name_of,
        node_of,
    }
}

/// One occurrence of a name in a text: the offset of its first byte, the offset one past its
/// last byte, both counted in bytes from the start of the whole text, and the name's number.
///
/// # Example
///
/// ```
/// use fastwsp::ground::scan::Hit;
/// let hit = Hit::new(2, 4, 0);
/// assert_eq!((hit.start(), hit.end(), hit.pattern()), (2, 4, 0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hit {
    start: u64,
    end: u64,
    pattern: u32,
}

impl Hit {
    /// The hit of the name numbered `pattern` at the bytes `start..end`. Nothing is checked
    /// here: [`verify`] is what holds a hit against a text.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Hit;
    /// assert_eq!(Hit::new(0, 2, 7), Hit::new(0, 2, 7));
    /// ```
    pub fn new(start: u64, end: u64, pattern: u32) -> Hit {
        Hit {
            start,
            end,
            pattern,
        }
    }

    /// The offset of the first byte, from the start of the whole text.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Hit;
    /// assert_eq!(Hit::new(2, 4, 0).start(), 2);
    /// ```
    pub fn start(&self) -> u64 {
        self.start
    }

    /// The offset one past the last byte.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Hit;
    /// assert_eq!(Hit::new(2, 4, 0).end(), 4);
    /// ```
    pub fn end(&self) -> u64 {
        self.end
    }

    /// The name's number in the table.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::Hit;
    /// assert_eq!(Hit::new(2, 4, 3).pattern(), 3);
    /// ```
    pub fn pattern(&self) -> u32 {
        self.pattern
    }
}

/// The bytes of a list of hits: a text line `hits <count>`, padded with spaces so that the line
/// and its line feed fill a multiple of 8 bytes; then for each hit its start, its end and its
/// name's number, each a `u64`, little-endian.
///
/// # Example
///
/// ```
/// use fastwsp::ground::scan::{hits_bytes, Hit};
/// let bytes = hits_bytes(&[Hit::new(1, 4, 3)]);
/// assert_eq!(bytes.len(), 8 + 24);
/// assert!(bytes.starts_with(b"hits 1 \n"));
/// assert_eq!(bytes[8..16], 1u64.to_le_bytes());
/// ```
pub fn hits_bytes(hits: &[Hit]) -> Vec<u8> {
    let line = head(format!("hits {}", hits.len()));
    let mut out = Vec::with_capacity(line.len() + 24 * hits.len());
    out.extend_from_slice(line.as_bytes());
    for hit in hits {
        out.extend_from_slice(&hit.start.to_le_bytes());
        out.extend_from_slice(&hit.end.to_le_bytes());
        out.extend_from_slice(&u64::from(hit.pattern).to_le_bytes());
    }
    out
}

/// The SHA-256 of [`hits_bytes`], in lower-case hex.
///
/// # Example
///
/// ```
/// use fastwsp::ground::scan::{hits_digest, Hit};
/// assert_eq!(hits_digest(&[Hit::new(1, 4, 3)]).len(), 64);
/// assert_ne!(hits_digest(&[Hit::new(1, 4, 3)]), hits_digest(&[]));
/// ```
pub fn hits_digest(hits: &[Hit]) -> String {
    hex(&sha256(&hits_bytes(hits)))
}

/// A table of names made ready to be found in a text, with a boundary rule.
///
/// The rule is a class of byte values: an occurrence stands when the byte before it and the byte
/// after it are both outside the class, or the text ends there. With an empty class every
/// occurrence stands. Hits come in increasing order of their end and, where two end together, of
/// their start. The matcher holds the table and, beside it, 8 bytes a node and 4 a name.
///
/// # Example
///
/// ```
/// use fastwsp::ground::scan::{Hit, Matcher, Names};
/// let matcher = Matcher::new(Names::new(&["he", "she", "his", "hers"], 100)?, b"");
/// assert_eq!(
///     matcher.find(b"ushers", 10)?,
///     [Hit::new(1, 4, 3), Hit::new(2, 4, 0), Hit::new(2, 6, 1)]
/// );
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Matcher {
    names: Names,
    /// Byte value `v` is in the class iff bit `v mod 8` of byte `v div 8` is set.
    class: [u8; 32],
    /// Each node's longest proper suffix that is a node: the failure function.
    fail: Vec<u32>,
    /// Each node's longest proper suffix that is a name, or `NONE`: the output function as a
    /// linked list. Under a class, the longest that is a name and stands inside the node.
    inner: Vec<u32>,
    /// Each name's length.
    len_of: Vec<u32>,
    /// The most names that end at one node.
    most: u32,
    /// How many symbols back the rule may look: 0 with no class or no name.
    window: u32,
    /// The SHA-256 of the bytes.
    digest: [u8; 32],
}

impl Matcher {
    /// The matcher of `names` under the class `boundary`, whose bytes may come in any order and
    /// more than once.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Matcher, Names};
    /// let names = Names::new(&["he", "she"], 100)?;
    /// let matcher = Matcher::new(names.clone(), b"zaaz");
    /// assert_eq!(matcher.boundary(), b"az");
    /// assert_eq!(matcher, Matcher::new(names, b"az"));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(names: Names, boundary: &[u8]) -> Matcher {
        let mut class = [0u8; 32];
        for &b in boundary {
            class[usize::from(b / 8)] |= 1 << (b % 8);
        }
        let nodes = names.nodes();
        let mut fail = vec![0u32; nodes];
        let mut inner = vec![NONE; nodes];
        // The byte before each node's longest proper suffix in the node's own path: the last
        // byte where that suffix is the root. The suffix is the child of `fail[prev]` for some
        // `prev` on the parent's chain, and the byte before it is the byte before `fail[prev]`
        // in `prev`, which is `before[prev]`.
        let mut before = vec![0u8; nodes];
        for node in 1..nodes {
            let (above, b) = (names.parent[node], names.label[node]);
            let (mut suffix, mut byte) = (0, b);
            if above != 0 {
                let (mut prev, mut from) = (above, fail[above as usize]);
                loop {
                    if let Some(next) = names.child(from, b) {
                        (suffix, byte) = (next, before[prev as usize]);
                        break;
                    }
                    if from == 0 {
                        break;
                    }
                    (prev, from) = (from, fail[from as usize]);
                }
            }
            fail[node] = suffix;
            before[node] = byte;
            inner[node] = if names.name_of[suffix as usize] == NONE {
                inner[suffix as usize]
            } else {
                suffix
            };
        }
        // Every name's length, and how many names end where it ends, itself included. A name's
        // suffix is shorter, so its node comes first and its count is ready.
        let mut len_of = vec![0u32; names.len()];
        let mut ending = vec![0u32; names.len()];
        let mut depth = vec![0u32; 0];
        depth.reserve_exact(nodes);
        depth.push(0);
        let (mut most, mut longest) = (0, 0);
        for node in 1..nodes {
            let deep = depth[names.parent[node] as usize] + 1;
            depth.push(deep);
            let name = names.name_of[node];
            if name == NONE {
                continue;
            }
            let within = match inner[node] {
                NONE => 0,
                suffix => ending[names.name_of[suffix as usize] as usize],
            };
            len_of[name as usize] = deep;
            ending[name as usize] = within + 1;
            most = most.max(within + 1);
            longest = longest.max(deep);
        }
        drop((depth, ending));
        // Under a class, whether a name inside a node stands is the node's to say: the byte
        // before it is one of the node's own. So each link moves on to the longest proper suffix
        // that is a name and stands there, and a settled byte walks past no name it does not
        // give. Every suffix of a node is shallower, so its link has moved already. With no
        // class every name stands, and the links stay as they are.
        if !boundary.is_empty() {
            let outside = |b: u8| class[usize::from(b / 8)] & (1 << (b % 8)) == 0;
            for node in 1..nodes {
                let suffix = fail[node];
                inner[node] = if names.name_of[suffix as usize] != NONE && outside(before[node]) {
                    suffix
                } else {
                    inner[suffix as usize]
                };
            }
        }
        drop(before);
        let window = if boundary.is_empty() || names.is_empty() {
            0
        } else {
            longest + 1
        };
        let mut matcher = Matcher {
            names,
            class,
            fail,
            inner,
            len_of,
            most,
            window,
            digest: [0; 32],
        };
        // The digest of the bytes, the table's written once and hashed where they lie.
        let mut hasher = Sha256::new();
        hasher.update(MATCHER_HEAD);
        hasher.update(&matcher.class);
        hasher.update(&matcher.names.bytes());
        matcher.digest = hasher.finish();
        matcher
    }

    /// The table of names.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Matcher, Names};
    /// let names = Names::new(&["he", "she"], 100)?;
    /// assert_eq!(Matcher::new(names.clone(), b"").names(), &names);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn names(&self) -> &Names {
        &self.names
    }

    /// The class of the boundary rule: its bytes in increasing order, each once.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Matcher, Names};
    /// let matcher = Matcher::new(Names::new(&["he"], 100)?, &[255, 0, 255, 7]);
    /// assert_eq!(matcher.boundary(), [0, 7, 255]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn boundary(&self) -> Vec<u8> {
        (0..=u8::MAX).filter(|&b| self.inside(b)).collect()
    }

    /// The most hits one symbol can settle: the size of the largest set of names in which each
    /// is a suffix of the next, and 0 for the table of no names. A budget of at least this
    /// always lets [`Matcher::push`] read a byte.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Matcher, Names};
    /// assert_eq!(Matcher::new(Names::new(&["a", "aa", "aaa"], 100)?, b"").most_at_once(), 3);
    /// assert_eq!(Matcher::new(Names::new(&["he", "she", "his"], 100)?, b"").most_at_once(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn most_at_once(&self) -> u32 {
        self.most
    }

    /// The bytes: the line `matcher`, 8 bytes with its line feed; then the class as 32 bytes,
    /// byte value `v` being in it iff bit `v mod 8`, least significant first, of byte `v div 8`
    /// is set; then the bytes of the table, whole.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Matcher, Names};
    /// let names = Names::new(&["he", "she"], 100)?;
    /// let bytes = Matcher::new(names.clone(), b"a").bytes();
    /// assert!(bytes.starts_with(b"matcher\n"));
    /// assert_eq!(bytes[8 + 12], 2);
    /// assert_eq!(bytes[40..], names.bytes());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = self.names.bytes();
        out.splice(0..0, MATCHER_HEAD.iter().chain(&self.class).copied());
        out
    }

    /// The SHA-256 of the bytes, in lower-case hex. Every state names its matcher by it.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Matcher, Names};
    /// let matcher = Matcher::new(Names::new(&["he", "she", "his", "hers"], 100)?, b"");
    /// assert_eq!(
    ///     matcher.digest(),
    ///     "c8bb3664ff82fdd9a0d33fa6c214e79dabf822da444a92d62e836452e25687d4"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&self.digest)
    }

    /// The state before any byte is read: position 0.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Matcher, Names};
    /// let matcher = Matcher::new(Names::new(&["he"], 100)?, b"");
    /// assert_eq!(matcher.start().position(), 0);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn start(&self) -> ScanState {
        ScanState {
            matcher: self.digest,
            position: 0,
            node: 0,
            bits: vec![0; self.window as usize],
        }
    }

    /// Reads `chunk` as the next bytes of the text, and gives the hits it settles and how many
    /// of its bytes were read.
    ///
    /// With no class a hit is given when its last byte is read. With a class it is given when
    /// the byte after it is read, and [`Matcher::close`] gives those the end of the text
    /// settles. The hits one byte settles come together or not at all: before a byte that would
    /// make the list longer than `budget`, `push` stops, the state standing after exactly the
    /// bytes read, and the caller pushes the rest of the chunk again. No copy of the chunk is
    /// made, and the list holds 24 bytes a hit.
    ///
    /// The cost is fewer than two moves a byte, however many names there are. A byte that
    /// settles then takes one step for its node and one for each hit it gives, twice: once to
    /// count the hits against the budget and once to give them. A name inside the node whose
    /// byte before is inside the class is never walked: that byte is one of the node's own, and
    /// the links pass over the name. So a push of `n` bytes that gives `h` hits takes fewer than
    /// `2n` moves and at most `2(n + h)` steps, and where it stops before a byte, one count more
    /// of at most [`Matcher::most_at_once`] + 1 steps.
    ///
    /// Refused, the state unchanged: `OutsideDomain` for a state of another matcher; `Overflow`
    /// where the position would pass `u64::MAX`; `BudgetSpent` where the first byte of the chunk
    /// settles more hits than `budget`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Hit, Matcher, Names};
    /// let matcher = Matcher::new(Names::new(&["he", "she", "his", "hers"], 100)?, b"");
    /// let mut state = matcher.start();
    /// assert_eq!(matcher.push(&mut state, b"ush", 10)?, (vec![], 3));
    /// let (hits, read) = matcher.push(&mut state, b"ers", 10)?;
    /// assert_eq!(hits, [Hit::new(1, 4, 3), Hit::new(2, 4, 0), Hit::new(2, 6, 1)]);
    /// assert_eq!((read, state.position()), (3, 6));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn push(
        &self,
        state: &mut ScanState,
        chunk: &[u8],
        budget: u32,
    ) -> Result<(Vec<Hit>, usize), Error> {
        self.owns(state, OP_SCAN)?;
        let fits = u64::try_from(chunk.len())
            .ok()
            .and_then(|len| state.position.checked_add(len));
        if fits.is_none() {
            return Err(Error::Overflow { operation: OP_SCAN });
        }
        let most = budget as usize;
        let mut hits: Vec<Hit> = Vec::new();
        for (read, &b) in chunk.iter().enumerate() {
            let next = self.step(state.node, b);
            let inside = self.inside(b);
            // What this byte settles: with no class the names that end with it, and with a
            // class the names that ended before it, if it is outside the class.
            let (node, end, bits) = if self.window == 0 {
                (next, state.position + 1, None)
            } else {
                (state.node, state.position, Some(state.bits.as_slice()))
            };
            if self.window == 0 || !inside {
                let mut settled = 0usize;
                self.settle(node, end, bits, |_| settled += 1);
                if settled > most - hits.len().min(most) {
                    return match read {
                        0 => Err(Error::BudgetSpent { budget }),
                        _ => Ok((hits, read)),
                    };
                }
                if settled > hits.capacity() - hits.len() {
                    let room = hits.len().saturating_mul(2).max(hits.len() + settled);
                    hits.reserve_exact(room.min(most) - hits.len());
                }
                self.settle(node, end, bits, |hit| hits.push(hit));
            }
            if self.window != 0 {
                let slot = (state.position % u64::from(self.window)) as usize;
                state.bits[slot] = u8::from(inside);
            }
            state.node = next;
            state.position += 1;
        }
        Ok((hits, chunk.len()))
    }

    /// The hits that stand if the text ends where the state is. The state is not changed, so
    /// this may be asked at any time. With no class it gives nothing: every hit was given when
    /// its last byte was read. Refused with `OutsideDomain` for a state of another matcher.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Hit, Matcher, Names};
    /// let matcher = Matcher::new(Names::new(&["he", "she"], 100)?, b"abcdefghijklmnopqrstuvwxyz");
    /// let mut state = matcher.start();
    /// let (hits, _) = matcher.push(&mut state, b"he she ushers he", 10)?;
    /// assert_eq!(hits, [Hit::new(0, 2, 0), Hit::new(3, 6, 1)]);
    /// assert_eq!(matcher.close(&state)?, [Hit::new(14, 16, 0)]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn close(&self, state: &ScanState) -> Result<Vec<Hit>, Error> {
        self.owns(state, OP_SCAN)?;
        let mut hits = Vec::new();
        if self.window != 0 {
            self.settle(state.node, state.position, Some(&state.bits), |hit| {
                hits.push(hit);
            });
        }
        Ok(hits)
    }

    /// Every hit of the whole `text`, in order: one [`Matcher::push`] and one
    /// [`Matcher::close`]. Refused with `BudgetSpent` where the text holds more hits than
    /// `budget`; what was found is then not returned, and `push` is the way to keep it.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Hit, Matcher, Names};
    /// let matcher = Matcher::new(Names::new(&["a", "ab", "bab", "bc", "bca", "c", "caa"], 100)?, b"");
    /// let hits = matcher.find(b"abccab", 100)?;
    /// assert_eq!(hits.len(), 7);
    /// assert!(hits.contains(&Hit::new(2, 3, 5)) && hits.contains(&Hit::new(4, 5, 0)));
    /// assert!(matcher.find(b"abccab", 6).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn find(&self, text: &[u8], budget: u32) -> Result<Vec<Hit>, Error> {
        let mut state = self.start();
        let (mut hits, read) = self.push(&mut state, text, budget)?;
        let last = self.close(&state)?;
        if read < text.len() || last.len() > budget as usize - hits.len().min(budget as usize) {
            return Err(Error::BudgetSpent { budget });
        }
        hits.extend(last);
        Ok(hits)
    }

    /// The bytes of a state: the line `scan`, 8 bytes with its line feed; the raw SHA-256 of
    /// the matcher's bytes, 32 bytes; then three `u64`, little-endian: the position, the length
    /// of the suffix and the length of the window; then the suffix, the longest end of the text
    /// read so far that begins a name; then the window, a byte for each of the last symbols
    /// read, 1 where the symbol is in the class, oldest first, 0 where the text had not begun.
    /// The window is 0 bytes with no class or no name, and otherwise 1 more than the longest
    /// name. No node is numbered here. Refused with `OutsideDomain` for a state of another
    /// matcher.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Matcher, Names};
    /// let matcher = Matcher::new(Names::new(&["he", "she", "his", "hers"], 100)?, b"");
    /// let mut state = matcher.start();
    /// matcher.push(&mut state, b"ush", 10)?;
    /// let bytes = matcher.state_bytes(&state)?;
    /// assert_eq!(bytes.len(), 66);
    /// assert!(bytes.starts_with(b"scan   \n") && bytes.ends_with(b"sh"));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn state_bytes(&self, state: &ScanState) -> Result<Vec<u8>, Error> {
        self.owns(state, OP_SCAN)?;
        Ok(self.written(state))
    }

    /// The SHA-256 of [`Matcher::state_bytes`], in lower-case hex. Refused as it is.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Matcher, Names};
    /// let matcher = Matcher::new(Names::new(&["he", "she", "his", "hers"], 100)?, b"");
    /// let mut state = matcher.start();
    /// matcher.push(&mut state, b"ush", 10)?;
    /// assert_eq!(
    ///     matcher.state_digest(&state)?,
    ///     "a83d9d2f9a6b28e3a80f4ec0bdd4e2be86baf5ce9a1c4d36b164294af10b3dbb"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn state_digest(&self, state: &ScanState) -> Result<String, Error> {
        self.owns(state, OP_SCAN)?;
        Ok(hex(&sha256(&self.written(state))))
    }

    /// The state whose bytes these are. Refused with `OutsideDomain`: another head, another
    /// matcher's digest, another window, a wrong length, a suffix longer than the position or
    /// that begins no name, a window byte that is not 0 or 1 or is set before the start of the
    /// text, and a window that disagrees with the suffix about a byte they both hold. What is
    /// read, [`Matcher::state_bytes`] writes back byte for byte. The reader does not ask whether
    /// a scan could have reached the state: bytes that pass these checks and that no text gives
    /// are read, and a scan goes on from them as from any other state.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Hit, Matcher, Names};
    /// let matcher = Matcher::new(Names::new(&["he", "she", "his", "hers"], 100)?, b"");
    /// let mut state = matcher.start();
    /// matcher.push(&mut state, b"ush", 10)?;
    /// let mut handed = matcher.read_state(&matcher.state_bytes(&state)?)?;
    /// assert_eq!(handed, state);
    /// let (hits, _) = matcher.push(&mut handed, b"ers", 10)?;
    /// assert_eq!(hits.last(), Some(&Hit::new(2, 6, 1)));
    /// assert!(matcher.read_state(b"scan").is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read_state(&self, bytes: &[u8]) -> Result<ScanState, Error> {
        let no = |why: &str| refuse(OP_READ_STATE, why);
        if bytes.len() < 64 {
            return Err(no("fewer than the 64 bytes every state begins with"));
        }
        if bytes[..8] != STATE_HEAD[..] {
            return Err(no("the head is not the line `scan`"));
        }
        if bytes[8..40] != self.digest {
            return Err(no("the state is another matcher's"));
        }
        let (position, depth, window) = (le(bytes, 40), le(bytes, 48), le(bytes, 56));
        if window != u64::from(self.window) {
            return Err(no("the window is not this matcher's"));
        }
        if depth > position {
            return Err(no("the suffix is longer than the text read"));
        }
        let need = depth
            .checked_add(window)
            .and_then(|body| body.checked_add(64));
        if need != u64::try_from(bytes.len()).ok() {
            return Err(no("the length is not what the state says"));
        }
        let (suffix, bits) = bytes[64..].split_at(depth as usize);
        let node = suffix
            .iter()
            .try_fold(0, |node, &b| self.names.child(node, b))
            .ok_or_else(|| no("the suffix does not begin a name"))?;
        for (j, &bit) in bits.iter().enumerate() {
            // How many symbols back from the position this byte speaks of: the window to 1.
            let back = bits.len() - j;
            let wrong = if bit > 1 {
                Some("a window byte is neither 0 nor 1")
            } else if back as u64 > position && bit != 0 {
                Some("a window byte is set before the start of the text")
            } else if back <= suffix.len()
                && bit != u8::from(self.inside(suffix[suffix.len() - back]))
            {
                Some("the window and the suffix disagree about a byte")
            } else {
                None
            };
            if let Some(why) = wrong {
                return Err(no(why));
            }
        }
        let mut ring = vec![0u8; bits.len()];
        for (j, &bit) in bits.iter().enumerate() {
            ring[self.slot(position, j)] = bit;
        }
        Ok(ScanState {
            matcher: self.digest,
            position,
            node,
            bits: ring,
        })
    }

    /// Whether the byte is in the class.
    fn inside(&self, b: u8) -> bool {
        self.class[usize::from(b / 8)] & (1 << (b % 8)) != 0
    }

    /// Where the window keeps its `j`-th byte, oldest first, at `position`: the symbol at
    /// offset `p` is kept at `p mod window`.
    fn slot(&self, position: u64, j: usize) -> usize {
        let window = self.window as usize;
        ((position % window as u64) as usize + j) % window
    }

    /// The node after `b` is read at `node`: the longest suffix of what was read that is a node.
    fn step(&self, mut node: u32, b: u8) -> u32 {
        loop {
            if let Some(next) = self.names.child(node, b) {
                return next;
            }
            if node == 0 {
                return 0;
            }
            node = self.fail[node as usize];
        }
    }

    /// The names that end at `node`, the text read to `end`, longest first, each given to `put`
    /// if the byte before it is outside the class or it starts the text. `bits` is the window,
    /// or `None` with no class. The node's own name is tested against the window, its byte
    /// before lying outside the node; every name the links reach stands, so the walk takes one
    /// step a hit given and one more.
    fn settle(&self, node: u32, end: u64, bits: Option<&[u8]>, mut put: impl FnMut(Hit)) {
        let own = self.names.name_of[node as usize];
        if own != NONE {
            let start = end.saturating_sub(u64::from(self.len_of[own as usize]));
            let stands = match bits {
                Some(bits) if start > 0 => {
                    bits[((start - 1) % u64::from(self.window)) as usize] == 0
                }
                _ => true,
            };
            if stands {
                put(Hit {
                    start,
                    end,
                    pattern: own,
                });
            }
        }
        let mut at = self.inner[node as usize];
        while at != NONE {
            let pattern = self.names.name_of[at as usize];
            put(Hit {
                start: end.saturating_sub(u64::from(self.len_of[pattern as usize])),
                end,
                pattern,
            });
            at = self.inner[at as usize];
        }
    }

    fn owns(&self, state: &ScanState, operation: &'static str) -> Result<(), Error> {
        if state.matcher == self.digest {
            Ok(())
        } else {
            Err(refuse(operation, "the state is another matcher's"))
        }
    }

    fn written(&self, state: &ScanState) -> Vec<u8> {
        let suffix = self.names.path(state.node);
        let mut out = Vec::with_capacity(64 + suffix.len() + state.bits.len());
        out.extend_from_slice(STATE_HEAD);
        out.extend_from_slice(&state.matcher);
        out.extend_from_slice(&state.position.to_le_bytes());
        out.extend_from_slice(&(suffix.len() as u64).to_le_bytes());
        out.extend_from_slice(&u64::from(self.window).to_le_bytes());
        out.extend_from_slice(&suffix);
        out.extend((0..state.bits.len()).map(|j| state.bits[self.slot(state.position, j)]));
        out
    }
}

/// A scan in progress: which matcher it belongs to, how many symbols were read, where the
/// matcher stands, and the last few symbols' membership of the class. It holds 44 bytes and the
/// window, and no part of the text. [`Matcher::start`] makes one and [`Matcher::push`] advances
/// it.
///
/// # Example
///
/// ```
/// use fastwsp::ground::scan::{Matcher, Names};
/// let matcher = Matcher::new(Names::new(&["he"], 100)?, b"");
/// let mut state = matcher.start();
/// matcher.push(&mut state, b"the", 10)?;
/// assert_eq!(state.position(), 3);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanState {
    /// The SHA-256 of the matcher's bytes.
    matcher: [u8; 32],
    position: u64,
    node: u32,
    /// The symbol at offset `p` is kept at `p mod window`: 1 if it is in the class.
    bits: Vec<u8>,
}

impl ScanState {
    /// How many symbols were read so far.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::scan::{Matcher, Names};
    /// let matcher = Matcher::new(Names::new(&["he"], 100)?, b"");
    /// let mut state = matcher.start();
    /// matcher.push(&mut state, b"he", 10)?;
    /// matcher.push(&mut state, b"", 10)?;
    /// assert_eq!(state.position(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn position(&self) -> u64 {
        self.position
    }
}

/// The reasons `hits` is not exactly the standing occurrences of the names in `text` under the
/// class `boundary`, at most the first 8; empty when it is.
///
/// The check trusts no matcher: it reads the table only through [`Names::len`] and
/// [`Names::name`]. For each hit, in this order: that it names a name of the table and a span of
/// the text of that name's length; that the text there is the name; that both neighbours are
/// outside the class; that it comes strictly after the hit before, by its end and then its
/// start. Then it counts: a plain search, every name at every offset, must find exactly as many
/// standing occurrences as there are hits. True, distinct and as many as exist is all of them.
///
/// The cost is at most the length of the text times the bytes of all names, in comparisons. It
/// takes no budget and runs to its end. It holds a copy of the names and at most 8 reasons.
///
/// # Example
///
/// ```
/// use fastwsp::ground::scan::{verify, Hit, Matcher, Names};
/// let names = Names::new(&["he", "she", "his", "hers"], 100)?;
/// let hits = Matcher::new(names.clone(), b"").find(b"ushers", 10)?;
/// assert!(verify(&names, b"", b"ushers", &hits).is_empty());
/// assert!(!verify(&names, b"", b"ushers", &hits[1..]).is_empty());
/// assert!(!verify(&names, b"", b"ushers", &[Hit::new(0, 2, 0)]).is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify(names: &Names, boundary: &[u8], text: &[u8], hits: &[Hit]) -> Vec<String> {
    let mut class = [false; 256];
    for &b in boundary {
        class[usize::from(b)] = true;
    }
    let table: Vec<Vec<u8>> = (0..names.len())
        .filter_map(|number| names.name(u32::try_from(number).ok()?))
        .collect();
    let free = |at: Option<&u8>| at.is_none_or(|&b| !class[usize::from(b)]);
    let stands =
        |start: usize, end: usize| (start == 0 || free(text.get(start - 1))) && free(text.get(end));
    let mut reasons = Vec::new();
    let mut before: Option<(u64, u64)> = None;
    for (i, hit) in hits.iter().enumerate() {
        let (start, end) = (usize::try_from(hit.start), usize::try_from(hit.end));
        let name = usize::try_from(hit.pattern).ok().and_then(|n| table.get(n));
        let why = match (name, start, end) {
            (None, _, _) => Some("names no name of the table"),
            (Some(_), Ok(start), Ok(end)) if start >= end || end > text.len() => {
                Some("is not a span of the text")
            }
            (Some(name), Ok(start), Ok(end)) if end - start != name.len() => {
                Some("is not as long as its name")
            }
            (Some(name), Ok(start), Ok(end)) if text[start..end] != name[..] => {
                Some("is not its name in the text")
            }
            (Some(_), Ok(start), Ok(end)) if !stands(start, end) => {
                Some("has a neighbour inside the class")
            }
            (Some(_), Ok(_), Ok(_)) if before.is_some_and(|b| b >= (hit.end, hit.start)) => {
                Some("does not come after the hit before")
            }
            (Some(_), Ok(_), Ok(_)) => None,
            _ => Some("is not a span of the text"),
        };
        before = Some((hit.end, hit.start));
        if let Some(why) = why {
            reasons.push(format!(
                "hit {i} ({}, {}, {}) {why}",
                hit.start, hit.end, hit.pattern
            ));
            if reasons.len() == 8 {
                return reasons;
            }
        }
    }
    let mut found = 0usize;
    for name in &table {
        for (start, window) in text.windows(name.len()).enumerate() {
            if window == &name[..] && stands(start, start + name.len()) {
                found += 1;
            }
        }
    }
    if found != hits.len() {
        reasons.push(format!(
            "the text holds {found} standing occurrences and {} hits are given",
            hits.len()
        ));
    }
    reasons
}

#[cfg(test)]
mod tests {
    use super::*;

    const E1: [&str; 4] = ["he", "she", "his", "hers"];
    const E3: [&str; 7] = ["a", "ab", "bab", "bc", "bca", "c", "caa"];
    const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";

    fn table<N: AsRef<[u8]>>(names: &[N]) -> Names {
        Names::new(names, MAX_NODES).unwrap()
    }

    fn hits(list: &[(u64, u64, u32)]) -> Vec<Hit> {
        list.iter().map(|&(s, e, j)| Hit::new(s, e, j)).collect()
    }

    fn outside(e: Result<impl std::fmt::Debug, Error>, operation: &str) {
        match e {
            Err(Error::OutsideDomain { operation: op, .. }) => assert_eq!(op, operation),
            other => panic!("expected OutsideDomain from {operation}, got {other:?}"),
        }
    }

    /// Every standing occurrence by a plain search: each name at each offset, compared byte by
    /// byte, in the order of the end and then the start.
    fn plain(names: &Names, class: &[u8], text: &[u8]) -> Vec<Hit> {
        let mut found = Vec::new();
        for j in 0..names.len() as u32 {
            let name = names.name(j).unwrap();
            for s in 0..text.len() {
                let e = s + name.len();
                if e <= text.len()
                    && text[s..e] == name[..]
                    && (s == 0 || !class.contains(&text[s - 1]))
                    && (e == text.len() || !class.contains(&text[e]))
                {
                    found.push(Hit::new(s as u64, e as u64, j));
                }
            }
        }
        found.sort_by_key(|h| (h.end(), h.start()));
        found
    }

    /// Every string over `a` and `b` of the lengths `from..=to`.
    fn strings(from: usize, to: usize) -> Vec<Vec<u8>> {
        let mut all = Vec::new();
        for len in from..=to {
            for code in 0..1usize << len {
                all.push(
                    (0..len)
                        .map(|i| b"ab"[(code >> i) & 1])
                        .collect::<Vec<u8>>(),
                );
            }
        }
        all
    }

    /// Every set of at most three of the fourteen names of length 1 to 3 over two letters.
    fn sets() -> Vec<Vec<Vec<u8>>> {
        let pool = strings(1, 3);
        let mut all = vec![vec![]];
        for a in 0..pool.len() {
            all.push(vec![pool[a].clone()]);
            for b in a + 1..pool.len() {
                all.push(vec![pool[a].clone(), pool[b].clone()]);
                for c in b + 1..pool.len() {
                    all.push(vec![pool[a].clone(), pool[b].clone(), pool[c].clone()]);
                }
            }
        }
        all
    }

    #[test]
    fn e1_the_table_numbers_its_names_in_byte_order_whatever_order_they_came_in() {
        let t = table(&E1);
        assert_eq!((t.len(), t.nodes(), t.is_empty()), (4, 10, false));
        for (i, name) in ["he", "hers", "his", "she"].iter().enumerate() {
            assert_eq!(t.number(name.as_bytes()), Some(i as u32));
            assert_eq!(t.name(i as u32), Some(name.as_bytes().to_vec()));
        }
        assert_eq!(
            (t.number(b"h"), t.number(b""), t.number(b"hersx")),
            (None, None, None)
        );
        assert_eq!((t.name(4), t.name(u32::MAX)), (None, None));
        let bytes = t.bytes();
        assert_eq!(bytes.len(), 89);
        assert_eq!(&bytes[..16], b"names 4 9      \n");
        let pairs: Vec<u64> = (0..8).map(|i| le(&bytes, 16 + 8 * i)).collect();
        assert_eq!(pairs, [0, 2, 2, 2, 1, 2, 0, 3]);
        assert_eq!(&bytes[80..], b"hersisshe");
        assert_eq!(
            t.digest(),
            "0bfa3ff5fcc957afc742d40d11105cbe3fa5101592e116e90524272af5f44080"
        );
        assert_eq!(t, table(&["she", "hers", "he", "his"]));
        assert_eq!(Names::read(&bytes, 10).unwrap(), t);
    }

    #[test]
    fn the_table_of_no_names_is_one_node_and_sixteen_bytes() {
        let t = table::<&str>(&[]);
        assert_eq!((t.len(), t.nodes(), t.is_empty()), (0, 1, true));
        assert_eq!(t.bytes(), b"names 0 0      \n");
        assert_eq!(
            t.digest(),
            "18774fa27d426e5d407ce3468a3cf3229d43f0fc90a5e30ba440c6501eb9a5db"
        );
        assert_eq!(
            (t.number(b"a"), t.name(0), t.longest_prefix(b"a")),
            (None, None, None)
        );
        assert_eq!(Names::read(&t.bytes(), 1).unwrap(), t);
        let m = Matcher::new(t, LOWER);
        assert_eq!(
            (m.most_at_once(), m.find(b"anything", 0).unwrap()),
            (0, vec![])
        );
        assert_eq!(m.state_bytes(&m.start()).unwrap().len(), 64);
    }

    #[test]
    fn the_longest_prefix_is_the_longest_name_that_begins_the_text() {
        let t = table(&E1);
        assert_eq!(t.longest_prefix(b"hers and his"), Some(1));
        assert_eq!(t.longest_prefix(b"her"), Some(0));
        assert_eq!(t.longest_prefix(b"h"), None);
        assert_eq!(t.longest_prefix(b""), None);
        assert_eq!(t.longest_prefix(b"ushers"), None);
    }

    #[test]
    fn names_new_refuses_what_is_outside_its_domain() {
        outside(Names::new(&[""], 9), OP_NEW);
        outside(Names::new(&["a", "b", ""], 9), OP_NEW);
        outside(Names::new(&["a", "a"], 9), OP_NEW);
        outside(Names::new(&["a"], MAX_NODES + 1), OP_NEW);
        outside(Names::new(&["a"], u32::MAX), OP_NEW);
        outside(Names::new(&["ab"], 2), OP_NEW);
        outside(Names::new::<&str>(&[], 0), OP_NEW);
        assert_eq!(Names::new(&["ab"], 3).unwrap().nodes(), 3);
        assert_eq!(Names::new(&["a"], MAX_NODES).unwrap().len(), 1);
    }

    #[test]
    fn names_read_refuses_every_form_bytes_would_not_write() {
        let t = table(&E1);
        let good = t.bytes();
        outside(Names::read(&good, MAX_NODES + 1), OP_READ);
        outside(Names::read(&good, 9), OP_READ);
        assert!(Names::read(&good, 10).is_ok());
        outside(Names::read(b"", 10), OP_READ);
        outside(Names::read(b"names 0 0", 10), OP_READ);
        outside(Names::read(b"\xff\xfe\n", 10), OP_READ);
        outside(Names::read(b"names 0 0\n", 10), OP_READ);
        outside(Names::read(b"named 0 0      \n", 10), OP_READ);
        outside(Names::read(b"names 00 0     \n", 10), OP_READ);
        outside(Names::read(b"names 0        \n", 10), OP_READ);
        outside(Names::read(b"names 0 0              \n", 10), OP_READ);
        outside(Names::read(b"names 0 0      \n ", 10), OP_READ);
        outside(Names::read(&good[..88], 10), OP_READ);
        outside(
            Names::read(b"names 99999999999999999999 1  \n", 10),
            OP_READ,
        );
        outside(
            Names::read(b"names 18446744073709551615 9  \n", 10),
            OP_READ,
        );
        // One table written by hand, then each way of spoiling it.
        let write = |pairs: &[(u64, u64)], tail: &[u8]| {
            let mut b = head(format!("names {} {}", pairs.len(), tail.len())).into_bytes();
            for &(same, more) in pairs {
                b.extend_from_slice(&same.to_le_bytes());
                b.extend_from_slice(&more.to_le_bytes());
            }
            b.extend_from_slice(tail);
            b
        };
        assert_eq!(write(&[(0, 2), (2, 2), (1, 2), (0, 3)], b"hersisshe"), good);
        // The same four names with `hers` said to share one byte: not the whole shared beginning.
        outside(
            Names::read(&write(&[(0, 2), (1, 3), (1, 2), (0, 3)], b"heersisshe"), 99),
            OP_READ,
        );
        // More shared bytes than the name before has.
        outside(Names::read(&write(&[(1, 1)], b"a"), 99), OP_READ);
        outside(Names::read(&write(&[(0, 1), (2, 1)], b"ab"), 99), OP_READ);
        // No bytes of its own: an empty name, and a repeat.
        outside(Names::read(&write(&[(0, 0)], b""), 99), OP_READ);
        outside(Names::read(&write(&[(0, 1), (1, 0)], b"a"), 99), OP_READ);
        // The tail too short for the names, and not used up.
        outside(Names::read(&write(&[(0, 2)], b"a"), 99), OP_READ);
        outside(Names::read(&write(&[(0, 1)], b"ab"), 99), OP_READ);
        outside(Names::read(&write(&[(0, u64::MAX)], b"ab"), 99), OP_READ);
        outside(Names::read(&write(&[(u64::MAX, 1)], b"a"), 99), OP_READ);
        // Out of order: `b` then `a`.
        outside(Names::read(&write(&[(0, 1), (0, 1)], b"ba"), 99), OP_READ);
        assert_eq!(
            Names::read(&write(&[(0, 1), (0, 1)], b"ab"), 99).unwrap(),
            table(&["a", "b"])
        );
    }

    #[test]
    fn e2_a_name_inside_a_longer_one_is_given() {
        let m = Matcher::new(table(&E1), b"");
        assert_eq!(
            m.find(b"ushers", 3).unwrap(),
            hits(&[(1, 4, 3), (2, 4, 0), (2, 6, 1)])
        );
        assert_eq!(
            m.digest(),
            "c8bb3664ff82fdd9a0d33fa6c214e79dabf822da444a92d62e836452e25687d4"
        );
        assert_eq!(
            (m.most_at_once(), m.boundary(), m.names()),
            (2, vec![], &table(&E1))
        );
        let mut s = m.start();
        assert_eq!(m.push(&mut s, b"ush", 0).unwrap(), (vec![], 3));
        let bytes = m.state_bytes(&s).unwrap();
        assert_eq!((s.position(), bytes.len()), (3, 66));
        assert_eq!((le(&bytes, 40), le(&bytes, 48), le(&bytes, 56)), (3, 2, 0));
        assert_eq!(&bytes[64..], b"sh");
        assert_eq!(
            m.state_digest(&s).unwrap(),
            "a83d9d2f9a6b28e3a80f4ec0bdd4e2be86baf5ce9a1c4d36b164294af10b3dbb"
        );
        assert_eq!(m.close(&s).unwrap(), vec![]);
    }

    #[test]
    fn e3_the_failure_chain_gives_the_names_that_end_inside_longer_ones() {
        let t = table(&E3);
        assert_eq!(t.nodes(), 11);
        for (i, name) in E3.iter().enumerate() {
            assert_eq!(t.number(name.as_bytes()), Some(i as u32));
        }
        let m = Matcher::new(t.clone(), b"");
        let found = m.find(b"abccab", 7).unwrap();
        assert_eq!(
            found,
            hits(&[
                (0, 1, 0),
                (0, 2, 1),
                (1, 3, 3),
                (2, 3, 5),
                (3, 4, 5),
                (4, 5, 0),
                (4, 6, 1)
            ])
        );
        assert!(found.contains(&Hit::new(2, 3, 5)) && found.contains(&Hit::new(4, 5, 0)));
        assert_eq!(verify(&t, b"", b"abccab", &found), Vec::<String>::new());
    }

    #[test]
    fn e4_a_class_settles_a_hit_at_the_byte_after_it_or_at_the_close() {
        let t = table(&["he", "she"]);
        let m = Matcher::new(t.clone(), LOWER);
        let text = b"he she ushers he";
        let mut s = m.start();
        assert_eq!(
            m.push(&mut s, text, 9).unwrap(),
            (hits(&[(0, 2, 0), (3, 6, 1)]), 16)
        );
        assert_eq!(m.close(&s).unwrap(), hits(&[(14, 16, 0)]));
        assert_eq!(
            m.close(&s).unwrap(),
            hits(&[(14, 16, 0)]),
            "close changes nothing"
        );
        assert_eq!(
            m.digest(),
            "16eb1332d31ee3f511c776b0be2ada68a716c8ad708f39be075b88681c45414e"
        );
        let bytes = m.state_bytes(&s).unwrap();
        assert_eq!((s.position(), bytes.len(), le(&bytes, 56)), (16, 70, 4));
        assert_eq!(&bytes[64..], b"he\x01\x00\x01\x01");
        assert_eq!(
            m.state_digest(&s).unwrap(),
            "c3263d4ee3356ef1eaa749d8981a3906f9d1062ed11f1bfd9060f37ab74dc218"
        );
        assert_eq!(
            Matcher::new(t, b"").find(text, 6).unwrap(),
            hits(&[
                (0, 2, 0),
                (3, 6, 1),
                (4, 6, 0),
                (8, 11, 1),
                (9, 11, 0),
                (14, 16, 0)
            ])
        );
        assert_eq!(m.boundary(), LOWER);
    }

    #[test]
    fn e5_a_budget_stops_before_the_byte_that_would_pass_it_and_loses_nothing() {
        let m = Matcher::new(table(&["a", "aa", "aaa"]), b"");
        assert_eq!(m.most_at_once(), 3);
        let mut s = m.start();
        assert_eq!(m.push(&mut s, b"aaaa", 2).unwrap(), (hits(&[(0, 1, 0)]), 1));
        assert_eq!(
            m.push(&mut s, b"aaa", 2).unwrap(),
            (hits(&[(0, 2, 1), (1, 2, 0)]), 1)
        );
        let held = s.clone();
        assert_eq!(
            m.push(&mut s, b"aa", 2),
            Err(Error::BudgetSpent { budget: 2 })
        );
        assert_eq!(
            (s.position(), &s),
            (2, &held),
            "a refused push changes nothing"
        );
        assert_eq!(
            m.push(&mut s, b"aa", 3).unwrap(),
            (hits(&[(0, 3, 2), (1, 3, 1), (2, 3, 0)]), 1)
        );
        assert_eq!(
            m.push(&mut s, b"a", 3).unwrap(),
            (hits(&[(1, 4, 2), (2, 4, 1), (3, 4, 0)]), 1)
        );
        assert_eq!(m.find(b"aaaa", 8), Err(Error::BudgetSpent { budget: 8 }));
        assert_eq!(m.find(b"aaaa", 9).unwrap().len(), 9);
        assert_eq!(
            m.find(b"aaaa", u32::MAX).unwrap(),
            plain(m.names(), b"", b"aaaa")
        );
        assert_eq!(
            m.push(&mut m.start(), b"a", 0),
            Err(Error::BudgetSpent { budget: 0 })
        );
        assert_eq!(m.push(&mut m.start(), b"bbb", 0).unwrap(), (vec![], 3));
        // With a class the hits wait for the close, and the close is counted by `find`.
        let c = Matcher::new(table(&["a", "aa", "aaa"]), b"b");
        assert_eq!(c.find(b"aaa", 5), Err(Error::BudgetSpent { budget: 5 }));
        assert_eq!(c.find(b"aaa", 6).unwrap().len(), 6);
    }

    #[test]
    fn e6_the_extreme_bytes_are_bytes_like_any_other() {
        let t = table(&[&[0u8][..], &[0, 255], &[255]]);
        assert_eq!(
            t.digest(),
            "e556c49be0e7b2fa836126b9bef150b66e207a392bac7ad931ba84ee277b48dd"
        );
        assert_eq!(
            (t.number(&[0]), t.number(&[0, 255]), t.number(&[255])),
            (Some(0), Some(1), Some(2))
        );
        let m = Matcher::new(t, b"");
        assert_eq!(
            m.find(&[255, 0, 255], 9).unwrap(),
            hits(&[(0, 1, 2), (1, 2, 0), (1, 3, 1), (2, 3, 2)])
        );
        let all: Vec<u8> = (0..=255).rev().collect();
        assert_eq!(Matcher::new(table(&["a"]), &all).boundary().len(), 256);
        assert_eq!(
            Matcher::new(table(&["a"]), &all)
                .find(b"a", 1)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            Matcher::new(table(&["a"]), &all).find(b"aa", 9).unwrap(),
            vec![]
        );
    }

    #[test]
    fn e7_the_rule_reads_the_two_neighbours_and_nothing_else() {
        let m = Matcher::new(table(&["he", "she"]), b"x");
        assert_eq!(m.find(b"hex", 9).unwrap(), vec![]);
        assert_eq!(m.find(b"xhe", 9).unwrap(), vec![]);
        let mut s = m.start();
        assert_eq!(m.push(&mut s, b"she", 9).unwrap(), (vec![], 3));
        assert_eq!(m.close(&s).unwrap(), hits(&[(0, 3, 1), (1, 3, 0)]));
    }

    #[test]
    fn e8_the_extremes_of_position_and_budget_are_refused_or_answered() {
        let m = Matcher::new(table(&E1), b"");
        let mut s = m.start();
        assert_eq!(m.push(&mut s, b"", 0).unwrap(), (vec![], 0));
        assert_eq!((m.close(&s).unwrap(), s.position()), (vec![], 0));
        assert_eq!(m.find(b"", 0).unwrap(), vec![]);
        // A state at the last position: one more byte is refused, and none is not.
        let mut bytes = m.state_bytes(&s).unwrap();
        bytes[40..48].copy_from_slice(&u64::MAX.to_le_bytes());
        let mut last = m.read_state(&bytes).unwrap();
        assert_eq!(last.position(), u64::MAX);
        let held = last.clone();
        assert_eq!(
            m.push(&mut last, b"h", u32::MAX),
            Err(Error::Overflow { operation: OP_SCAN })
        );
        assert_eq!(last, held);
        assert_eq!(m.push(&mut last, b"", 0).unwrap(), (vec![], 0));
        let far = [Hit::new(u64::MAX, u64::MAX, u32::MAX)];
        assert_eq!(verify(m.names(), b"", b"he", &far).len(), 1);
        assert_eq!(verify(m.names(), b"", b"", &far).len(), 2);
        let wide = [Hit::new(u64::MAX - 2, u64::MAX, 0)];
        assert_eq!(verify(m.names(), b"", b"", &wide).len(), 2);
    }

    #[test]
    fn a_state_belongs_to_one_matcher() {
        let m = Matcher::new(table(&E1), b"");
        let other = Matcher::new(table(&["a"]), b"");
        let classed = Matcher::new(table(&E1), b"x");
        for stranger in [other.start(), classed.start()] {
            let mut s = stranger.clone();
            outside(m.push(&mut s, b"he", 9), OP_SCAN);
            assert_eq!(s, stranger);
            outside(m.close(&s), OP_SCAN);
            outside(m.state_bytes(&s), OP_SCAN);
            outside(m.state_digest(&s), OP_SCAN);
        }
        outside(
            m.read_state(&other.state_bytes(&other.start()).unwrap()),
            OP_READ_STATE,
        );
    }

    #[test]
    fn read_state_refuses_each_spoiled_form_and_reads_back_what_was_written() {
        let m = Matcher::new(table(&["he", "she"]), LOWER);
        let mut s = m.start();
        m.push(&mut s, b"a he", 9).unwrap();
        let good = m.state_bytes(&s).unwrap();
        assert_eq!(&good[64..], b"he\x01\x00\x01\x01");
        assert_eq!(m.read_state(&good).unwrap(), s);
        let spoil = |at: usize, to: u8| {
            let mut b = good.clone();
            b[at] = to;
            outside(m.read_state(&b), OP_READ_STATE);
        };
        outside(m.read_state(b""), OP_READ_STATE);
        outside(m.read_state(&good[..63]), OP_READ_STATE);
        outside(m.read_state(&good[..69]), OP_READ_STATE);
        outside(m.read_state(&[&good[..], b"\x00"].concat()), OP_READ_STATE);
        spoil(4, b'x'); // the head
        spoil(8, good[8] ^ 1); // the matcher's digest
        spoil(56, 5); // the window
        spoil(48, 5); // a suffix longer than the position
        spoil(48, 3); // a depth that moves the suffix: wrong length
        spoil(65, b'x'); // a suffix that begins no name
        spoil(66, 2); // a window byte that is neither 0 nor 1
        spoil(69, 0); // the window says `e` is outside the class
        spoil(68, 0); // and `h`
                      // A window byte set before the start of the text: position 2, suffix `he`.
        let mut early = m.start();
        m.push(&mut early, b"he", 9).unwrap();
        let mut b = m.state_bytes(&early).unwrap();
        assert_eq!(&b[64..], b"he\x00\x00\x01\x01");
        b[67] = 1;
        outside(m.read_state(&b), OP_READ_STATE);
        b[67] = 0;
        assert_eq!(m.read_state(&b).unwrap(), early);
        // A far position is a position like any other.
        let mut far = good.clone();
        far[47] = 1;
        assert_eq!(m.read_state(&far).unwrap().position(), 4 + (1 << 56));
        assert_eq!(m.state_bytes(&m.read_state(&far).unwrap()).unwrap(), far);
    }

    #[test]
    fn read_state_holds_its_refusals_and_does_not_ask_whether_a_scan_reaches_the_state() {
        // The one name `a` under the class of `a`. After one byte a scan stands at `a` with
        // that byte inside the class, or at the root with it outside: two states in all.
        let m = Matcher::new(table(&["a"]), b"a");
        let mut written = std::collections::BTreeSet::new();
        for b in 0..=u8::MAX {
            let mut s = m.start();
            m.push(&mut s, &[b], 9).unwrap();
            written.insert(m.state_bytes(&s).unwrap());
        }
        assert_eq!(written.len(), 2);
        // The root with that byte inside the class is neither, and it is read: what is read is
        // written back byte for byte, and a scan goes on from it.
        let mut root = m.start();
        m.push(&mut root, b"b", 9).unwrap();
        let mut forged = m.state_bytes(&root).unwrap();
        assert_eq!(&forged[64..], [0, 0]);
        forged[65] = 1;
        assert!(!written.contains(&forged));
        let mut s = m.read_state(&forged).unwrap();
        assert_eq!(m.state_bytes(&s).unwrap(), forged);
        assert!(m.close(&s).unwrap().is_empty());
        assert_eq!(m.push(&mut s, b"ab", 9).unwrap(), (vec![], 2));
        assert_eq!(s.position(), 3);
    }

    #[test]
    fn verify_refuses_every_spoiled_list_and_passes_the_true_one_however_it_is_asked() {
        let t = table(&["he", "she"]);
        let text = b"he she ushers he";
        let found = Matcher::new(t.clone(), LOWER).find(text, 9).unwrap();
        assert_eq!(found, hits(&[(0, 2, 0), (3, 6, 1), (14, 16, 0)]));
        assert_eq!(verify(&t, LOWER, text, &found), Vec::<String>::new());
        // The class in another order with a byte repeated, the names in another order.
        let mixed: Vec<u8> = LOWER.iter().rev().chain(b"aa").copied().collect();
        assert_eq!(
            verify(&table(&["she", "he"]), &mixed, text, &found),
            Vec::<String>::new()
        );
        let refused = |list: &[Hit]| assert!(!verify(&t, LOWER, text, list).is_empty(), "{list:?}");
        refused(&found[1..]);
        refused(&found[..2]);
        refused(&[found[0], found[0], found[1], found[2]]);
        refused(&[found[1], found[0], found[2]]);
        for i in 0..found.len() {
            let h = found[i];
            for forged in [
                Hit::new(h.start() + 1, h.end(), h.pattern()),
                Hit::new(h.start(), h.end() + 1, h.pattern()),
                Hit::new(h.start(), h.end(), h.pattern() ^ 1),
                Hit::new(h.start(), h.end(), 2),
                Hit::new(h.end(), h.start(), h.pattern()),
            ] {
                let mut list = found.clone();
                list[i] = forged;
                refused(&list);
            }
            // One byte of the text changed inside the hit.
            let mut other = text.to_vec();
            other[h.start() as usize] = b'z';
            assert!(!verify(&t, LOWER, &other, &found).is_empty());
        }
        // A true occurrence that does not stand is refused by the rule.
        refused(&[found[0], found[1], Hit::new(9, 11, 0), found[2]]);
        // At most eight reasons.
        let many = vec![Hit::new(0, 1, 9); 20];
        assert_eq!(verify(&t, LOWER, text, &many).len(), 8);
        assert_eq!(verify(&t, b"", b"", &[]), Vec::<String>::new());
    }

    #[test]
    fn the_bytes_of_a_list_of_hits_are_a_head_and_three_numbers_a_hit() {
        assert_eq!(hits_bytes(&[]), b"hits 0 \n");
        let list = hits(&[(1, 4, 3), (u64::MAX, 0, u32::MAX)]);
        let bytes = hits_bytes(&list);
        assert_eq!(&bytes[..8], b"hits 2 \n");
        assert_eq!(bytes.len(), 8 + 48);
        let read: Vec<u64> = (0..6).map(|i| le(&bytes, 8 + 8 * i)).collect();
        assert_eq!(read, [1, 4, 3, u64::MAX, 0, u64::from(u32::MAX)]);
        assert_eq!(hits_digest(&list), hex(&sha256(&bytes)));
        assert_ne!(hits_digest(&list), hits_digest(&list[..1]));
        assert_eq!(hits_bytes(&vec![Hit::new(0, 1, 0); 10]).len(), 8 + 240);
        let hundred = hits_bytes(&vec![Hit::new(0, 1, 0); 100]);
        assert_eq!(
            (&hundred[..16], hundred.len()),
            (&b"hits 100       \n"[..], 16 + 2400)
        );
    }

    #[test]
    fn every_small_table_keeps_the_laws_of_a_table() {
        let texts = strings(0, 7);
        for set in sets() {
            let t = table(&set);
            let mut sorted = set.clone();
            sorted.sort();
            let prefixes: std::collections::BTreeSet<&[u8]> = sorted
                .iter()
                .flat_map(|name| (1..=name.len()).map(|n| &name[..n]))
                .collect();
            assert_eq!((t.len(), t.nodes()), (sorted.len(), prefixes.len() + 1));
            for (i, name) in sorted.iter().enumerate() {
                assert_eq!(t.name(i as u32).as_ref(), Some(name));
                assert_eq!(t.number(name), Some(i as u32));
            }
            assert_eq!(t.name(sorted.len() as u32), None);
            let mut turned = set.clone();
            turned.reverse();
            assert_eq!(table(&turned).bytes(), t.bytes());
            assert_eq!(Names::read(&t.bytes(), t.nodes() as u32).unwrap(), t);
            assert!(Names::read(&t.bytes(), t.nodes() as u32 - 1).is_err());
            for text in &texts {
                assert_eq!(t.number(text).is_some(), sorted.contains(text));
                let longest = sorted
                    .iter()
                    .enumerate()
                    .filter(|(_, name)| text.starts_with(name))
                    .max_by_key(|(_, name)| name.len())
                    .map(|(i, _)| i as u32);
                assert_eq!(t.longest_prefix(text), longest);
            }
        }
    }

    #[test]
    fn every_small_scan_is_the_plain_search_however_it_is_cut() {
        let texts = strings(0, 6);
        for set in sets() {
            let t = table(&set);
            for class in [&b""[..], b"a", b"b", b"ab"] {
                let m = Matcher::new(t.clone(), class);
                let budget = m.most_at_once();
                let chains = (0..t.len() as u32)
                    .map(|j| {
                        let name = t.name(j).unwrap();
                        (1..=name.len())
                            .filter(|&n| t.number(&name[name.len() - n..]).is_some())
                            .count() as u32
                    })
                    .max()
                    .unwrap_or(0);
                assert_eq!(budget, chains);
                for text in &texts {
                    let want = plain(&t, class, text);
                    assert_eq!(m.find(text, u32::MAX).unwrap(), want);
                    assert_eq!(verify(&t, class, text, &want), Vec::<String>::new());
                    if let Some((_, short)) = want.split_last() {
                        assert!(!verify(&t, class, text, short).is_empty());
                        assert!(m.find(text, want.len() as u32 - 1).is_err());
                    }
                    let mut whole = m.start();
                    m.push(&mut whole, text, u32::MAX).unwrap();
                    let end = m.state_bytes(&whole).unwrap();
                    for cut in 0..=text.len() {
                        // Each chunk pushed under the least budget until it is read, the state
                        // handed over as bytes between the two.
                        let mut state = m.start();
                        let mut got = Vec::new();
                        for chunk in [&text[..cut], &text[cut..]] {
                            let mut from = 0;
                            while from < chunk.len() {
                                let (hits, read) =
                                    m.push(&mut state, &chunk[from..], budget).unwrap();
                                assert!(read > 0 && hits.len() <= budget as usize);
                                got.extend(hits);
                                from += read;
                            }
                            let handed = m.read_state(&m.state_bytes(&state).unwrap()).unwrap();
                            assert_eq!(handed, state);
                            state = handed;
                        }
                        assert_eq!(state.position(), text.len() as u64);
                        assert_eq!(m.state_bytes(&state).unwrap(), end);
                        got.extend(m.close(&state).unwrap());
                        assert_eq!(got, want, "{set:?} {class:?} {text:?} cut at {cut}");
                    }
                }
            }
        }
    }

    /// The names the links reach from `node`, after the node itself, and the names that stand
    /// inside it: each proper suffix of its path that is a name and whose byte before, one of
    /// the path's own, is outside the class. Both longest first.
    fn reached_and_standing(m: &Matcher, node: u32) -> (Vec<u32>, Vec<u32>) {
        let mut reached = Vec::new();
        let mut at = m.inner[node as usize];
        while at != NONE {
            reached.push(m.names.name_of[at as usize]);
            at = m.inner[at as usize];
        }
        let path = m.names.path(node);
        let standing = (1..path.len())
            .rev()
            .filter_map(|len| {
                let name = m.names.number(&path[path.len() - len..])?;
                (!m.inside(path[path.len() - len - 1])).then_some(name)
            })
            .collect();
        (reached, standing)
    }

    #[test]
    fn under_a_class_the_links_reach_exactly_the_names_that_stand_inside_a_node() {
        // Under the class of `a`, the names `xa`, `xaxa` and so on: inside each, the byte before
        // every shorter one is an `a`, so none stands there, and the links reach none of them.
        let repeats: Vec<Vec<u8>> = (1..=12).map(|j| b"xa".repeat(j)).collect();
        let mut tables = sets();
        tables.push(repeats.clone());
        tables.push(
            ["a", "aa", "aaa", "ba", "aba", "baba"]
                .map(|n| n.as_bytes().to_vec())
                .to_vec(),
        );
        tables.push(E1.map(|n| n.as_bytes().to_vec()).to_vec());
        tables.push(E3.map(|n| n.as_bytes().to_vec()).to_vec());
        let mut reached_in_all = 0;
        for set in &tables {
            let t = table(set);
            for class in [&b""[..], b"a", b"b", b"ab", b"x", b"s", b"ae", b"xa"] {
                let m = Matcher::new(t.clone(), class);
                for node in 0..t.nodes() as u32 {
                    let (reached, standing) = reached_and_standing(&m, node);
                    assert_eq!(reached, standing, "{set:?} {class:?} node {node}");
                    reached_in_all += reached.len();
                }
            }
        }
        assert!(reached_in_all > 1000, "{reached_in_all}");
        let m = Matcher::new(table(&repeats), b"a");
        assert!(m.inner.iter().all(|&link| link == NONE));
        assert_eq!(m.most_at_once(), 12);
    }

    // Aho & Corasick 1975, Fig. 1 (p. 334), for the keywords he, she, his and hers: each state
    // by the string that represents it (p. 337), in the order Algorithm 2 enters them (p. 336).
    const STATES: [&str; 10] = ["", "h", "he", "s", "sh", "she", "hi", "his", "her", "hers"];

    fn node_of(t: &Names, path: &str) -> u32 {
        path.bytes()
            .try_fold(0, |node, b| t.child(node, b))
            .expect("a state")
    }

    /// The string that represents the state a scan stands in: the suffix its bytes carry.
    fn standing_in(m: &Matcher, state: &ScanState) -> Vec<u8> {
        let bytes = m.state_bytes(state).unwrap();
        bytes[64..64 + le(&bytes, 48) as usize].to_vec()
    }

    #[test]
    fn aho_corasick_page_334_figure_1_the_goto_failure_and_output_functions() {
        let t = table(&E1);
        let m = Matcher::new(t.clone(), b"");
        // (a) The goto function: a node for each state, and an edge for each of the nine arrows;
        // from state 0 every other symbol leads back to 0.
        let arrows = [
            (0, b'h', 1),
            (1, b'e', 2),
            (0, b's', 3),
            (3, b'h', 4),
            (4, b'e', 5),
        ]
        .into_iter()
        .chain([(1, b'i', 6), (6, b's', 7), (2, b'r', 8), (8, b's', 9)]);
        let arrows: Vec<(usize, u8, usize)> = arrows.collect();
        assert_eq!(t.nodes(), STATES.len());
        for (s, state) in STATES.iter().enumerate() {
            for b in 0..=u8::MAX {
                let to = arrows.iter().find(|&&(from, on, _)| (from, on) == (s, b));
                let want = to.map(|&(_, _, to)| node_of(&t, STATES[to]));
                assert_eq!(t.child(node_of(&t, state), b), want, "g({s}, {b})");
            }
        }
        for b in (0..=u8::MAX).filter(|b| !b"hs".contains(b)) {
            assert_eq!(m.step(0, b), 0);
        }
        // (b) The failure function, f(1) to f(9).
        for (s, to) in [0, 0, 0, 1, 2, 0, 3, 0, 3].into_iter().enumerate() {
            let at = node_of(&t, STATES[s + 1]) as usize;
            assert_eq!(m.fail[at], node_of(&t, STATES[to]), "f({})", s + 1);
        }
        // (c) The output function: output(2) = {he}, output(5) = {she, he}, output(7) = {his}
        // and output(9) = {hers}, every other set empty; a state's own name, then its links.
        for (s, state) in STATES.iter().enumerate() {
            let mut out = Vec::new();
            m.settle(node_of(&t, state), state.len() as u64, None, |hit| {
                out.push(t.name(hit.pattern()).unwrap());
            });
            let want: &[&str] = match s {
                2 => &["he"],
                5 => &["she", "he"],
                7 => &["his"],
                9 => &["hers"],
                _ => &[],
            };
            let want: Vec<Vec<u8>> = want.iter().map(|n| n.as_bytes().to_vec()).collect();
            assert_eq!(out, want, "output({s})");
        }
    }

    #[test]
    fn aho_corasick_page_334_figure_2_and_page_339_figure_3_the_moves_on_ushers() {
        let m = Matcher::new(table(&E1), b"");
        // Fig. 2: the states after each symbol of "ushers", 0 0 3 4 5 8 9; from 5 on r the
        // machine fails to 2 and goes to 8. "she" and "he" are found at the end of position four.
        let mut state = m.start();
        let mut moves = vec![standing_in(&m, &state)];
        let mut found = Vec::new();
        for &b in b"ushers" {
            found.extend(m.push(&mut state, &[b], 2).unwrap().0);
            moves.push(standing_in(&m, &state));
        }
        let want = [0, 0, 3, 4, 5, 8, 9].map(|s| STATES[s].as_bytes().to_vec());
        assert_eq!(moves, want);
        assert_eq!(found, hits(&[(1, 4, 3), (2, 4, 0), (2, 6, 1)]));
        // Fig. 3: the next move of each state on each symbol, the dot standing for every symbol
        // not named above it. With the failure function the machine reaches the same states.
        type Moves = (&'static [usize], &'static [(u8, usize)]);
        let next: [Moves; 7] = [
            (&[0], &[(b'h', 1), (b's', 3)]),
            (&[1], &[(b'e', 2), (b'i', 6), (b'h', 1), (b's', 3)]),
            (&[9, 7, 3], &[(b'h', 4), (b's', 3)]),
            (&[5, 2], &[(b'r', 8), (b'h', 1), (b's', 3)]),
            (&[6], &[(b's', 7), (b'h', 1)]),
            (&[4], &[(b'e', 5), (b'i', 6), (b'h', 1), (b's', 3)]),
            (&[8], &[(b's', 9), (b'h', 1)]),
        ];
        let mut cells = 0;
        for (states, moves) in next {
            for &s in states {
                for b in 0..=u8::MAX {
                    let mut state = m.start();
                    m.push(&mut state, STATES[s].as_bytes(), u32::MAX).unwrap();
                    m.push(&mut state, &[b], u32::MAX).unwrap();
                    let to = moves
                        .iter()
                        .find(|&&(on, _)| on == b)
                        .map_or(0, |&(_, to)| to);
                    assert_eq!(
                        standing_in(&m, &state),
                        STATES[to].as_bytes(),
                        "δ({s}, {b})"
                    );
                    cells += 1;
                }
            }
        }
        assert_eq!(cells, 10 * 256);
    }

    #[test]
    fn fredkin_page_490_figure_1_nine_words_in_seventeen_registers() {
        // Fredkin 1960, Fig. 1 (p. 490): DAB, BAD, BADE, BE, BED, BEAD, CAB, CAD and A, stored in
        // the portal register and sixteen more: a node for each register.
        let words = ["DAB", "BAD", "BADE", "BE", "BED", "BEAD", "CAB", "CAD", "A"];
        let t = table(&words);
        assert_eq!((t.len(), t.nodes()), (9, 17));
        let mut sorted = words;
        sorted.sort_unstable();
        for (i, word) in sorted.iter().enumerate() {
            assert_eq!(t.number(word.as_bytes()), Some(i as u32));
        }
        // The portal register uses its cells A, B, C and D.
        let portal: Vec<u8> = (0..=u8::MAX).filter(|&b| t.child(0, b).is_some()).collect();
        assert_eq!(portal, b"ABCD");
        // Reading follows the path (p. 491): "DE... and A..., for example, do not have paths in
        // Fig. 1", and a path that ends at no word is no member.
        let d = t.child(0, b'D').unwrap();
        assert_eq!(t.child(d, b'E'), None);
        let a = t.child(0, b'A').unwrap();
        assert!((0..=u8::MAX).all(|b| t.child(a, b).is_none()));
        for other in [
            "B", "BA", "BEA", "C", "CA", "D", "DA", "DE", "AB", "BEDS", "E",
        ] {
            assert_eq!(t.number(other.as_bytes()), None, "{other}");
        }
        assert_eq!(t.longest_prefix(b"BEADS"), t.number(b"BEAD"));
    }
}
