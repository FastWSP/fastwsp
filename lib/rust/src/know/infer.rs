//! `infer`: what follows from if-then rules over atoms.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - INFER-HORN what follows from if-then rules over atoms: the least model, each atom with its stage and the rule that gave it: [`HornRules`], [`HornClosure`], [`horn_closure`], [`horn_check`], implemented
//!
//! **Rules over numbered atoms.** The atoms are the whole numbers `0..atoms`. A rule is a pair
//! `(body, head)`: if every atom of the body follows, the head follows. A fact is a rule with an
//! empty body. A caller keeps its own map from names to numbers.
//!
//! **What follows.** A set of atoms is closed when every rule whose body lies inside it has its
//! head inside it. The set of all atoms is closed and an intersection of closed sets is closed,
//! so there is a least closed set: the atoms that follow. It is reached in rounds: round 1 holds
//! the facts, and round `n` adds every head whose body lies inside the rounds before it. The
//! stage of an atom is the least round that holds it, and its reason is the least rule, in the
//! canonical order, whose head it is and whose body atoms all have smaller stages.
//!
//! **The result is its own certificate.** A [`HornClosure`] names a derivation for every atom
//! that follows, and the set of the atoms that follow is closed, which is why no other atom
//! follows. [`horn_check`] reads the rules and a closure, never calls [`horn_closure`], and
//! accepts exactly one closure for a set of rules: the one [`horn_closure`] gives.
//!
//! **The method and its credit.** This is unit propagation over Horn clauses, kept to rules with
//! a head and run a round at a time, bottom-up. The record of it read here is the Wikipedia
//! article "Horn-satisfiability" (as edited 20 May 2026), which is not its origin; for the
//! linear bound that article cites Dowling & Gallier (1984), which has not been read here. The
//! stages, the least rule an atom and the check are this module's.

use crate::ground::text::{hex, Sha256};
use crate::Error;

/// The most atoms: `2^22`.
const ATOMS_MAX: u32 = 1 << 22;
/// The most occurrences, one a rule and one a body atom: `2^24`.
const OCCURRENCES_MAX: usize = 1 << 24;
/// The reason of an atom that does not follow, in the bytes.
const NO_REASON: u32 = u32::MAX;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// A count as a `u32`; every count here was refused past `2^24`.
fn small(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The header line `word n n …`, padded with spaces so that the line and its line feed fill a
/// multiple of 8 bytes.
fn header(word: &str, numbers: &[u64]) -> String {
    let mut head = String::from(word);
    for n in numbers {
        head.push(' ');
        head.push_str(&n.to_string());
    }
    while (head.len() + 1) % 8 != 0 {
        head.push(' ');
    }
    head.push('\n');
    head
}

/// The numbers of a header exactly as [`header`] writes it, and the header's length.
fn read_header<const N: usize>(
    operation: &'static str,
    word: &str,
    bytes: &[u8],
) -> Result<([u64; N], usize), Error> {
    let unread = || {
        refuse(
            operation,
            format!("the bytes do not begin with the header `{word}` and its {N} numbers"),
        )
    };
    let lf = bytes
        .iter()
        .take(64)
        .position(|&b| b == b'\n')
        .ok_or_else(unread)?;
    let head = std::str::from_utf8(&bytes[..lf]).map_err(|_| unread())?;
    let mut words = head.trim_end_matches(' ').split(' ');
    if words.next() != Some(word) {
        return Err(unread());
    }
    let mut numbers = [0u64; N];
    for slot in &mut numbers {
        let w = words.next().ok_or_else(unread)?;
        if w.is_empty()
            || !w.bytes().all(|b| b.is_ascii_digit())
            || (w.len() > 1 && w.starts_with('0'))
        {
            return Err(unread());
        }
        *slot = w.parse().map_err(|_| unread())?;
    }
    let written = header(word, &numbers);
    if words.next().is_some() || !bytes.starts_with(written.as_bytes()) {
        return Err(unread());
    }
    Ok((numbers, written.len()))
}

/// Four bytes at `at`, little-endian, as a `u32`.
fn word_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// If-then rules over numbered atoms, in one canonical form: each body ascending without
/// repeats, the rules ascending by `(head, body)` without repeats. A rule's index is its place
/// in that order.
///
/// # Example
///
/// ```
/// use fastwsp::know::infer::HornRules;
/// let rules = HornRules::new(4, &[(vec![1], 2), (vec![], 0), (vec![0], 1)])?;
/// assert_eq!(rules.len(), 3);
/// assert_eq!(rules.rule(2), Some((&[1u32][..], 2)));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HornRules {
    atoms: u32,
    heads: Vec<u32>,
    starts: Vec<u32>,
    bodies: Vec<u32>,
}

impl HornRules {
    /// The rules over the atoms `0..atoms`, each a pair `(body, head)`, in canonical form.
    /// Refused with `OutsideDomain`: more than `2^22` atoms; more than `2^24` occurrences,
    /// counted as handed in, one a rule and one a body atom; a head or a body atom that is not
    /// below `atoms`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::HornRules;
    /// let a = HornRules::new(2, &[(vec![0, 0], 1), (vec![], 0), (vec![0], 1)])?;
    /// let b = HornRules::new(2, &[(vec![], 0), (vec![0], 1)])?;
    /// assert_eq!(a, b);
    /// assert!(HornRules::new(2, &[(vec![], 2)]).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(atoms: u32, rules: &[(Vec<u32>, u32)]) -> Result<HornRules, Error> {
        const OP: &str = "infer::HornRules::new";
        if atoms > ATOMS_MAX {
            return Err(refuse(OP, format!("{atoms} atoms, more than 2^22")));
        }
        let mut occurrences = 0usize;
        for (body, _) in rules {
            occurrences = occurrences.saturating_add(1).saturating_add(body.len());
            if occurrences > OCCURRENCES_MAX {
                return Err(refuse(
                    OP,
                    "more than 2^24 occurrences, one a rule and one a body atom",
                ));
            }
        }
        let mut heads: Vec<u32> = Vec::with_capacity(rules.len());
        let mut starts: Vec<u32> = Vec::with_capacity(rules.len() + 1);
        let mut bodies: Vec<u32> = Vec::with_capacity(occurrences - rules.len());
        starts.push(0);
        for (index, (body, head)) in rules.iter().enumerate() {
            if *head >= atoms {
                return Err(refuse(
                    OP,
                    format!("rule {index}: the head {head} is not below the {atoms} atoms"),
                ));
            }
            if let Some(a) = body.iter().find(|&&a| a >= atoms) {
                return Err(refuse(
                    OP,
                    format!("rule {index}: the body atom {a} is not below the {atoms} atoms"),
                ));
            }
            let from = bodies.len();
            bodies.extend_from_slice(body);
            bodies[from..].sort_unstable();
            let mut kept = from;
            for i in from..bodies.len() {
                if kept == from || bodies[i] != bodies[kept - 1] {
                    bodies[kept] = bodies[i];
                    kept += 1;
                }
            }
            bodies.truncate(kept);
            heads.push(*head);
            starts.push(small(kept));
        }
        let body = |r: u32| &bodies[starts[r as usize] as usize..starts[r as usize + 1] as usize];
        let mut order: Vec<u32> = (0..small(rules.len())).collect();
        order.sort_unstable_by(|&a, &b| {
            heads[a as usize]
                .cmp(&heads[b as usize])
                .then_with(|| body(a).cmp(body(b)))
        });
        order.dedup_by(|a, b| heads[*a as usize] == heads[*b as usize] && body(*a) == body(*b));
        let kept: usize = order.iter().map(|&r| body(r).len()).sum();
        let mut out = HornRules {
            atoms,
            heads: Vec::with_capacity(order.len()),
            starts: Vec::with_capacity(order.len() + 1),
            bodies: Vec::with_capacity(kept),
        };
        out.starts.push(0);
        for &r in &order {
            out.heads.push(heads[r as usize]);
            out.bodies.extend_from_slice(body(r));
            out.starts.push(small(out.bodies.len()));
        }
        Ok(out)
    }

    /// The number of atoms the rules speak of.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::HornRules;
    /// assert_eq!(HornRules::new(4, &[])?.atoms(), 4);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn atoms(&self) -> u32 {
        self.atoms
    }

    /// The number of rules in canonical form.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::HornRules;
    /// assert_eq!(HornRules::new(1, &[(vec![], 0), (vec![], 0)])?.len(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn len(&self) -> usize {
        self.heads.len()
    }

    /// Whether there is no rule.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::HornRules;
    /// assert!(HornRules::new(3, &[])?.is_empty());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn is_empty(&self) -> bool {
        self.heads.is_empty()
    }

    /// Rule `index` as `(body, head)`, the body ascending; `None` past the end.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::HornRules;
    /// let rules = HornRules::new(3, &[(vec![1, 0], 2)])?;
    /// assert_eq!(rules.rule(0), Some((&[0u32, 1][..], 2)));
    /// assert_eq!(rules.rule(1), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn rule(&self, index: usize) -> Option<(&[u32], u32)> {
        let head = *self.heads.get(index)?;
        let (from, to) = (self.starts[index] as usize, self.starts[index + 1] as usize);
        Some((&self.bodies[from..to], head))
    }

    /// The bytes: a text line `horn-rules <atoms> <rules> <body atoms>`, padded with spaces so
    /// that the line and its line feed fill a multiple of 8 bytes; then for each rule its head,
    /// the length of its body and its body atoms, each a `u32`, little-endian.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::HornRules;
    /// let rules = HornRules::new(1, &[(vec![], 0)])?;
    /// assert_eq!(rules.bytes(), b"horn-rules 1 1 0       \n\0\0\0\0\0\0\0\0");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(40 + 8 * self.heads.len() + 4 * self.bodies.len());
        self.write(&mut |b| out.extend_from_slice(b));
        out
    }

    /// The bytes, a piece at a time, so a digest hashes them as they are written.
    fn write(&self, put: &mut impl FnMut(&[u8])) {
        let counts = [
            u64::from(self.atoms),
            self.heads.len() as u64,
            self.bodies.len() as u64,
        ];
        put(header("horn-rules", &counts).as_bytes());
        for (r, head) in self.heads.iter().enumerate() {
            let body = &self.bodies[self.starts[r] as usize..self.starts[r + 1] as usize];
            put(&head.to_le_bytes());
            put(&small(body.len()).to_le_bytes());
            for a in body {
                put(&a.to_le_bytes());
            }
        }
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::HornRules;
    /// let rules = HornRules::new(0, &[])?;
    /// assert_eq!(rules.digest(), "40e30eb2177886d3b1f86fb8f358bddd84119540bd5e89d87416de6580e9ec25");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        self.write(&mut |b| hasher.update(b));
        hex(&hasher.finish())
    }

    /// The rules whose bytes these are. Refused with `OutsideDomain`: bytes that are not exactly
    /// as [`HornRules::bytes`] writes them, which is a header in another form, a count past the
    /// sizes [`HornRules::new`] refuses, a length that is not the header's, an atom that is not
    /// below the header's, a body that is not strictly ascending, and rules that are not
    /// strictly ascending.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::HornRules;
    /// let rules = HornRules::new(4, &[(vec![], 0), (vec![0], 1), (vec![1], 2)])?;
    /// assert_eq!(HornRules::read(&rules.bytes())?, rules);
    /// assert!(HornRules::read(b"").is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8]) -> Result<HornRules, Error> {
        const OP: &str = "infer::HornRules::read";
        let ([atoms, rules, body_atoms], start) = read_header::<3>(OP, "horn-rules", bytes)?;
        if atoms > u64::from(ATOMS_MAX) {
            return Err(refuse(OP, format!("{atoms} atoms, more than 2^22")));
        }
        if rules.saturating_add(body_atoms) > OCCURRENCES_MAX as u64 {
            return Err(refuse(OP, "more than 2^24 occurrences"));
        }
        let (atoms, rules, body_atoms) =
            (small(atoms as usize), rules as usize, body_atoms as usize);
        let need = start + 8 * rules + 4 * body_atoms;
        if bytes.len() != need {
            return Err(refuse(
                OP,
                format!("{} bytes where the header says {need}", bytes.len()),
            ));
        }
        let mut out = HornRules {
            atoms,
            heads: Vec::with_capacity(rules),
            starts: Vec::with_capacity(rules + 1),
            bodies: Vec::with_capacity(body_atoms),
        };
        out.starts.push(0);
        let mut at = start;
        for r in 0..rules {
            let (head, len) = (word_at(bytes, at), word_at(bytes, at + 4) as usize);
            at += 8;
            if head >= atoms {
                return Err(refuse(
                    OP,
                    format!("rule {r}: the head {head} is not below the {atoms} atoms"),
                ));
            }
            if len > body_atoms - out.bodies.len() {
                return Err(refuse(
                    OP,
                    format!("rule {r}: the body lengths pass the header's {body_atoms}"),
                ));
            }
            for i in 0..len {
                let a = word_at(bytes, at + 4 * i);
                if a >= atoms {
                    return Err(refuse(
                        OP,
                        format!("rule {r}: the body atom {a} is not below the {atoms} atoms"),
                    ));
                }
                if i > 0 && out.bodies.last().is_some_and(|&b| b >= a) {
                    return Err(refuse(
                        OP,
                        format!("rule {r}: its body is not strictly ascending"),
                    ));
                }
                out.bodies.push(a);
            }
            at += 4 * len;
            out.heads.push(head);
            out.starts.push(small(out.bodies.len()));
            if r > 0 && out.rule(r - 1).map(|(b, h)| (h, b)) >= out.rule(r).map(|(b, h)| (h, b)) {
                return Err(refuse(
                    OP,
                    format!("rule {r}: the rules are not strictly ascending"),
                ));
            }
        }
        if out.bodies.len() != body_atoms {
            return Err(refuse(
                OP,
                format!("the body lengths do not sum to the header's {body_atoms}"),
            ));
        }
        Ok(out)
    }
}

/// What follows from a set of rules: for every atom its stage, the least round in which it
/// follows (0 where it does not), and its reason, the index of the rule that gave it there.
/// A closure made by [`horn_closure`] is a result; one read from bytes is a claim about some
/// rules, which only [`horn_check`] ties to them.
///
/// # Example
///
/// ```
/// use fastwsp::know::infer::{horn_closure, HornRules};
/// let rules = HornRules::new(4, &[(vec![], 0), (vec![0], 1), (vec![1], 2)])?;
/// let closure = horn_closure(&rules);
/// assert_eq!(closure.derived(), [0, 1, 2]);
/// assert_eq!(closure.stage(2)?, 3);
/// assert!(!closure.follows(3)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HornClosure {
    stages: Vec<u32>,
    reasons: Vec<u32>,
    count: u32,
}

impl HornClosure {
    /// The number of atoms the closure speaks of.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::{horn_closure, HornRules};
    /// assert_eq!(horn_closure(&HornRules::new(3, &[])?).atoms(), 3);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn atoms(&self) -> u32 {
        small(self.stages.len())
    }

    /// How many atoms follow.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::{horn_closure, HornRules};
    /// let rules = HornRules::new(3, &[(vec![], 1)])?;
    /// assert_eq!(horn_closure(&rules).count(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn count(&self) -> u32 {
        self.count
    }

    /// The stage of `atom`, or the refusal of an atom that is not below [`HornClosure::atoms`].
    fn stage_of(&self, operation: &'static str, atom: u32) -> Result<u32, Error> {
        self.stages.get(atom as usize).copied().ok_or_else(|| {
            refuse(
                operation,
                format!("atom {atom} is not below the {} atoms", self.stages.len()),
            )
        })
    }

    /// Whether `atom` follows. Refused with `OutsideDomain`: an atom that is not below
    /// [`HornClosure::atoms`].
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::{horn_closure, HornRules};
    /// let closure = horn_closure(&HornRules::new(2, &[(vec![], 1)])?);
    /// assert!(closure.follows(1)?);
    /// assert!(!closure.follows(0)?);
    /// assert!(closure.follows(2).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn follows(&self, atom: u32) -> Result<bool, Error> {
        Ok(self.stage_of("infer::HornClosure::follows", atom)? != 0)
    }

    /// The least round in which `atom` follows, from 1; 0 where it does not follow. Refused
    /// with `OutsideDomain`: an atom that is not below [`HornClosure::atoms`].
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::{horn_closure, HornRules};
    /// let closure = horn_closure(&HornRules::new(3, &[(vec![], 0), (vec![0], 1)])?);
    /// assert_eq!((closure.stage(0)?, closure.stage(1)?, closure.stage(2)?), (1, 2, 0));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn stage(&self, atom: u32) -> Result<u32, Error> {
        self.stage_of("infer::HornClosure::stage", atom)
    }

    /// The index of the rule that gave `atom` at its stage, the least such rule; `None` where
    /// the atom does not follow. Refused with `OutsideDomain`: an atom that is not below
    /// [`HornClosure::atoms`].
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::{horn_closure, HornRules};
    /// let closure = horn_closure(&HornRules::new(3, &[(vec![], 0), (vec![0], 1)])?);
    /// assert_eq!(closure.reason(1)?, Some(1));
    /// assert_eq!(closure.reason(2)?, None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn reason(&self, atom: u32) -> Result<Option<u32>, Error> {
        let stage = self.stage_of("infer::HornClosure::reason", atom)?;
        Ok((stage != 0).then(|| self.reasons[atom as usize]))
    }

    /// The atoms that follow, ascending.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::{horn_closure, HornRules};
    /// let closure = horn_closure(&HornRules::new(3, &[(vec![], 2), (vec![2], 0)])?);
    /// assert_eq!(closure.derived(), [0, 2]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn derived(&self) -> Vec<u32> {
        let mut out = Vec::with_capacity(self.count as usize);
        out.extend((0..self.atoms()).filter(|&a| self.stages[a as usize] != 0));
        out
    }

    /// The derivation of `atom` under `rules`: the reasons of the atom and of every atom reached
    /// from it through the bodies of reasons, one rule an atom, ordered by the stage of the head
    /// and then by the head, so that every body atom of an entry is the head of an earlier entry
    /// and the last entry is the atom's own reason. Empty where the atom does not follow.
    /// Refused with `OutsideDomain`: an atom that is not below [`HornClosure::atoms`]; rules
    /// over another number of atoms; and, on the way from the atom, a reason that is no rule of
    /// `rules`, whose head is not its atom, or with a body atom whose stage is 0 or is not below
    /// its head's. So it ends on any closure, also on one that [`horn_check`] refuses.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::{horn_closure, HornRules};
    /// let rules = HornRules::new(4, &[(vec![], 0), (vec![0], 1), (vec![1], 2)])?;
    /// let closure = horn_closure(&rules);
    /// assert_eq!(closure.derivation(&rules, 2)?, [0, 1, 2]);
    /// assert!(closure.derivation(&rules, 3)?.is_empty());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn derivation(&self, rules: &HornRules, atom: u32) -> Result<Vec<u32>, Error> {
        const OP: &str = "infer::HornClosure::derivation";
        if rules.atoms() != self.atoms() {
            return Err(refuse(
                OP,
                format!(
                    "the closure is over {} atoms and the rules over {}",
                    self.atoms(),
                    rules.atoms()
                ),
            ));
        }
        if self.stage_of(OP, atom)? == 0 {
            return Ok(Vec::new());
        }
        let mut marks = vec![0u8; self.stages.len().div_ceil(8)];
        marks[atom as usize / 8] |= 1 << (atom % 8);
        let mut reached = vec![atom];
        let mut next = 0;
        while let Some(&a) = reached.get(next) {
            next += 1;
            let (stage, reason) = (self.stages[a as usize], self.reasons[a as usize]);
            let Some((body, head)) = rules.rule(reason as usize) else {
                return Err(refuse(
                    OP,
                    format!("atom {a}: its reason, rule {reason}, is not a rule"),
                ));
            };
            if head != a {
                return Err(refuse(
                    OP,
                    format!("atom {a}: its reason, rule {reason}, has the head {head}"),
                ));
            }
            for &b in body {
                let below = self.stages[b as usize];
                if below == 0 || below >= stage {
                    return Err(refuse(
                        OP,
                        format!(
                            "atom {a}: body atom {b} of its reason, rule {reason}, has stage {below}, not from 1 to below {stage}"
                        ),
                    ));
                }
                if marks[b as usize / 8] & (1 << (b % 8)) == 0 {
                    marks[b as usize / 8] |= 1 << (b % 8);
                    reached.push(b);
                }
            }
        }
        reached.sort_unstable_by_key(|&a| (self.stages[a as usize], a));
        Ok(reached
            .into_iter()
            .map(|a| self.reasons[a as usize])
            .collect())
    }

    /// The bytes: a text line `horn-closure <atoms> <count>`, padded with spaces so that the
    /// line and its line feed fill a multiple of 8 bytes; then for each atom its stage and its
    /// reason, each a `u32`, little-endian, the reason `0xFFFFFFFF` where the stage is 0.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::{horn_closure, HornRules};
    /// let closure = horn_closure(&HornRules::new(1, &[(vec![], 0)])?);
    /// assert_eq!(closure.bytes(), b"horn-closure 1 1       \n\x01\0\0\0\0\0\0\0");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(32 + 8 * self.stages.len());
        self.write(&mut |b| out.extend_from_slice(b));
        out
    }

    /// The bytes, a piece at a time, so a digest hashes them as they are written.
    fn write(&self, put: &mut impl FnMut(&[u8])) {
        let counts = [self.stages.len() as u64, u64::from(self.count)];
        put(header("horn-closure", &counts).as_bytes());
        for (stage, reason) in self.stages.iter().zip(&self.reasons) {
            put(&stage.to_le_bytes());
            put(&reason.to_le_bytes());
        }
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::{horn_closure, HornRules};
    /// let closure = horn_closure(&HornRules::new(1, &[(vec![], 0)])?);
    /// assert_eq!(closure.digest(), "4e9f4d611c7e21e5b05e6b824294144737706bc5e93aa21729f3ac9b4d87a00c");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        self.write(&mut |b| hasher.update(b));
        hex(&hasher.finish())
    }

    /// The closure whose bytes these are: a claim, until [`horn_check`] accepts it for some
    /// rules. Refused with `OutsideDomain`: bytes that are not exactly as
    /// [`HornClosure::bytes`] writes them, which is a header in another form, more than `2^22`
    /// atoms, a length that is not the header's, a count that is not the number of stages above
    /// 0, a stage above the number of atoms, a stage 0 with a reason, and a stage above 0 with
    /// no reason or with one from `2^24` up.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::know::infer::{horn_closure, HornClosure, HornRules};
    /// let closure = horn_closure(&HornRules::new(2, &[(vec![], 0), (vec![0], 1)])?);
    /// assert_eq!(HornClosure::read(&closure.bytes())?, closure);
    /// assert!(HornClosure::read(b"").is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8]) -> Result<HornClosure, Error> {
        const OP: &str = "infer::HornClosure::read";
        let ([atoms, count], start) = read_header::<2>(OP, "horn-closure", bytes)?;
        if atoms > u64::from(ATOMS_MAX) {
            return Err(refuse(OP, format!("{atoms} atoms, more than 2^22")));
        }
        let atoms = atoms as usize;
        if bytes.len() != start + 8 * atoms {
            return Err(refuse(
                OP,
                format!(
                    "{} bytes where the header says {}",
                    bytes.len(),
                    start + 8 * atoms
                ),
            ));
        }
        let mut out = HornClosure {
            stages: Vec::with_capacity(atoms),
            reasons: Vec::with_capacity(atoms),
            count: 0,
        };
        for a in 0..atoms {
            let (stage, reason) = (
                word_at(bytes, start + 8 * a),
                word_at(bytes, start + 8 * a + 4),
            );
            let why = if stage as usize > atoms {
                Some(format!("the stage {stage}, above the {atoms} atoms"))
            } else if stage == 0 && reason != NO_REASON {
                Some(format!("the stage 0 with the reason {reason}"))
            } else if stage != 0 && reason as usize >= OCCURRENCES_MAX {
                Some(format!("the stage {stage} with no reason below 2^24"))
            } else {
                None
            };
            if let Some(why) = why {
                return Err(refuse(OP, format!("atom {a}: {why}")));
            }
            out.count += u32::from(stage != 0);
            out.stages.push(stage);
            out.reasons.push(reason);
        }
        if u64::from(out.count) != count {
            return Err(refuse(
                OP,
                format!("{} atoms follow where the header says {count}", out.count),
            ));
        }
        Ok(out)
    }
}

/// What follows from `rules`: the least set of atoms closed under them, each atom with its
/// stage and its reason. Bottom-up, a counter a rule and a list of rules an atom, a round at a
/// time. It passes over the rules, their body atoms and the atoms a fixed number of times, so
/// the work is linear in their number. It cannot fail: the sizes were refused by
/// [`HornRules::new`].
///
/// # Example
///
/// ```
/// use fastwsp::know::infer::{horn_check, horn_closure, HornRules};
/// let rules = HornRules::new(5, &[
///     (vec![], 0), (vec![], 1), (vec![0, 1], 2), (vec![0], 3), (vec![3], 2), (vec![0], 4), (vec![1], 4),
/// ])?;
/// let closure = horn_closure(&rules);
/// assert_eq!(closure.derived(), [0, 1, 2, 3, 4]);
/// assert_eq!(closure.reason(4)?, Some(5));
/// horn_check(&rules, &closure)?;
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn horn_closure(rules: &HornRules) -> HornClosure {
    let atoms = rules.atoms as usize;
    // For each atom the rules that hold it in their body: counts, then ends, then, filled from
    // the last rule down, starts.
    let mut edges = vec![0u32; atoms + 1];
    for &a in &rules.bodies {
        edges[a as usize] += 1;
    }
    let mut sum = 0u32;
    for edge in &mut edges {
        sum += *edge;
        *edge = sum;
    }
    let mut holders = vec![0u32; rules.bodies.len()];
    let mut waiting: Vec<u32> = Vec::with_capacity(rules.heads.len());
    for r in 0..rules.heads.len() {
        waiting.push(rules.starts[r + 1] - rules.starts[r]);
    }
    for r in (0..rules.heads.len()).rev() {
        for &a in &rules.bodies[rules.starts[r] as usize..rules.starts[r + 1] as usize] {
            edges[a as usize] -= 1;
            holders[edges[a as usize] as usize] = small(r);
        }
    }
    let mut out = HornClosure {
        stages: vec![0; atoms],
        reasons: vec![NO_REASON; atoms],
        count: 0,
    };
    let mut round: Vec<u32> = Vec::with_capacity(atoms);
    let mut next: Vec<u32> = Vec::with_capacity(atoms);
    let mut fire = |rule: u32, n: u32, round: &mut Vec<u32>| {
        let head = rules.heads[rule as usize];
        let (stage, reason) = (
            &mut out.stages[head as usize],
            &mut out.reasons[head as usize],
        );
        if *stage == 0 {
            (*stage, *reason) = (n, rule);
            round.push(head);
        } else if *stage == n && rule < *reason {
            *reason = rule;
        }
    };
    let mut n = 1u32;
    for (r, &left) in waiting.iter().enumerate() {
        if left == 0 {
            fire(small(r), n, &mut round);
        }
    }
    let mut count = 0u32;
    while !round.is_empty() {
        count += small(round.len());
        n += 1;
        for &a in &round {
            for &r in &holders[edges[a as usize] as usize..edges[a as usize + 1] as usize] {
                waiting[r as usize] -= 1;
                if waiting[r as usize] == 0 {
                    fire(r, n, &mut next);
                }
            }
        }
        round.clear();
        std::mem::swap(&mut round, &mut next);
    }
    out.count = count;
    out
}

/// Whether `closure` is what follows from `rules`: `Ok(())` exactly when it equals
/// [`horn_closure`]`(rules)`, which this never calls. It passes once over the atoms, reading
/// the reason of each one that follows, and once over the rules, and holds nothing beyond a
/// fixed number of words. Four tests, the first failure
/// returned as `OutsideDomain` with the test and its atom or rule named: the same universe (as
/// many atoms in both); membership (the reason of every atom that follows is a rule, and that
/// rule's head is the atom); well founded (every body atom of that rule follows, and the atom's
/// stage is one more than the largest of their stages, 1 for a fact); closed and least (for
/// every rule whose body atoms all follow, the head follows, no later than one round after the
/// last of them, and where it is exactly then, its reason is no larger than the rule).
///
/// # Example
///
/// ```
/// use fastwsp::know::infer::{horn_check, horn_closure, HornClosure, HornRules};
/// let rules = HornRules::new(2, &[(vec![], 0), (vec![0], 1)])?;
/// let other = HornRules::new(2, &[(vec![], 0)])?;
/// horn_check(&rules, &horn_closure(&rules))?;
/// assert!(horn_check(&rules, &horn_closure(&other)).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn horn_check(rules: &HornRules, closure: &HornClosure) -> Result<(), Error> {
    const OP: &str = "infer::horn_check";
    if closure.atoms() != rules.atoms() {
        return Err(refuse(
            OP,
            format!(
                "same universe: the closure is over {} atoms and the rules over {}",
                closure.atoms(),
                rules.atoms()
            ),
        ));
    }
    // One more than the largest stage in a body, or `None` where a body atom does not follow.
    let round = |body: &[u32]| -> Option<u64> {
        let mut most = 0u64;
        for &b in body {
            let stage = u64::from(*closure.stages.get(b as usize)?);
            if stage == 0 {
                return None;
            }
            most = most.max(stage);
        }
        Some(most + 1)
    };
    for (a, (&stage, &reason)) in closure.stages.iter().zip(&closure.reasons).enumerate() {
        if stage == 0 {
            continue;
        }
        let Some((body, head)) = rules.rule(reason as usize) else {
            return Err(refuse(
                OP,
                format!("membership: atom {a}: its reason, rule {reason}, is not a rule"),
            ));
        };
        if head as usize != a {
            return Err(refuse(
                OP,
                format!("membership: atom {a}: its reason, rule {reason}, has the head {head}"),
            ));
        }
        if round(body) != Some(u64::from(stage)) {
            return Err(refuse(
                OP,
                format!(
                    "well founded: atom {a}: its stage {stage} is not one more than the largest stage in the body of its reason, rule {reason}"
                ),
            ));
        }
    }
    for r in 0..rules.len() {
        let Some((body, head)) = rules.rule(r) else {
            continue;
        };
        let Some(n) = round(body) else {
            continue;
        };
        let (stage, reason) = (
            u64::from(closure.stages[head as usize]),
            closure.reasons[head as usize] as usize,
        );
        let why = if stage == 0 {
            "its body follows and its head does not".to_string()
        } else if stage > n {
            format!("it gives its head in round {n}, before the head's stage {stage}")
        } else if stage == n && reason > r {
            format!("it gives its head at its stage {stage} and is below the head's reason, rule {reason}")
        } else {
            continue;
        };
        return Err(refuse(
            OP,
            format!("closed and least: rule {r}, with the head {head}: {why}"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::text::sha256;

    type Rule = (Vec<u32>, u32);

    fn rules(atoms: u32, list: &[Rule]) -> HornRules {
        HornRules::new(atoms, list).unwrap()
    }

    /// A chain: a fact and two rules, over four atoms, the last of which nothing gives.
    fn e3() -> Vec<Rule> {
        vec![(vec![], 0), (vec![0], 1), (vec![1], 2)]
    }

    /// Two facts, two routes to one atom, and two rules that give another in the same round.
    fn e4() -> Vec<Rule> {
        vec![
            (vec![], 0),
            (vec![], 1),
            (vec![0, 1], 2),
            (vec![0], 3),
            (vec![3], 2),
            (vec![0], 4),
            (vec![1], 4),
        ]
    }

    /// Two atoms, each from the other: nothing follows.
    fn e5() -> Vec<Rule> {
        vec![(vec![0], 1), (vec![1], 0)]
    }

    /// Repeats of an atom and of a rule, and a rule whose body holds its own head.
    fn e6() -> Vec<Rule> {
        vec![(vec![0, 0], 1), (vec![0], 1), (vec![], 0), (vec![1], 1)]
    }

    /// The plain method, written apart: a round at a time, every head whose body is already in,
    /// the least rule taken in each round.
    fn plain(r: &HornRules) -> (Vec<u32>, Vec<u32>) {
        let atoms = r.atoms() as usize;
        let (mut stages, mut reasons) = (vec![0u32; atoms], vec![NO_REASON; atoms]);
        for n in 1.. {
            let mut new: Vec<(u32, u32)> = Vec::new();
            for i in 0..r.len() {
                let (body, head) = r.rule(i).unwrap();
                let ready = body.iter().all(|&b| stages[b as usize] != 0);
                if ready && stages[head as usize] == 0 && new.iter().all(|&(h, _)| h != head) {
                    new.push((head, i as u32));
                }
            }
            if new.is_empty() {
                break;
            }
            for (h, i) in new {
                (stages[h as usize], reasons[h as usize]) = (n, i);
            }
        }
        (stages, reasons)
    }

    fn stages(c: &HornClosure) -> Vec<u32> {
        (0..c.atoms()).map(|a| c.stage(a).unwrap()).collect()
    }

    fn reasons(c: &HornClosure) -> Vec<Option<u32>> {
        (0..c.atoms()).map(|a| c.reason(a).unwrap()).collect()
    }

    /// A closure with these stages and reasons, read from bytes: a claim, true or forged.
    fn claim(stages: &[u32], reasons: &[Option<u32>]) -> Result<HornClosure, Error> {
        let count = stages.iter().filter(|&&s| s != 0).count() as u64;
        let mut bytes = header("horn-closure", &[stages.len() as u64, count]).into_bytes();
        for (s, r) in stages.iter().zip(reasons) {
            bytes.extend_from_slice(&s.to_le_bytes());
            bytes.extend_from_slice(&r.unwrap_or(NO_REASON).to_le_bytes());
        }
        HornClosure::read(&bytes)
    }

    fn refused_by(r: Result<(), Error>, test: &str) -> bool {
        matches!(r, Err(Error::OutsideDomain { operation: "infer::horn_check", reason }) if reason.starts_with(test))
    }

    fn outside<T>(r: Result<T, Error>, op: &str) -> bool {
        matches!(r, Err(Error::OutsideDomain { operation, .. }) if operation == op)
    }

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2)
            .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn the_worked_examples_give_their_stages_reasons_bytes_and_digests() {
        type Case = (
            u32,
            Vec<Rule>,
            Vec<u32>,
            Vec<Option<u32>>,
            usize,
            &'static str,
            usize,
            &'static str,
        );
        let cases: Vec<Case> = vec![
            (
                0,
                vec![],
                vec![],
                vec![],
                24,
                "40e30eb2177886d3b1f86fb8f358bddd84119540bd5e89d87416de6580e9ec25",
                24,
                "8311653955a50dcad56fa6bd1ea75f41bf9afd529725a267c0b4cadffe8a7776",
            ),
            (
                3,
                vec![],
                vec![0, 0, 0],
                vec![None, None, None],
                24,
                "8a89501dd3690f122f425928891791a13709029725dc7da492498bc743d33eaa",
                48,
                "5dc8f0b3cbecca9f7125d87028928413b4fdf76be6d0eb54af5c6bb94ff5ca17",
            ),
            (
                4,
                e3(),
                vec![1, 2, 3, 0],
                vec![Some(0), Some(1), Some(2), None],
                56,
                "fd1f1cb05d9aafd935e12ec917cdac69d404dc29fe8abacbf68d0678509660ee",
                56,
                "883136018da2ec67d7b3c0d7dd8f9d60ed54a367f60ce5b16db5715882e60e89",
            ),
            (
                5,
                e4(),
                vec![1, 1, 2, 2, 2],
                vec![Some(0), Some(1), Some(2), Some(4), Some(5)],
                104,
                "d56be2d1c5818585622fba37d661048092fe2e1f25bc765fba02d5a05ef95e2a",
                64,
                "0c1e3035626685e507fe0bf9e0584ff78ee03f21d70c8d9f3414430f838c013e",
            ),
            (
                2,
                e5(),
                vec![0, 0],
                vec![None, None],
                48,
                "d736a63f4d010f2afe2ef8063bada2eb1b9bec5ba8ba6e50743101eeba30a150",
                40,
                "77d5b6ca6bca2336e310007473d8995e4ba7610941765b3a0b58992d6eab0341",
            ),
            (
                2,
                e6(),
                vec![1, 2],
                vec![Some(0), Some(1)],
                56,
                "3ae5854d545097ca7acac17d9cb307aa36edf9915a953a647e22104412b0bca7",
                40,
                "a81dd8ac168a7f01fb4bff4ba6ba989af0fc4b4679861206bfd0898ddda5a351",
            ),
            (
                1,
                vec![(vec![], 0)],
                vec![1],
                vec![Some(0)],
                32,
                "221c20b5dad3b3303a4cf943998d298e5360160f02a36c06fe1e10b7704a1a25",
                32,
                "4e9f4d611c7e21e5b05e6b824294144737706bc5e93aa21729f3ac9b4d87a00c",
            ),
        ];
        for (
            atoms,
            list,
            want_stages,
            want_reasons,
            rule_bytes,
            rule_digest,
            closure_bytes,
            closure_digest,
        ) in cases
        {
            let r = rules(atoms, &list);
            let c = horn_closure(&r);
            assert_eq!(stages(&c), want_stages);
            assert_eq!(reasons(&c), want_reasons);
            assert_eq!(
                (r.bytes().len(), r.digest().as_str()),
                (rule_bytes, rule_digest)
            );
            assert_eq!(
                (c.bytes().len(), c.digest().as_str()),
                (closure_bytes, closure_digest)
            );
            assert_eq!(r.digest(), hex(&sha256(&r.bytes())));
            assert_eq!(c.digest(), hex(&sha256(&c.bytes())));
            assert_eq!(HornRules::read(&r.bytes()).unwrap(), r);
            assert_eq!(HornClosure::read(&c.bytes()).unwrap(), c);
            assert_eq!(c.count() as usize, c.derived().len());
            assert_eq!(c.atoms(), r.atoms());
            assert_eq!(r.is_empty(), list.is_empty());
            horn_check(&r, &c).unwrap();
        }
    }

    #[test]
    fn the_bytes_are_the_ones_written_out() {
        let r = rules(4, &e3());
        assert_eq!(
            rules(0, &[]).bytes(),
            unhex("686f726e2d72756c6573203020302030202020202020200a")
        );
        assert_eq!(
            r.bytes(),
            unhex("686f726e2d72756c6573203420332032202020202020200a0000000000000000010000000100000000000000020000000100000001000000")
        );
        assert_eq!(
            horn_closure(&r).bytes(),
            unhex("686f726e2d636c6f7375726520342033202020202020200a01000000000000000200000001000000030000000200000000000000ffffffff")
        );
        assert_eq!(
            horn_closure(&rules(1, &[(vec![], 0)])).bytes(),
            unhex("686f726e2d636c6f7375726520312031202020202020200a0100000000000000")
        );
    }

    #[test]
    fn a_derivation_ends_in_the_atoms_reason_and_takes_the_least_route() {
        let (r3, r4, r6) = (rules(4, &e3()), rules(5, &e4()), rules(2, &e6()));
        let (c3, c4, c6) = (horn_closure(&r3), horn_closure(&r4), horn_closure(&r6));
        assert_eq!(c3.derivation(&r3, 2).unwrap(), [0, 1, 2]);
        assert_eq!(c3.derivation(&r3, 3).unwrap(), [] as [u32; 0]);
        assert_eq!(c4.derivation(&r4, 2).unwrap(), [0, 1, 2]);
        assert_eq!(c4.derivation(&r4, 4).unwrap(), [0, 5]);
        assert_eq!(c6.derivation(&r6, 1).unwrap(), [0, 1]);
        let r7 = rules(1, &[(vec![], 0)]);
        assert_eq!(horn_closure(&r7).derivation(&r7, 0).unwrap(), [0]);
    }

    #[test]
    fn one_form_whatever_the_order_and_the_repeats() {
        let mut list: Vec<Rule> = e4().into_iter().rev().collect();
        for (body, _) in &mut list {
            let forwards = body.clone();
            body.reverse();
            body.extend(forwards);
        }
        list.extend(e4());
        let (a, b) = (rules(5, &list), rules(5, &e4()));
        assert_eq!(a, b);
        assert_eq!(a.bytes(), b.bytes());
        assert_eq!(
            a.digest(),
            "d56be2d1c5818585622fba37d661048092fe2e1f25bc765fba02d5a05ef95e2a"
        );
        assert_eq!(
            horn_closure(&a).digest(),
            "0c1e3035626685e507fe0bf9e0584ff78ee03f21d70c8d9f3414430f838c013e"
        );
        // A body that is a prefix of another comes first; a rule holding its own head is kept.
        let r = rules(3, &[(vec![0, 1], 2), (vec![0], 2), (vec![2], 2)]);
        assert_eq!(r.rule(0), Some((&[0u32][..], 2)));
        assert_eq!(r.rule(1), Some((&[0u32, 1][..], 2)));
        assert_eq!(r.rule(2), Some((&[2u32][..], 2)));
        assert_eq!(r.rule(3), None);
        assert_eq!(r.rule(usize::MAX), None);
    }

    #[test]
    fn the_sizes_and_the_atoms_out_of_range_are_refused() {
        const OP: &str = "infer::HornRules::new";
        assert!(outside(HornRules::new(4_194_305, &[]), OP));
        assert!(outside(HornRules::new(u32::MAX, &[]), OP));
        assert_eq!(HornRules::new(4_194_304, &[]).unwrap().atoms(), 4_194_304);
        assert!(outside(HornRules::new(2, &[(vec![], 2)]), OP));
        assert!(outside(HornRules::new(0, &[(vec![], 0)]), OP));
        assert!(outside(HornRules::new(2, &[(vec![u32::MAX], 0)]), OP));
        assert!(outside(HornRules::new(2, &[(vec![0, 2], 0)]), OP));
        // 2^24 occurrences are taken, one more is refused, before anything is allocated.
        let mut big = vec![(vec![0u32; 16_777_215], 0u32)];
        let r = HornRules::new(1, &big).unwrap();
        assert_eq!((r.len(), r.rule(0)), (1, Some((&[0u32][..], 0))));
        big[0].0.push(0);
        assert!(outside(HornRules::new(1, &big), OP));
    }

    #[test]
    fn bytes_not_as_written_are_refused() {
        const OP: &str = "infer::HornRules::read";
        let good = rules(4, &e3()).bytes();
        let refused = |b: &[u8]| outside(HornRules::read(b), OP);
        assert!(refused(b""));
        assert!(refused(b"\n"));
        assert!(refused(&good[..good.len() - 1]));
        assert!(refused(&[&good[..], &[0]].concat()));
        // The rules of heads 1 and 2 exchanged.
        let mut swapped = good[..32].to_vec();
        swapped.extend_from_slice(&good[44..56]);
        swapped.extend_from_slice(&good[32..44]);
        assert!(refused(&swapped));
        for head in [
            "horn-rules 04 3 2      \n",
            "horn-rules 4 3 2\n",
            "horn-rules 4 3 2               \n",
            "horn-rule 4 3 2        \n",
            "horn-rules 4 3 2 1     \n",
            "horn-rules 4 3         \n",
            "horn-rules 4 3 +2      \n",
            "horn-rules  4 3 2      \n",
            "horn-rules 4194305 0 0 \n",
            "horn-rules 4 16777216 1\n",
            "horn-rules 4 99999999999999999999999999 0      \n",
        ] {
            assert!(
                refused(&[head.as_bytes(), &good[24..]].concat()),
                "{head:?}"
            );
        }
        let with = |at: usize, value: u32| {
            let mut b = good.clone();
            b[at..at + 4].copy_from_slice(&value.to_le_bytes());
            refused(&b)
        };
        assert!(with(24, 4)); // a head not below the atoms
        assert!(with(40, 4)); // a body atom not below the atoms
        assert!(with(28, 3)); // body lengths past the header's
        assert!(with(36, 0)); // body lengths that do not sum to the header's
        assert!(with(36, 2));
        // The same rule twice.
        let mut twice = header("horn-rules", &[1, 2, 0]).into_bytes();
        twice.extend_from_slice(&[0u8; 16]);
        assert!(refused(&twice));
        let two = rules(3, &[(vec![0, 1], 2)]).bytes();
        let mut descending = two.clone();
        descending[32..36].copy_from_slice(&1u32.to_le_bytes());
        descending[36..40].copy_from_slice(&0u32.to_le_bytes());
        assert!(refused(&descending));
        descending[32..36].copy_from_slice(&0u32.to_le_bytes());
        assert!(refused(&descending));
        assert_eq!(
            HornRules::read(&two).unwrap().rule(0),
            Some((&[0u32, 1][..], 2))
        );

        const OPC: &str = "infer::HornClosure::read";
        let good = horn_closure(&rules(4, &e3())).bytes();
        let refused = |b: &[u8]| outside(HornClosure::read(b), OPC);
        assert!(refused(b""));
        assert!(refused(&good[..good.len() - 1]));
        assert!(refused(&[&good[..], &[0]].concat()));
        assert!(refused(&[&good[..good.len() - 4], &[0u8; 4][..]].concat()));
        assert!(refused(
            &[b"horn-closure 4 2       \n", &good[24..]].concat()
        ));
        assert!(refused(
            &[b"horn-closure 04 3      \n", &good[24..]].concat()
        ));
        assert!(refused(b"horn-closure 4194305 0  \n"));
        assert!(outside(
            claim(&[5, 2, 3, 0], &[Some(0), Some(1), Some(2), None]),
            OPC
        ));
        assert!(outside(
            claim(&[1, 2, 3, 0], &[Some(0), Some(1), None, None]),
            OPC
        ));
        assert!(outside(
            claim(&[1, 2, 3, 0], &[Some(0), Some(1), Some(1 << 24), None]),
            OPC
        ));
        assert!(outside(
            claim(&[1, 2, 3, 0], &[Some(0), Some(1), Some(2), Some(0)]),
            OPC
        ));
        assert!(claim(
            &[4, 2, 3, 0],
            &[Some(0), Some(1), Some((1 << 24) - 1), None]
        )
        .is_ok());
    }

    #[test]
    fn an_atom_past_the_end_is_refused() {
        let r = rules(4, &e3());
        let c = horn_closure(&r);
        assert!(outside(c.follows(4), "infer::HornClosure::follows"));
        assert!(outside(c.stage(u32::MAX), "infer::HornClosure::stage"));
        assert!(outside(c.reason(4), "infer::HornClosure::reason"));
        const OP: &str = "infer::HornClosure::derivation";
        assert!(outside(c.derivation(&r, 4), OP));
        assert!(outside(c.derivation(&r, u32::MAX), OP));
        assert!(outside(c.derivation(&rules(2, &e5()), 0), OP));
        // Forged closures: the walk ends, and never reads the reason of an atom of stage 0.
        let r5 = rules(2, &e5());
        let each_from_the_other = claim(&[1, 2], &[Some(0), Some(1)]).unwrap();
        assert!(outside(each_from_the_other.derivation(&r5, 0), OP));
        assert!(outside(each_from_the_other.derivation(&r5, 1), OP));
        let headless = claim(&[0, 2, 3, 0], &[None, Some(1), Some(2), None]).unwrap();
        assert!(outside(headless.derivation(&r, 2), OP));
        assert_eq!(headless.derivation(&r, 0).unwrap(), [] as [u32; 0]);
        let no_rule = claim(&[1, 2, 3, 0], &[Some(0), Some(1), Some(9), None]).unwrap();
        assert!(outside(no_rule.derivation(&r, 2), OP));
        let other_head = claim(&[1, 2, 3, 0], &[Some(0), Some(1), Some(1), None]).unwrap();
        assert!(outside(other_head.derivation(&r, 2), OP));
    }

    #[test]
    fn every_forged_closure_is_refused_by_its_test_and_a_true_one_passes() {
        let (r3, r4, r5) = (rules(4, &e3()), rules(5, &e4()), rules(2, &e5()));
        let check = |r: &HornRules, s: &[u32], why: &[Option<u32>], test: &str| {
            refused_by(horn_check(r, &claim(s, why).unwrap()), test)
        };
        let all = |v: &[u32]| v.iter().map(|&r| Some(r)).collect::<Vec<_>>();
        assert!(check(&r5, &[1, 2], &all(&[0, 1]), "well founded")); // each atom from the other
        assert!(check(
            &r3,
            &[1, 2, 0, 0],
            &[Some(0), Some(1), None, None],
            "closed and least"
        )); // an atom dropped
        assert!(check(
            &r4,
            &[1, 1, 2, 2, 2],
            &all(&[0, 1, 2, 4, 6]),
            "closed and least"
        )); // the larger of two tied rules
        assert!(check(
            &r4,
            &[1, 1, 2, 2, 2],
            &all(&[0, 1, 3, 4, 5]),
            "well founded"
        )); // a reason of a later round
        assert!(check(
            &r3,
            &[1, 2, 4, 0],
            &[Some(0), Some(1), Some(2), None],
            "well founded"
        )); // a stage one too late
        assert!(check(
            &r3,
            &[1, 2, 3, 0],
            &[Some(0), Some(2), Some(2), None],
            "membership"
        )); // a reason with another head
        assert!(check(
            &r3,
            &[1, 2, 3, 0],
            &[Some(0), Some(3), Some(2), None],
            "membership"
        )); // a reason that is no rule
        assert!(check(&r3, &[1, 2, 3, 1], &all(&[0, 1, 2, 0]), "membership")); // an atom added
        assert!(refused_by(
            horn_check(&r3, &horn_closure(&rules(3, &[]))),
            "same universe"
        )); // another universe
            // A stage too late, where the reason is a true rule of a later round.
        assert!(check(
            &r4,
            &[1, 1, 3, 2, 2],
            &all(&[0, 1, 3, 4, 5]),
            "closed and least"
        ));
        // The control: the true closure, against the same rules handed in another way.
        let mut list: Vec<Rule> = e4().into_iter().rev().collect();
        list.extend(e4());
        horn_check(&rules(5, &list), &horn_closure(&r4)).unwrap();
        horn_check(
            &r4,
            &claim(&[1, 1, 2, 2, 2], &all(&[0, 1, 2, 4, 5])).unwrap(),
        )
        .unwrap();
    }

    /// Every rule over `atoms` atoms with a body of at most two atoms.
    fn small_rules(atoms: u32) -> Vec<Rule> {
        let mut all = Vec::new();
        for head in 0..atoms {
            all.push((vec![], head));
            for a in 0..atoms {
                all.push((vec![a], head));
                for b in a + 1..atoms {
                    all.push((vec![a, b], head));
                }
            }
        }
        all
    }

    #[test]
    fn every_set_of_up_to_three_small_rules_over_five_atoms_is_the_plain_methods() {
        let all = small_rules(5);
        assert_eq!(all.len(), 80);
        let mut sets = 0u32;
        let mut run = |list: &[Rule]| {
            let r = rules(5, list);
            let c = horn_closure(&r);
            let (want_stages, want_reasons) = plain(&r);
            assert_eq!(c.stages, want_stages, "{list:?}");
            assert_eq!(c.reasons, want_reasons, "{list:?}");
            horn_check(&r, &c).unwrap();
            sets += 1;
        };
        run(&[]);
        for i in 0..all.len() {
            run(&[all[i].clone()]);
            for j in i + 1..all.len() {
                run(&[all[i].clone(), all[j].clone()]);
                for k in j + 1..all.len() {
                    run(&[all[i].clone(), all[j].clone(), all[k].clone()]);
                }
            }
        }
        assert_eq!(sets, 85_401);
    }

    /// A seeded sequence for the tests: a linear congruence, the high bits taken.
    fn seeded(state: &mut u64, below: u32) -> u32 {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((*state >> 33) % u64::from(below)) as u32
    }

    #[test]
    fn the_laws_hold_on_seeded_rules() {
        let mut state = 20_261_224u64;
        for _ in 0..3_000 {
            let atoms = 1 + seeded(&mut state, 7);
            let mut list: Vec<Rule> = Vec::new();
            for _ in 0..seeded(&mut state, 12) {
                let body = (0..seeded(&mut state, 4))
                    .map(|_| seeded(&mut state, atoms))
                    .collect();
                list.push((body, seeded(&mut state, atoms)));
            }
            let r = rules(atoms, &list);
            let c = horn_closure(&r);
            assert_eq!((c.stages.clone(), c.reasons.clone()), plain(&r));
            horn_check(&r, &c).unwrap();
            // One fixed point: any order of arrival.
            let mut shuffled = list.clone();
            for i in (1..shuffled.len()).rev() {
                shuffled.swap(i, seeded(&mut state, i as u32 + 1) as usize);
            }
            assert_eq!(horn_closure(&rules(atoms, &shuffled)).digest(), c.digest());
            // Sound and closed, read from the result alone.
            for a in 0..atoms {
                let path = c.derivation(&r, a).unwrap();
                assert_eq!(path.is_empty(), !c.follows(a).unwrap());
                assert!(path.len() <= c.count() as usize);
                assert_eq!(path.last().copied(), c.reason(a).unwrap());
                let mut heads: Vec<u32> = Vec::new();
                for &i in &path {
                    let (body, head) = r.rule(i as usize).unwrap();
                    assert!(body.iter().all(|b| heads.contains(b)) && !heads.contains(&head));
                    assert!(
                        !body.contains(&head),
                        "a rule holding its own head is no reason"
                    );
                    heads.push(head);
                }
            }
            for i in 0..r.len() {
                let (body, head) = r.rule(i).unwrap();
                if body.iter().all(|&b| c.follows(b).unwrap()) {
                    assert!(c.follows(head).unwrap());
                }
            }
            // Monotone: more rules remove no atom and raise no stage.
            let mut more = list.clone();
            let body = vec![seeded(&mut state, atoms)];
            more.push((body, seeded(&mut state, atoms)));
            more.push((vec![], seeded(&mut state, atoms)));
            let wider = horn_closure(&rules(atoms, &more));
            for a in 0..atoms {
                let (before, after) = (c.stage(a).unwrap(), wider.stage(a).unwrap());
                assert!(before == 0 || (after != 0 && after <= before));
            }
            // Idempotent: the atoms that follow, added as facts, follow alone and at stage 1.
            let mut facts = list.clone();
            facts.extend(c.derived().into_iter().map(|a| (vec![], a)));
            let again = horn_closure(&rules(atoms, &facts));
            assert_eq!(again.derived(), c.derived());
            assert!(again
                .derived()
                .iter()
                .all(|&a| again.stage(a).unwrap() == 1));
        }
    }

    #[test]
    fn a_chain_reaches_the_largest_stage_of_its_size() {
        let n = 65_536u32;
        let mut list: Vec<Rule> = vec![(vec![], 0)];
        list.extend((1..n).map(|i| (vec![i - 1], i)));
        let r = rules(n, &list);
        let c = horn_closure(&r);
        assert_eq!((r.bytes().len(), c.bytes().len()), (786_460, 524_320));
        assert_eq!(
            r.digest(),
            "e7d9eaaaf328abb9df771df21bb71622e951b9aa2f7db3543884a7cebb746b4f"
        );
        assert_eq!(
            c.digest(),
            "634a15ed89663291b07737d8b918357c04d89eeb304462890a4f37902378df3c"
        );
        assert_eq!(
            (c.stage(n - 1).unwrap(), c.reason(n - 1).unwrap()),
            (n, Some(n - 1))
        );
        assert_eq!(c.derivation(&r, n - 1).unwrap().len(), n as usize);
        horn_check(&r, &c).unwrap();
    }

    #[test]
    fn a_closure_changed_at_one_atom_is_refused_by_the_read_or_by_the_check() {
        for (atoms, list) in [(4u32, e3()), (5, e4()), (2, e6())] {
            let r = rules(atoms, &list);
            let c = horn_closure(&r);
            let (true_stages, true_reasons) = (stages(&c), reasons(&c));
            let mut tried = 0;
            for a in 0..atoms as usize {
                for stage in 0..=8u32 {
                    for reason in (0..=8u32).map(Some).chain([None]) {
                        let (mut s, mut why) = (true_stages.clone(), true_reasons.clone());
                        (s[a], why[a]) = (stage, reason);
                        let same = s == true_stages && why == true_reasons;
                        let passes =
                            claim(&s, &why).is_ok_and(|forged| horn_check(&r, &forged).is_ok());
                        assert_eq!(passes, same, "atom {a}: stage {stage}, reason {reason:?}");
                        tried += 1;
                    }
                }
            }
            assert_eq!(tried, atoms as usize * 90);
        }
    }

    /// Rules from the generator `x -> 48271 x mod (2^31 - 1)`, as the tests of the other
    /// surfaces draw them.
    fn minstd(seed: u64, atoms: u32, count: usize) -> Vec<Rule> {
        let mut x = seed;
        let mut step = move || {
            x = x * 48_271 % 2_147_483_647;
            u32::try_from(x).unwrap()
        };
        (0..count)
            .map(|_| {
                let size = step() % 4;
                let body: Vec<u32> = (0..size).map(|_| step() % atoms).collect();
                (body, step() % atoms)
            })
            .collect()
    }

    #[test]
    fn seeded_rules_give_the_digests_every_surface_gives() {
        let expected = [
            (
                "1207508a4293b7a82655b6d56a05673f5d99d880126880854afec7538045af65",
                "805701390bb5539d77daa07f96d84c8bf922564a5f656d55d7167989e09093cd",
                4,
            ),
            (
                "4bbfa195972af1905a1d00808641c82fcff00dc14fa29cbc8eb1ea68c34ab5ee",
                "ca392dbdb373bd3edca9e75618bb084baf73e13b16c95149be24007b8cc88fd1",
                59,
            ),
            (
                "872cefd9343e6baf65e484dc37952d75a49cf202bfd70ee370c103c946e43710",
                "eacf49b9d13d5c3e81aebf3878d0e6592c497e3324e60cdf6da6c90a521a1767",
                931,
            ),
        ];
        let drawn = [(1, 8, 12), (20_261_224, 64, 200), (48_271, 1_000, 3_000)];
        for ((seed, atoms, count), (rules_digest, closure_digest, follow)) in
            drawn.into_iter().zip(expected)
        {
            let r = rules(atoms, &minstd(seed, atoms, count));
            let c = horn_closure(&r);
            horn_check(&r, &c).unwrap();
            assert_eq!(
                (r.digest().as_str(), c.digest().as_str(), c.count()),
                (rules_digest, closure_digest, follow)
            );
        }
    }
}
