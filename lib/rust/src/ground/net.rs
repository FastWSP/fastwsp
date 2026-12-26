//! `net`: network value, architecture, addresses; forward pass and decision; decide, or abstain within a margin; exact fractions at integer speed.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - NET-VALUE network value, architecture, addresses: [`Network`], [`Address`], [`Layer`], [`Act`], [`Place`], [`is_layer_name`], [`default_names`], [`to_float`], [`RANDOM_NUMERATORS`], [`RANDOM_DENOMINATORS`], implemented
//! - NET-FORWARD forward pass and decision: [`forward`], [`decide`], [`evaluate`], [`decide_in`], [`Mode`], [`Outputs`], [`grid`], implemented
//! - NET-REJECT-OPTION decide, or abstain within a margin: [`decide_or_abstain`], [`decide_or_abstain_among`], implemented
//! - NET-SCALED exact fractions at integer speed: [`scaled`], [`Scaled`], [`EXACT_IN_F64`], implemented
//!
//! A network is a chain of fully connected layers. Layer ℓ has a weight matrix `W` with one row
//! per unit and one column per input, a bias `b`, and an activation, so it computes
//! `act(W h + b)` (NB §1.1). Its weights are always listed in one order: layer by layer, `W`
//! row by row, then `b`.

use crate::error::amount;
use crate::ground::num::{Float, Interval, Rational, Scalar};
use crate::Error;
use std::fmt;

/// The activation of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    /// `max(0, z)`.
    Relu,
    /// `tanh(z)`; exact mode refuses it.
    Tanh,
    /// `z`.
    Linear,
}

impl Act {
    /// Its name in the grammar: `relu`, `tanh` or `linear`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Relu => "relu",
            Self::Tanh => "tanh",
            Self::Linear => "linear",
        }
    }

    /// The activation with this name, if there is one.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "relu" => Some(Self::Relu),
            "tanh" => Some(Self::Tanh),
            "linear" => Some(Self::Linear),
            _ => None,
        }
    }
}

impl std::str::FromStr for Act {
    type Err = Error;

    /// `relu`, `tanh` or `linear`.
    fn from_str(name: &str) -> Result<Self, Error> {
        Self::from_name(name).ok_or_else(|| Error::OutsideDomain {
            operation: "an activation",
            reason: format!("there is no activation {name:?}; they are relu, tanh and linear"),
        })
    }
}

/// The most values an indexed `W` names: one byte a place.
const INDEXED: usize = 256;

/// How a layer holds `W`: each value in its place, or, where a few values recur, each place a
/// byte naming one of them. A compiled rule list keeps every weight after its first layer in
/// {−1, 0, 1}, and its priority layer has a place for every pair of rules, so held whole it
/// takes a 128-bit pair for each byte this needs. The values are the same either way, and so is
/// every result: only the memory differs.
#[derive(Clone)]
enum Store<S> {
    Full(Vec<S>),
    Indexed { values: Vec<S>, index: Vec<u8> },
}

impl<S> Store<S> {
    fn len(&self) -> usize {
        match self {
            Self::Full(w) => w.len(),
            Self::Indexed { index, .. } => index.len(),
        }
    }

    fn at(&self, k: usize) -> &S {
        match self {
            Self::Full(w) => &w[k],
            Self::Indexed { values, index } => &values[usize::from(index[k])],
        }
    }

    fn iter(&self) -> impl Iterator<Item = &S> {
        (0..self.len()).map(move |k| self.at(k))
    }

    fn range(&self, from: usize, to: usize) -> impl Iterator<Item = &S> {
        (from..to).map(move |k| self.at(k))
    }

    fn map<T>(&self, f: impl Fn(&S) -> T) -> Store<T> {
        match self {
            Self::Full(w) => Store::Full(w.iter().map(f).collect()),
            Self::Indexed { values, index } => Store::Indexed {
                values: values.iter().map(f).collect(),
                index: index.clone(),
            },
        }
    }

    fn try_map<T>(&self, f: impl Fn(&S) -> Result<T, Error>) -> Result<Store<T>, Error> {
        Ok(match self {
            Self::Full(w) => Store::Full(w.iter().map(f).collect::<Result<_, _>>()?),
            Self::Indexed { values, index } => Store::Indexed {
                values: values.iter().map(f).collect::<Result<_, _>>()?,
                index: index.clone(),
            },
        })
    }
}

impl<S: Clone> Store<S> {
    /// Sets place `k`: an indexed store names the value as a new one while it has room, and is
    /// held whole once it has none.
    fn set(&mut self, k: usize, value: S) {
        match self {
            Self::Full(w) => w[k] = value,
            Self::Indexed { values, index } if values.len() < INDEXED => {
                index[k] = u8::try_from(values.len()).expect("fewer than 256 values");
                values.push(value);
            }
            Self::Indexed { .. } => {
                let mut w: Vec<S> = self.iter().cloned().collect();
                w[k] = value;
                *self = Self::Full(w);
            }
        }
    }

    /// The values, held whole.
    fn full(&mut self) -> &mut Vec<S> {
        if let Self::Indexed { .. } = self {
            *self = Self::Full(self.iter().cloned().collect());
        }
        match self {
            Self::Full(w) => w,
            Self::Indexed { .. } => unreachable!("held whole above"),
        }
    }
}

impl<S: fmt::Debug> fmt::Debug for Store<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<S: PartialEq> PartialEq for Store<S> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

impl<S: Eq> Eq for Store<S> {}

impl<S: std::hash::Hash> std::hash::Hash for Store<S> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.len().hash(state);
        for v in self.iter() {
            v.hash(state);
        }
    }
}

/// An indexed `W` held whole, made the first time [`Layer::w_all`] asks for it. It is no part of
/// the layer's value: a clone starts without it, and equality and hashing pass it by.
struct Whole<S>(std::sync::OnceLock<Vec<S>>);

impl<S> Default for Whole<S> {
    fn default() -> Self {
        Self(std::sync::OnceLock::new())
    }
}

impl<S> Clone for Whole<S> {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl<S> PartialEq for Whole<S> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<S> Eq for Whole<S> {}

impl<S> std::hash::Hash for Whole<S> {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}

/// One fully connected layer: `rows` units, each reading `cols` inputs.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Layer<S> {
    name: String,
    rows: usize,
    cols: usize,
    w: Store<S>,
    whole: Whole<S>,
    b: Vec<S>,
    act: Act,
}

impl<S: fmt::Debug> fmt::Debug for Layer<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Layer")
            .field("name", &self.name)
            .field("rows", &self.rows)
            .field("cols", &self.cols)
            .field("w", &self.w)
            .field("b", &self.b)
            .field("act", &self.act)
            .finish()
    }
}

impl<S: Clone> Layer<S> {
    /// A layer from its weights, row by row. The counts must match the shape.
    pub fn new(
        name: impl Into<String>,
        rows: usize,
        cols: usize,
        w: Vec<S>,
        b: Vec<S>,
        act: Act,
    ) -> Result<Self, Error> {
        Self::checked(name.into(), rows, cols, Store::Full(w), b, act)
    }

    /// A layer whose weights are a few values, each recurring: `values` lists them, at most 256,
    /// and `index` names, row by row, the one in each place. It holds a byte a weight where
    /// [`Layer::new`] holds a whole value, and is the same layer: equal to it, and giving the
    /// same results. The rule compiler builds its layers after the first this way.
    pub(crate) fn indexed(
        name: impl Into<String>,
        rows: usize,
        cols: usize,
        values: Vec<S>,
        index: Vec<u8>,
        b: Vec<S>,
        act: Act,
    ) -> Result<Self, Error> {
        let name = name.into();
        if values.is_empty() || values.len() > INDEXED {
            return Err(Error::OutsideDomain {
                operation: "a layer",
                reason: format!(
                    "{name}.W names {}; an indexed layer names 1 to {INDEXED}",
                    amount(values.len(), "value")
                ),
            });
        }
        if let Some(k) = index.iter().find(|&&k| usize::from(k) >= values.len()) {
            return Err(Error::OutsideDomain {
                operation: "a layer",
                reason: format!(
                    "{name}.W names value {k} of {}",
                    amount(values.len(), "value")
                ),
            });
        }
        Self::checked(name, rows, cols, Store::Indexed { values, index }, b, act)
    }

    fn checked(
        name: String,
        rows: usize,
        cols: usize,
        w: Store<S>,
        b: Vec<S>,
        act: Act,
    ) -> Result<Self, Error> {
        let refuse = |reason: String| Error::OutsideDomain {
            operation: "a layer",
            reason,
        };
        if rows == 0 || cols == 0 {
            return Err(refuse(format!(
                "{name} is {rows}×{cols}: a layer needs a unit and an input"
            )));
        }
        if w.len() != rows * cols {
            return Err(refuse(format!(
                "{name}.W has {} for {}",
                amount(w.len(), "value"),
                amount(rows * cols, "place")
            )));
        }
        if b.len() != rows {
            return Err(refuse(format!(
                "{name}.b has {} for {}",
                amount(b.len(), "value"),
                amount(rows, "place")
            )));
        }
        Ok(Self {
            name,
            rows,
            cols,
            w,
            whole: Whole::default(),
            b,
            act,
        })
    }

    fn set_w(&mut self, k: usize, value: S) {
        self.whole = Whole::default();
        self.w.set(k, value);
    }

    fn w_full(&mut self) -> &mut Vec<S> {
        self.whole = Whole::default();
        self.w.full()
    }

    /// Its name, such as `L1`.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its number of units.
    pub const fn rows(&self) -> usize {
        self.rows
    }

    /// Its number of inputs.
    pub const fn cols(&self) -> usize {
        self.cols
    }

    /// Its activation.
    pub const fn act(&self) -> Act {
        self.act
    }

    /// `W[row, col]`.
    pub fn w(&self, row: usize, col: usize) -> &S {
        self.w.at(row * self.cols + col)
    }

    /// `b[row]`.
    pub fn b(&self, row: usize) -> &S {
        &self.b[row]
    }

    /// `W`, row by row. A layer the rule compiler built holds its weights as bytes naming a few
    /// values; the first call makes the whole list and keeps it with the layer, at the cost of a
    /// whole value a weight, which [`Layer::w`] and the forward pass never pay.
    pub fn w_all(&self) -> &[S] {
        match &self.w {
            Store::Full(w) => w,
            Store::Indexed { .. } => self
                .whole
                .0
                .get_or_init(|| self.w.iter().cloned().collect()),
        }
    }

    /// Row `row` of `W`, without making the whole list.
    pub(crate) fn w_row(&self, row: usize) -> impl Iterator<Item = &S> {
        self.w.range(row * self.cols, (row + 1) * self.cols)
    }

    /// `W`, row by row, without making the whole list.
    pub(crate) fn w_iter(&self) -> impl Iterator<Item = &S> {
        self.w.iter()
    }

    /// `b`.
    pub fn b_all(&self) -> &[S] {
        &self.b
    }
}

/// Where one weight lives: a layer's name, and a place in its `W` or its `b`. A name and a row
/// survive growth, where a position in one flat list would shift (NB §2.4).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Address {
    /// The layer's name.
    pub layer: String,
    /// The place in that layer.
    pub place: Place,
}

/// A place in a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Place {
    /// `W[row, col]`.
    W {
        /// The unit.
        row: usize,
        /// The input.
        col: usize,
    },
    /// `b[row]`.
    B {
        /// The unit.
        row: usize,
    },
}

impl fmt::Display for Address {
    /// The address as the grammar writes it: `L1.W[0, 2]` or `L1.b[0]`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.place {
            Place::W { row, col } => write!(f, "{}.W[{row}, {col}]", self.layer),
            Place::B { row } => write!(f, "{}.b[{row}]", self.layer),
        }
    }
}

/// True when `name` is a layer name: `L`, a whole number from 1 without leading zeros, then
/// lowercase letters, such as `L1`, `L12` or `L2a`. A new network names its layers `L1 … Lk`; a
/// layer inserted by growth takes a lowercase suffix after the layer it follows.
pub fn is_layer_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('L') else {
        return false;
    };
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    digits > 0 && !rest.starts_with('0') && rest[digits..].bytes().all(|c| c.is_ascii_lowercase())
}

/// The names `L1 … Lk` of a new network of `k` layers.
pub fn default_names(k: usize) -> Vec<String> {
    (1..=k).map(|i| format!("L{i}")).collect()
}

/// A feed-forward network: layers whose shapes chain, each reading the one before.
///
/// # Example
///
/// ```
/// use fastwsp::ground::text::{parse, render, Digits, Layout};
///
/// let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
///                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
/// assert_eq!(xor.widths(), [2, 2, 1]);
/// // Its text reads back as the same network.
/// assert_eq!(parse(&render(&xor, Layout::Dense, Digits::Exact))?, xor);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Network<S> {
    layers: Vec<Layer<S>>,
}

impl<S: Clone> Network<S> {
    /// A network from its layers. There must be at least one, their names must differ, and each
    /// must read as many inputs as the layer before it has units.
    pub fn new(layers: Vec<Layer<S>>) -> Result<Self, Error> {
        let refuse = |reason: String| Error::OutsideDomain {
            operation: "a network",
            reason,
        };
        if layers.is_empty() {
            return Err(refuse("it has no layers".into()));
        }
        if let Some(l) = layers.iter().find(|l| !is_layer_name(&l.name)) {
            return Err(refuse(format!(
                "{:?} is not a layer name: a name is L, a whole number from 1, then lowercase \
                 letters",
                l.name
            )));
        }
        for (i, pair) in layers.windows(2).enumerate() {
            if pair[1].cols != pair[0].rows {
                return Err(refuse(format!(
                    "{} reads {}, but {} has {}",
                    pair[1].name,
                    amount(pair[1].cols, "input"),
                    pair[0].name,
                    amount(pair[0].rows, "unit")
                )));
            }
            if layers[..=i].iter().any(|l| l.name == pair[1].name) {
                return Err(refuse(format!("two layers are named {}", pair[1].name)));
            }
        }
        Ok(Self { layers })
    }

    /// The layers' names, in order.
    pub fn names(&self) -> Vec<String> {
        self.layers.iter().map(|l| l.name.clone()).collect()
    }

    /// The same network with its layers named `names`, in order: one distinct layer name for each.
    pub fn renamed(&self, names: &[String]) -> Result<Self, Error> {
        if names.len() != self.layers.len() {
            return Err(Error::OutsideDomain {
                operation: "a network",
                reason: format!(
                    "{} for {}",
                    amount(names.len(), "name"),
                    amount(self.layers.len(), "layer")
                ),
            });
        }
        let mut layers = self.layers.clone();
        for (l, n) in layers.iter_mut().zip(names) {
            l.name.clone_from(n);
        }
        Self::new(layers)
    }

    /// The widths, input first: `[n_0, n_1, …, n_L]`.
    pub fn widths(&self) -> Vec<usize> {
        std::iter::once(self.layers[0].cols)
            .chain(self.layers.iter().map(|l| l.rows))
            .collect()
    }

    /// The activations, layer by layer.
    pub fn acts(&self) -> Vec<Act> {
        self.layers.iter().map(|l| l.act).collect()
    }

    /// The layers, in order.
    pub fn layers(&self) -> &[Layer<S>] {
        &self.layers
    }

    /// True when `other` has the same architecture: the same widths, activations and layer names.
    pub fn same_shape<T: Clone>(&self, other: &Network<T>) -> bool {
        self.layers.len() == other.layers.len()
            && self.layers.iter().zip(&other.layers).all(|(a, b)| {
                a.name == b.name && a.rows == b.rows && a.cols == b.cols && a.act == b.act
            })
    }

    /// The position of the layer with this name.
    pub fn layer_index(&self, name: &str) -> Option<usize> {
        self.layers.iter().position(|l| l.name == name)
    }

    /// The number of weights and biases.
    pub fn len(&self) -> usize {
        self.layers.iter().map(|l| l.w.len() + l.b.len()).sum()
    }

    /// Never true: a network has at least one layer, and a layer at least one weight.
    pub fn is_empty(&self) -> bool {
        false
    }

    /// Every weight with its address, in the one order: layer by layer, `W` row by row, then `b`.
    pub fn entries(&self) -> impl Iterator<Item = (Address, &S)> {
        self.layers.iter().flat_map(|l| {
            let w = (0..l.rows).flat_map(move |row| {
                (0..l.cols).map(move |col| {
                    (
                        Address {
                            layer: l.name.clone(),
                            place: Place::W { row, col },
                        },
                        l.w.at(row * l.cols + col),
                    )
                })
            });
            let b = (0..l.rows).map(move |row| {
                (
                    Address {
                        layer: l.name.clone(),
                        place: Place::B { row },
                    },
                    &l.b[row],
                )
            });
            w.chain(b)
        })
    }

    /// Every weight, in the one order.
    pub fn weights(&self) -> Vec<S> {
        self.entries().map(|(_, v)| v.clone()).collect()
    }

    /// The weights of one layer, `W` row by row then `b`, or of every layer when `layer` is
    /// `None`.
    pub fn weights_of(&self, layer: Option<&str>) -> Result<Vec<S>, Error> {
        match layer {
            None => Ok(self.weights()),
            Some(name) => {
                let i = self.layer_index(name).ok_or_else(|| Error::OutsideDomain {
                    operation: "a layer's weights",
                    reason: format!("there is no layer {name}"),
                })?;
                let l = &self.layers[i];
                Ok(l.w.iter().chain(&l.b).cloned().collect())
            }
        }
    }

    fn slot(&self, a: &Address) -> Result<(usize, usize), Error> {
        let i = self
            .layer_index(&a.layer)
            .ok_or_else(|| Error::OutsideDomain {
                operation: "an address",
                reason: format!("there is no layer {}", a.layer),
            })?;
        let l = &self.layers[i];
        let (ok, at) = match a.place {
            Place::W { row, col } => (row < l.rows && col < l.cols, row * l.cols + col),
            Place::B { row } => (row < l.rows, row),
        };
        if ok {
            Ok((i, at))
        } else {
            Err(Error::OutsideDomain {
                operation: "an address",
                reason: format!("{a} is outside {} ({}×{})", l.name, l.rows, l.cols),
            })
        }
    }

    /// The weight at an address.
    pub fn get(&self, a: &Address) -> Result<&S, Error> {
        let (i, at) = self.slot(a)?;
        Ok(match a.place {
            Place::W { .. } => self.layers[i].w.at(at),
            Place::B { .. } => &self.layers[i].b[at],
        })
    }

    /// Sets the weight at an address.
    pub fn set(&mut self, a: &Address, value: S) -> Result<(), Error> {
        let (i, at) = self.slot(a)?;
        match a.place {
            Place::W { .. } => self.layers[i].set_w(at, value),
            Place::B { .. } => self.layers[i].b[at] = value,
        }
        Ok(())
    }

    /// The same network in another number type.
    pub fn map<T: Clone>(&self, f: impl Fn(&S) -> T) -> Network<T> {
        Network {
            layers: self
                .layers
                .iter()
                .map(|l| Layer {
                    name: l.name.clone(),
                    rows: l.rows,
                    cols: l.cols,
                    w: l.w.map(&f),
                    whole: Whole::default(),
                    b: l.b.iter().map(&f).collect(),
                    act: l.act,
                })
                .collect(),
        }
    }
}

impl<S: Scalar> Network<S> {
    /// The all-zero network with these widths (input first) and activations, its layers named
    /// `L1 … Lk`.
    pub fn zeros(widths: &[usize], acts: &[Act]) -> Result<Self, Error> {
        if widths.len() != acts.len() + 1 {
            return Err(Error::OutsideDomain {
                operation: "a network",
                reason: format!(
                    "the widths {widths:?} take {}, not {}",
                    amount(widths.len().saturating_sub(1), "activation"),
                    acts.len()
                ),
            });
        }
        let layers = widths
            .windows(2)
            .zip(acts)
            .enumerate()
            .map(|(i, (w, &act))| {
                Layer::new(
                    format!("L{}", i + 1),
                    w[1],
                    w[0],
                    vec![S::zero(); w[0] * w[1]],
                    vec![S::zero(); w[1]],
                    act,
                )
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(layers)
    }

    /// The all-zero network of the same architecture and layer names.
    pub fn zeros_like(&self) -> Self {
        self.map(|_| S::zero())
    }
}

/// The numerators [`Network::random`] draws from when none are given: ±1 … ±4. None is zero.
pub const RANDOM_NUMERATORS: [i128; 8] = [-4, -3, -2, -1, 1, 2, 3, 4];

/// The denominators [`Network::random`] draws from when none are given: 1, 2 and 4, so a default
/// draw is dyadic and float mode evaluates it without rounding its weights.
pub const RANDOM_DENOMINATORS: [i128; 3] = [1, 2, 4];

impl Network<Rational> {
    /// A random rational network, drawn from the stream `net.random` of `seed` (see [`crate::ground::seed`]).
    ///
    /// - Each weight and bias is `n/d`, with `n` drawn uniformly from `numerators` and then `d`
    ///   from `denominators`, unit by unit: a unit's row of `W`, then its bias.
    /// - **The units of a layer are pairwise distinct by value**: a unit whose row and bias equal
    ///   an earlier unit's in the same layer, as numbers, is drawn again, so a reordering of a
    ///   layer always changes the weights. `2/2` and `1/1` are one value. A layer that needs more
    ///   distinct units than the values allow, `k^(inputs+1)` for `k` distinct values, is refused.
    /// - `acts` defaults to relu for every hidden layer and linear for the output.
    pub fn random(
        widths: &[usize],
        seed: crate::ground::seed::Seed,
        numerators: Option<&[i128]>,
        denominators: Option<&[i128]>,
        acts: Option<&[Act]>,
    ) -> Result<Self, Error> {
        let refuse = |reason: String| Error::OutsideDomain {
            operation: "a random network",
            reason,
        };
        let nums = numerators.unwrap_or(&RANDOM_NUMERATORS);
        let dens = denominators.unwrap_or(&RANDOM_DENOMINATORS);
        if nums.is_empty() || dens.is_empty() {
            return Err(refuse(
                "it needs at least one numerator and one denominator".into(),
            ));
        }
        if let Some(d) = dens.iter().find(|&&d| d < 1) {
            return Err(refuse(format!(
                "a denominator of {d}; denominators are at least 1"
            )));
        }
        let default_acts: Vec<Act>;
        let acts = match acts {
            Some(a) => a,
            None => {
                let layers = widths.len().saturating_sub(1);
                default_acts = (0..layers)
                    .map(|i| {
                        if i + 1 == layers {
                            Act::Linear
                        } else {
                            Act::Relu
                        }
                    })
                    .collect();
                &default_acts
            }
        };
        let mut net = Self::zeros(widths, acts)?;
        // The distinct values, counted up to the widest layer's units: that many is enough for
        // every layer, since k ≥ r distinct values give k^(inputs+1) ≥ r distinct units, so the
        // count is exact whenever a layer is refused. A denominator is at least 1, so no pair is
        // refused and the ones left uncounted could raise nothing. The set is of reduced pairs,
        // compared as integers; a search of the values met so far made the count quadratic in a
        // caller's lists (0.8.7).
        let enough = widths.iter().skip(1).copied().max().unwrap_or(0);
        let mut values = std::collections::BTreeSet::new();
        'count: for &n in nums {
            for &d in dens {
                if values.len() >= enough {
                    break 'count;
                }
                let v = Rational::new(n, d)?;
                values.insert((v.numerator(), v.denominator()));
            }
        }
        let mut stream = seed.stream("net.random");
        let mut heads = std::collections::BTreeMap::new();
        let mut next: Vec<Option<usize>> = Vec::new();
        // A drawn unit's weights and then its bias, one buffer for every draw.
        let mut row: Vec<Rational> = Vec::new();
        for l in &mut net.layers {
            let rows_possible = (values.len() as u128).checked_pow(l.cols as u32 + 1);
            if rows_possible.is_some_and(|n| n < l.rows as u128) {
                return Err(refuse(format!(
                    "{} cannot give {} of {}",
                    amount(values.len(), "distinct value"),
                    amount(l.rows, "distinct unit"),
                    amount(l.cols, "input")
                )));
            }
            // The units kept so far are read from the layer itself, and a drawn unit is drawn
            // again exactly when it equals one of them as numbers, so the draws and the network
            // are the same as when every kept unit was searched in a copy of them; that cost a
            // layer twice its memory and time quadratic in its width (0.8.7). In a layer of more
            // than `COMPARE_EACH` units, a drawn unit is compared only with the kept units that
            // have its `key`: `heads` names the last unit kept with each key, and `next` the one
            // kept before it with the same key.
            let keyed = l.rows > COMPARE_EACH;
            heads.clear();
            next.clear();
            for r in 0..l.rows {
                loop {
                    row.clear();
                    for _ in 0..=l.cols {
                        let n = nums[stream.below(nums.len() as u64)? as usize];
                        let d = dens[stream.below(dens.len() as u64)? as usize];
                        row.push(Rational::new(n, d)?);
                    }
                    let k = keyed.then(|| key(&row));
                    let (w, b, cols) = (l.w_all(), &l.b, l.cols);
                    let same =
                        |(wq, bq): (&[Rational], &Rational)| wq == &row[..cols] && *bq == row[cols];
                    let repeated = match k {
                        None => w.chunks_exact(cols).zip(b).take(r).any(same),
                        Some(k) => std::iter::successors(heads.get(&k).copied(), |&q| next[q])
                            .any(|q| same((&w[q * cols..(q + 1) * cols], &b[q]))),
                    };
                    if !repeated {
                        if let Some(k) = k {
                            next.push(heads.insert(k, r));
                        }
                        break;
                    }
                }
                let cols = l.cols;
                l.w_full()[r * cols..(r + 1) * cols].copy_from_slice(&row[..cols]);
                l.b[r] = row[l.cols];
            }
        }
        Ok(net)
    }
}

/// The most units a layer of [`Network::random`] has for a drawn unit to be compared with each
/// kept one; a wider layer finds the kept units it may equal by their [`key`].
const COMPARE_EACH: usize = 64;

/// How many of a unit's first values [`key`] reads.
const KEY_VALUES: usize = 8;

/// A unit's key: its first [`KEY_VALUES`] values folded into 64 bits, each 64-bit word of a value
/// xored in and the result multiplied by the seed streams' odd constant `GAMMA`. Two units with
/// different keys differ; two with one key are compared value by value.
fn key(row: &[Rational]) -> u64 {
    row.iter().take(KEY_VALUES).fold(0, |h, v| {
        let (n, d) = (v.numerator() as u128, v.denominator() as u128);
        [n as u64, (n >> 64) as u64, d as u64]
            .into_iter()
            .fold(h, |h, w| (h ^ w).wrapping_mul(crate::ground::seed::GAMMA))
    })
}

/// The outputs of the network at input `x`: each layer computes `act(W h + b)`, summing
/// `W[i, 0] h[0] + … + W[i, n−1] h[n−1]` in that order and then adding `b[i]`.
///
/// `x` must have as many values as the network has inputs. In exact arithmetic a tanh layer is
/// refused with [`Error::InexactRefused`]; it is never treated as linear.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
///
/// let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
///                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
/// let r = Rational::integer;
/// for (a, b, want) in [(0, 0, 0), (0, 1, 1), (1, 0, 1), (1, 1, 0)] {
///     assert_eq!(forward(&xor, &[r(a), r(b)])?, [r(want)]);
/// }
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn forward<S: Scalar>(net: &Network<S>, x: &[S]) -> Result<Vec<S>, Error> {
    let inputs = net.layers[0].cols;
    if x.len() != inputs {
        return Err(Error::OutsideDomain {
            operation: "the forward pass",
            reason: format!(
                "the network reads {}, and the point holds {}",
                amount(inputs, "input"),
                amount(x.len(), "value")
            ),
        });
    }
    let mut h = x.to_vec();
    for l in &net.layers {
        let mut next = Vec::with_capacity(l.rows);
        for i in 0..l.rows {
            let mut z = S::zero();
            let at = i * l.cols;
            match &l.w {
                Store::Full(w) => {
                    for (wj, hj) in w[at..at + l.cols].iter().zip(&h) {
                        z = z.add(&wj.mul(hj)?)?;
                    }
                }
                Store::Indexed { values, index } => {
                    for (&k, hj) in index[at..at + l.cols].iter().zip(&h) {
                        z = z.add(&values[usize::from(k)].mul(hj)?)?;
                    }
                }
            }
            z = z.add(&l.b[i])?;
            next.push(match l.act {
                Act::Relu => z.relu(),
                Act::Tanh => z.tanh()?,
                Act::Linear => z,
            });
        }
        h = next;
    }
    Ok(h)
}

/// The decision of an exact network at input `x`, computed in a mode.
pub fn decide_in(net: &Network<Rational>, x: &[Rational], mode: Mode) -> Result<usize, Error> {
    match mode {
        Mode::Exact => decide(net, x),
        Mode::Float => {
            let x: Vec<Float> = x.iter().map(|v| Float(v.to_f64())).collect();
            decide(&to_float(net), &x)
        }
        Mode::Interval(_) => Err(Error::OutsideDomain {
            operation: "a decision",
            reason: "intervals bound the outputs and may overlap, so they decide nothing".into(),
        }),
    }
}

/// The decision at input `x`: the index of the largest output, **a tie going to the lowest
/// index** (NB §1.1).
pub fn decide<S: Scalar>(net: &Network<S>, x: &[S]) -> Result<usize, Error> {
    let out = forward(net, x)?;
    let mut best = 0;
    for (i, v) in out.iter().enumerate().skip(1) {
        if v > &out[best] {
            best = i;
        }
    }
    Ok(best)
}

/// The decision at input `x`, or an abstention: the index of the largest output when it leads
/// every other output by more than `margin`, and `None` otherwise, so a tie always abstains. When
/// it answers, it answers as [`decide`] does. Raising the margin never turns an abstention into
/// an answer. Refused with `OutsideDomain` for a negative margin, a network with one output, and
/// interval mode.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::{decide_or_abstain, Mode};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
///
/// // Two outputs, x and −x.
/// let net = parse("arch 1-2 linear\nL1.W[:, :] = [1, -1]\nL1.b[:] = [0, 0]")?;
/// let r = Rational::integer;
/// assert_eq!(decide_or_abstain(&net, &[r(3)], &r(1), Mode::Exact)?, Some(0));
/// // A lead of 6 is not more than a margin of 10, and a tie always abstains.
/// assert_eq!(decide_or_abstain(&net, &[r(3)], &r(10), Mode::Exact)?, None);
/// assert_eq!(decide_or_abstain(&net, &[r(0)], &r(1), Mode::Exact)?, None);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn decide_or_abstain(
    net: &Network<Rational>,
    x: &[Rational],
    margin: &Rational,
    mode: Mode,
) -> Result<Option<usize>, Error> {
    const OP: &str = "a decision that may abstain";
    let refuse = |reason: String| Error::OutsideDomain {
        operation: OP,
        reason,
    };
    if *margin < Rational::ZERO {
        return Err(refuse(format!(
            "a margin of {margin}; a margin is at least 0"
        )));
    }
    let outputs = net.layers().last().map_or(0, Layer::rows);
    if outputs < 2 {
        return Err(refuse(format!(
            "the network gives {}, and a margin needs a second",
            amount(outputs, "output")
        )));
    }
    match mode {
        Mode::Exact => {
            let out = forward(net, x)?;
            let (best, second) = leaders(&out);
            Ok((out[best].checked_sub(&out[second])? > *margin).then_some(best))
        }
        Mode::Float => {
            let x: Vec<Float> = x.iter().map(|v| Float(v.to_f64())).collect();
            let out = forward(&to_float(net), &x)?;
            let (best, second) = leaders(&out);
            Ok((out[best].0 - out[second].0 > margin.to_f64()).then_some(best))
        }
        Mode::Interval(_) => Err(refuse(
            "intervals bound the outputs and may overlap, so they decide nothing".into(),
        )),
    }
}

/// The decision at input `x` among the outputs `legal`, the indices of the outputs allowed
/// there, or an abstention. With none legal it abstains, and with one it gives that one,
/// whatever the margin. With more, it gives the largest legal output when it leads every other
/// legal output by more than `margin`, and `None` otherwise, so a tie among them abstains and
/// the outputs that are not legal count for nothing. With every output legal it is
/// [`decide_or_abstain`]. The network is run whatever is legal, so what [`forward`] refuses is
/// refused alike. Refused with `OutsideDomain` for a negative margin, an index past the
/// outputs, an index given twice, and interval mode.
pub fn decide_or_abstain_among(
    net: &Network<Rational>,
    x: &[Rational],
    legal: &[usize],
    margin: &Rational,
    mode: Mode,
) -> Result<Option<usize>, Error> {
    const OP: &str = "a decision among the legal outputs";
    let refuse = |reason: String| Error::OutsideDomain {
        operation: OP,
        reason,
    };
    if *margin < Rational::ZERO {
        return Err(refuse(format!(
            "a margin of {margin}; a margin is at least 0"
        )));
    }
    let outputs = net.layers().last().map_or(0, Layer::rows);
    let mut seen = vec![false; outputs];
    for &i in legal {
        match seen.get_mut(i) {
            None => {
                return Err(refuse(format!(
                    "output {i} is legal, and the network gives {}",
                    amount(outputs, "output")
                )))
            }
            Some(true) => return Err(refuse(format!("output {i} is legal twice"))),
            Some(s) => *s = true,
        }
    }
    match mode {
        Mode::Exact => {
            let out = forward(net, x)?;
            let pick: Vec<&Rational> = legal.iter().map(|&i| &out[i]).collect();
            if pick.len() < 2 {
                return Ok(legal.first().copied());
            }
            let (best, second) = leaders(&pick);
            Ok((pick[best].checked_sub(pick[second])? > *margin).then_some(legal[best]))
        }
        Mode::Float => {
            let x: Vec<Float> = x.iter().map(|v| Float(v.to_f64())).collect();
            let out = forward(&to_float(net), &x)?;
            let pick: Vec<f64> = legal.iter().map(|&i| out[i].0).collect();
            if pick.len() < 2 {
                return Ok(legal.first().copied());
            }
            let (best, second) = leaders(&pick);
            Ok((pick[best] - pick[second] > margin.to_f64()).then_some(legal[best]))
        }
        Mode::Interval(_) => Err(refuse(
            "intervals bound the outputs and may overlap, so they decide nothing".into(),
        )),
    }
}

/// The indices of the largest of two or more values, a tie going to the lowest, and of the
/// largest of the rest.
fn leaders<T: PartialOrd>(out: &[T]) -> (usize, usize) {
    let mut best = 0;
    for (i, v) in out.iter().enumerate().skip(1) {
        if v > &out[best] {
            best = i;
        }
    }
    let mut second = usize::from(best == 0);
    for (i, v) in out.iter().enumerate() {
        if i != best && v > &out[second] {
            second = i;
        }
    }
    (best, second)
}

/// How [`evaluate`] computes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Exact rationals: a tanh layer is refused.
    Exact,
    /// `f64`, with the crate's own `tanh`.
    Float,
    /// Outward-rounded intervals, every weight widened to `[w − radius, w + radius]`.
    Interval(Rational),
}

impl Mode {
    /// The mode with this name: `exact`, `float`, or `interval` with a radius of at least 0
    /// (0 when none is given). Only interval mode takes a radius.
    pub fn named(name: &str, radius: Option<Rational>) -> Result<Self, Error> {
        let refuse = |reason: String| Error::OutsideDomain {
            operation: "the forward pass",
            reason,
        };
        match (name, radius) {
            ("exact", None) => Ok(Self::Exact),
            ("float", None) => Ok(Self::Float),
            ("interval", r) => {
                let r = r.unwrap_or(Rational::ZERO);
                if r < Rational::ZERO {
                    return Err(refuse(format!("a radius of {r}; a radius is at least 0")));
                }
                Ok(Self::Interval(r))
            }
            ("exact" | "float", Some(_)) => Err(refuse(format!("mode {name:?} takes no radius"))),
            _ => Err(refuse(format!(
                "there is no mode {name:?}; the modes are \"exact\", \"float\" and \"interval\""
            ))),
        }
    }
}

impl std::str::FromStr for Mode {
    type Err = Error;

    /// `exact`, `float` or `interval` (radius 0).
    fn from_str(name: &str) -> Result<Self, Error> {
        Self::named(name, None)
    }
}

/// The outputs of [`evaluate`], in the number type of its mode.
#[derive(Clone, Debug, PartialEq)]
pub enum Outputs {
    /// Exact outputs.
    Exact(Vec<Rational>),
    /// `f64` outputs.
    Float(Vec<f64>),
    /// Intervals that contain the exact output of every network within the radius.
    Interval(Vec<Interval>),
}

/// The forward pass of an exact network in a mode: exactly; in `f64` on doubles of its weights and
/// input, each by [`Rational::to_f64`], within three units in the last place of its exact value
/// and the nearest where its numerator and denominator are below `2^53` (`f64_of` and
/// `nearest_f64_of` of `ground::wide` give the nearest double); or in intervals that contain every
/// exact output of the networks whose weights lie within the radius of these.
pub fn evaluate(net: &Network<Rational>, x: &[Rational], mode: Mode) -> Result<Outputs, Error> {
    match mode {
        Mode::Exact => forward(net, x).map(Outputs::Exact),
        Mode::Float => {
            let x: Vec<Float> = x.iter().map(|v| Float(v.to_f64())).collect();
            let out = forward(&to_float(net), &x)?;
            Ok(Outputs::Float(out.into_iter().map(|v| v.0).collect()))
        }
        Mode::Interval(radius) => {
            let mut layers = Vec::with_capacity(net.layers.len());
            for l in &net.layers {
                let widen = |w: &Rational| Interval::around(w, &radius);
                layers.push(Layer::checked(
                    l.name.clone(),
                    l.rows,
                    l.cols,
                    l.w.try_map(widen)?,
                    l.b.iter().map(widen).collect::<Result<_, _>>()?,
                    l.act,
                )?);
            }
            let x: Vec<Interval> = x.iter().map(Interval::of).collect();
            forward(&Network::new(layers)?, &x).map(Outputs::Interval)
        }
    }
}

/// Every point of a domain, first input slowest, as `itertools.product` orders them. The domain
/// gives each of the `inputs` inputs a non-empty list of values, and the number of points must
/// fit in `usize`.
pub fn grid(domain: &[Vec<Rational>], inputs: usize) -> Result<Vec<Vec<Rational>>, Error> {
    let refuse = |reason: String| Error::OutsideDomain {
        operation: "a table",
        reason,
    };
    if domain.len() != inputs {
        return Err(refuse(format!(
            "the domain gives {} and the network reads {inputs}",
            amount(domain.len(), "input")
        )));
    }
    if let Some(i) = domain.iter().position(Vec::is_empty) {
        return Err(refuse(format!("input {i} has no values")));
    }
    let count = domain
        .iter()
        .try_fold(1usize, |n, v| n.checked_mul(v.len()))
        .ok_or(Error::Overflow {
            operation: "a table",
        })?;
    let mut out = Vec::with_capacity(count);
    let mut at = vec![0usize; domain.len()];
    loop {
        out.push(at.iter().zip(domain).map(|(&i, v)| v[i]).collect());
        let mut k = domain.len();
        loop {
            if k == 0 {
                return Ok(out);
            }
            k -= 1;
            at[k] += 1;
            if at[k] < domain[k].len() {
                break;
            }
            at[k] = 0;
        }
    }
}

/// The exact network as `f64` weights, each a double within three units in the last place of
/// its exact value, and the nearest where its numerator and denominator are below `2^53` (see
/// [`Rational::to_f64`]).
pub fn to_float(net: &Network<Rational>) -> Network<Float> {
    net.map(|r| Float(r.to_f64()))
}

/// The bound below which `f64` holds every whole number and computes on whole numbers exactly:
/// 2⁵³. A sum or product of whole numbers whose magnitude is below it is never rounded.
pub const EXACT_IN_F64: u128 = 1 << 53;

/// A network scaled to whole weights (NET-SCALED): exact fractions at integer speed.
///
/// relu(c·z) = c·relu(z) for c > 0, and a linear layer passes c through likewise, so a network of
/// relu and linear layers is the same function up to one constant when each layer is multiplied
/// by a positive number. [`scaled`] takes the inputs to whole numbers by `D` (the input scale)
/// and multiplies layer ℓ by the lcm `d_ℓ` of the denominators of its `W` and of `c_{ℓ−1}·b`,
/// where `c_0 = D` and `c_ℓ = c_{ℓ−1}·d_ℓ`. Every weight of the result is then whole, and at
/// every point
///
/// ```text
/// whole(D·x) = C · net(x),   C = c_L
/// ```
///
/// Over the box the domain spans, every unit's magnitude is at most `Σ |W'| · bound + |b'|`,
/// layer by layer, and every product and partial sum of a unit is at most its row's sum, so
/// when the largest of them, the inputs and the weights is below [`EXACT_IN_F64`], `f64`
/// computes the whole network with no rounding, and [`Scaled::forward`] gives `net(x)` exactly
/// at the speed of floats.
#[derive(Clone, Debug, PartialEq)]
pub struct Scaled {
    whole: Network<Rational>,
    float: Network<Float>,
    input: Rational,
    scale: Rational,
    reach: Vec<u128>,
    bound: u128,
}

fn lcm(a: i128, b: i128) -> Result<i128, Error> {
    let (mut x, mut y) = (a.unsigned_abs(), b.unsigned_abs());
    while y != 0 {
        (x, y) = (y, x % y);
    }
    let g = i128::try_from(x).map_err(|_| Error::Overflow {
        operation: OP_SCALED,
    })?;
    (a / g)
        .checked_mul(b)
        .map(i128::abs)
        .ok_or(Error::Overflow {
            operation: OP_SCALED,
        })
}

const OP_SCALED: &str = "a scaled network";

/// `net` scaled to whole weights over `domain`, each input's list of values (NET-SCALED; see
/// [`Scaled`]). Refused with `OutsideDomain`: a tanh layer, since tanh(c·z) is not c·tanh(z), and
/// a domain that does not give each input a non-empty list of values. A scale or a weight past
/// `i128` is `Overflow`. A bound past `u128` is kept as `u128::MAX`: the network is then scaled,
/// and only its `f64` path is refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::{forward, scaled};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
///
/// let net = parse("arch 2-1 linear\nL1.W[:, :] = [1/2, 1/3]\nL1.b[:] = [1/6]")?;
/// let r = Rational::integer;
/// let domain = [vec![r(0), r(1), r(2)], vec![r(0), r(1), r(2)]];
/// let whole = scaled(&net, &domain)?;
/// // Computed in whole numbers, it gives the network's own outputs.
/// for x in [[r(0), r(0)], [r(1), r(2)], [r(2), r(1)]] {
///     assert_eq!(whole.forward(&x)?, forward(&net, &x)?);
/// }
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn scaled(net: &Network<Rational>, domain: &[Vec<Rational>]) -> Result<Scaled, Error> {
    let refuse = |reason: String| Error::OutsideDomain {
        operation: OP_SCALED,
        reason,
    };
    let inputs = net.layers[0].cols;
    if domain.len() != inputs || domain.iter().any(Vec::is_empty) {
        return Err(refuse(format!(
            "the network reads {}, and the domain must give each a non-empty list of values",
            amount(inputs, "input")
        )));
    }
    if let Some(l) = net.layers.iter().find(|l| l.act == Act::Tanh) {
        return Err(refuse(format!(
            "{} is tanh, and tanh(c·z) is not c·tanh(z), so it cannot be scaled",
            l.name
        )));
    }
    let mut input = 1;
    for v in domain.iter().flatten() {
        input = lcm(input, v.denominator())?;
    }
    let input = Rational::integer(input);
    let mut reach = Vec::with_capacity(inputs);
    for values in domain {
        let mut most = 0u128;
        for v in values {
            most = most.max(v.checked_mul(&input)?.numerator().unsigned_abs());
        }
        reach.push(most);
    }
    let mut bound = reach.iter().copied().max().unwrap_or(0);
    let mut below = reach.clone();
    let mut c = input;
    let mut layers = Vec::with_capacity(net.layers.len());
    for l in &net.layers {
        let mut d = 1;
        for w in l.w_iter() {
            d = lcm(d, w.denominator())?;
        }
        for b in &l.b {
            d = lcm(d, b.checked_mul(&c)?.denominator())?;
        }
        let d = Rational::integer(d);
        let w = l.w.try_map(|v| v.checked_mul(&d))?;
        let cd = c.checked_mul(&d)?;
        let b =
            l.b.iter()
                .map(|v| v.checked_mul(&cd))
                .collect::<Result<Vec<_>, _>>()?;
        let mut next = Vec::with_capacity(l.rows);
        for (i, bi) in b.iter().enumerate() {
            let mut sum = bi.numerator().unsigned_abs();
            bound = bound.max(sum);
            for (wij, h) in w.range(i * l.cols, (i + 1) * l.cols).zip(&below) {
                let m = wij.numerator().unsigned_abs();
                bound = bound.max(m);
                sum = sum.saturating_add(m.saturating_mul(*h));
            }
            bound = bound.max(sum);
            next.push(sum);
        }
        below = next;
        c = cd;
        layers.push(Layer::checked(l.name.clone(), l.rows, l.cols, w, b, l.act)?);
    }
    let whole = Network::new(layers)?;
    Ok(Scaled {
        float: to_float(&whole),
        whole,
        input,
        scale: c,
        reach,
        bound,
    })
}

impl Scaled {
    /// The network with whole weights: at every point, `C` times the given one's outputs at
    /// `x / D`.
    pub const fn network(&self) -> &Network<Rational> {
        &self.whole
    }

    /// `C`, the outputs' scale.
    pub const fn scale(&self) -> Rational {
        self.scale
    }

    /// `D`, the inputs' scale: the lcm of the domain's denominators, 1 for whole inputs.
    pub const fn input_scale(&self) -> Rational {
        self.input
    }

    /// The largest magnitude any weight, input, product or partial sum reaches over the domain's
    /// box, in the whole network's units; `u128::MAX` when it is larger.
    pub const fn bound(&self) -> u128 {
        self.bound
    }

    /// Whether the bound is below [`EXACT_IN_F64`], so that `f64` computes the whole network
    /// exactly over the box.
    pub const fn exact(&self) -> bool {
        self.bound < EXACT_IN_F64
    }

    /// The given network's outputs at `x`, exactly, computed in `f64` on the whole network.
    /// Refused with `InexactRefused` when the bound is not below 2⁵³, and with `OutsideDomain`
    /// for a point of another length, or with a value that `D` does not make whole or that lies
    /// past the box's magnitude.
    pub fn forward(&self, x: &[Rational]) -> Result<Vec<Rational>, Error> {
        if !self.exact() {
            return Err(Error::InexactRefused {
                operation: "a scaled network's f64 path, whose bound reaches 2⁵³",
            });
        }
        let refuse = |reason: String| Error::OutsideDomain {
            operation: "a scaled network's forward pass",
            reason,
        };
        if x.len() != self.reach.len() {
            return Err(refuse(format!(
                "the network reads {}, and the point holds {}",
                amount(self.reach.len(), "input"),
                amount(x.len(), "value")
            )));
        }
        let mut point = Vec::with_capacity(x.len());
        for (k, (v, reach)) in x.iter().zip(&self.reach).enumerate() {
            let w = v.checked_mul(&self.input)?;
            if w.denominator() != 1 || w.numerator().unsigned_abs() > *reach {
                return Err(refuse(format!(
                    "x[{k}] = {v} lies off the domain the bound was proved on"
                )));
            }
            point.push(Float(w.to_f64()));
        }
        forward(&self.float, &point)?
            .into_iter()
            .map(|y| Rational::from_f64(y.0)?.checked_div(&self.scale))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|&n| Rational::integer(n)).collect()
    }

    /// The 1-2-1-2 reference network of NB §10.2.
    fn d1() -> Network<Rational> {
        Network::new(vec![
            Layer::new("L1", 2, 1, ints(&[1, 1]), ints(&[-10, -11]), Act::Relu).unwrap(),
            Layer::new("L2", 1, 2, ints(&[1, -1]), ints(&[0]), Act::Relu).unwrap(),
            Layer::new("L3", 2, 1, ints(&[0, 2]), ints(&[1, 0]), Act::Linear).unwrap(),
        ])
        .unwrap()
    }

    #[test]
    fn a_layer_is_found_by_its_name_and_keeps_its_activation() {
        assert_eq!(default_names(3), ["L1", "L2", "L3"]);
        assert!(default_names(0).is_empty());
        for name in ["L1", "L12", "L2a", "L10bc"] {
            assert!(is_layer_name(name), "{name}");
        }
        for name in ["", "L", "L0", "L01", "l1", "M1", "L1A", "L1_", "La"] {
            assert!(!is_layer_name(name), "{name}");
        }
        assert_eq!(
            ["relu", "tanh", "linear", "Relu", "sigmoid"].map(Act::from_name),
            [
                Some(Act::Relu),
                Some(Act::Tanh),
                Some(Act::Linear),
                None,
                None
            ]
        );
        let net = d1();
        let acts: Vec<Act> = net.layers().iter().map(Layer::act).collect();
        assert_eq!(acts, [Act::Relu, Act::Relu, Act::Linear]);
        assert_eq!(
            ["L1", "L3", "L4", "l1"].map(|n| net.layer_index(n)),
            [Some(0), Some(2), None, None]
        );
    }

    #[test]
    fn the_float_copy_keeps_the_shape_and_each_double_exactly() {
        let exact = Network::new(vec![
            Layer::new(
                "L1",
                2,
                1,
                vec![q(1, 2), q(-3, 4)],
                ints(&[5, -7]),
                Act::Relu,
            )
            .unwrap(),
            Layer::new(
                "L2",
                1,
                2,
                vec![q(1, 8), q(1024, 1)],
                ints(&[0]),
                Act::Linear,
            )
            .unwrap(),
        ])
        .unwrap();
        let float = to_float(&exact);
        assert_eq!(float.names(), exact.names());
        let l1 = &float.layers()[0];
        assert_eq!(
            (l1.act(), l1.w(0, 0).0, l1.w(1, 0).0, l1.b(1).0),
            (Act::Relu, 0.5, -0.75, -7.0)
        );
        assert_eq!(
            (float.layers()[1].w(0, 0).0, float.layers()[1].w(0, 1).0),
            (0.125, 1024.0)
        );
        assert_eq!(to_float(&d1()).len(), d1().len());
    }

    #[test]
    fn forward_and_decide_on_the_reference_network() {
        let net = d1();
        let cases: [(Rational, [i128; 2], usize); 6] = [
            (q(0, 1), [1, 0], 0),
            (q(10, 1), [1, 0], 0),
            (q(21, 2), [1, 1], 0), // a tie: the lowest index wins
            (q(11, 1), [1, 2], 1),
            (q(12, 1), [1, 2], 1),
            (q(-5, 1), [1, 0], 0),
        ];
        for (x, out, d) in cases {
            assert_eq!(forward(&net, &[x]).unwrap(), ints(&out), "x = {x}");
            assert_eq!(decide(&net, &[x]).unwrap(), d, "x = {x}");
        }
    }

    #[test]
    fn a_wrong_input_width_is_refused() {
        let e = forward(&d1(), &ints(&[1, 2])).unwrap_err();
        assert_eq!(e.name(), "OutsideDomain");
    }

    #[test]
    fn exact_mode_refuses_tanh() {
        let net = Network::<Rational>::zeros(&[1, 3, 1], &[Act::Tanh, Act::Linear]).unwrap();
        assert_eq!(
            forward(&net, &ints(&[1])).unwrap_err().name(),
            "InexactRefused"
        );
    }

    #[test]
    fn shapes_must_chain_and_names_must_differ() {
        let l1 = Layer::new("L1", 2, 1, ints(&[1, 1]), ints(&[0, 0]), Act::Relu).unwrap();
        let bad = Layer::new("L2", 1, 3, ints(&[1, 1, 1]), ints(&[0]), Act::Linear).unwrap();
        assert_eq!(
            Network::new(vec![l1.clone(), bad]).unwrap_err().name(),
            "OutsideDomain"
        );
        let same = Layer::new("L1", 1, 2, ints(&[1, 1]), ints(&[0]), Act::Linear).unwrap();
        assert_eq!(
            Network::new(vec![l1, same]).unwrap_err().name(),
            "OutsideDomain"
        );
        assert_eq!(
            Network::<Rational>::new(vec![]).unwrap_err().name(),
            "OutsideDomain"
        );
        assert!(Layer::new("L1", 2, 1, ints(&[1]), ints(&[0, 0]), Act::Relu).is_err());
    }

    #[test]
    fn addresses_read_and_write_one_weight() {
        let mut net = d1();
        let a = Address {
            layer: "L3".into(),
            place: Place::W { row: 1, col: 0 },
        };
        assert_eq!(a.to_string(), "L3.W[1, 0]");
        assert_eq!(*net.get(&a).unwrap(), Rational::integer(2));
        net.set(&a, Rational::integer(5)).unwrap();
        assert_eq!(*net.get(&a).unwrap(), Rational::integer(5));
        let outside = Address {
            layer: "L3".into(),
            place: Place::B { row: 2 },
        };
        assert_eq!(net.get(&outside).unwrap_err().name(), "OutsideDomain");
        assert_eq!(d1().len(), 4 + 3 + 4);
        assert_eq!(d1().widths(), [1, 2, 1, 2]);
    }

    #[test]
    fn weights_are_listed_layer_by_layer_w_then_b() {
        let w = d1().weights();
        assert_eq!(w, ints(&[1, 1, -10, -11, 1, -1, 0, 0, 2, 1, 0]));
        assert!(d1()
            .zeros_like()
            .weights()
            .iter()
            .all(|v| *v == Rational::ZERO));
    }

    #[test]
    fn a_random_network_is_fixed_by_its_seed_and_its_units_are_distinct() {
        use crate::ground::seed::Seed;
        let a = Network::random(&[3, 4, 4, 2], Seed(20261204), None, None, None).unwrap();
        let b = Network::random(&[3, 4, 4, 2], Seed(20261204), None, None, None).unwrap();
        let c = Network::random(&[3, 4, 4, 2], Seed(20261205), None, None, None).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert_eq!(a.acts(), [Act::Relu, Act::Relu, Act::Linear]);
        assert!(a.weights().iter().all(|v| *v != Rational::ZERO));
        for l in a.layers() {
            let rows: Vec<Vec<Rational>> = (0..l.rows())
                .map(|r| {
                    let mut v = l.w_all()[r * l.cols()..(r + 1) * l.cols()].to_vec();
                    v.push(*l.b(r));
                    v
                })
                .collect();
            for i in 0..rows.len() {
                assert!(!rows[..i].contains(&rows[i]));
            }
        }
        // Two values give at most 2^2 = 4 distinct rows of one input: five units are refused.
        let one = [1i128];
        let two = [1i128, 2];
        let e = Network::random(&[1, 5], Seed(1), Some(&two), Some(&one), None).unwrap_err();
        assert_eq!(e.name(), "OutsideDomain");
        let sevenths = Network::random(
            &[3, 4, 2],
            Seed(20261204),
            Some(&[-6, -5, -4, -3, -2, -1, 1, 2, 3, 4, 5, 6]),
            Some(&[7]),
            None,
        )
        .unwrap();
        assert!(sevenths.weights().iter().all(|v| v.denominator() == 7));
    }

    #[test]
    fn random_units_are_distinct_by_value_not_by_draw() {
        use crate::ground::seed::Seed;
        use crate::ground::text::{render, Digits, Layout};
        // 2/2 and 1/1 are one value: rows compare by value, so no two units below are equal.
        let pair = [1i128, 2];
        let net = Network::random(&[1, 6], Seed(0), Some(&pair), Some(&pair), None).unwrap();
        assert_eq!(
            render(&net, Layout::Dense, Digits::Exact),
            "arch 1-6 linear\nL1.W[:, :] = [1/2, 1, 2, 1, 2, 1/2]\nL1.b[:] = [1, 1, 1, 2, 2, 1/2]"
        );
        // {1, 2}/{1, 2} has 3 values, so at most 3^2 = 9 distinct units of one input.
        let nine = Network::random(&[1, 9], Seed(0), Some(&pair), Some(&pair), None).unwrap();
        assert_eq!(nine.widths(), vec![1, 9]);
        match Network::random(&[1, 10], Seed(0), Some(&pair), Some(&pair), None) {
            Err(Error::OutsideDomain { reason, .. }) => {
                assert!(reason.contains("3 distinct values cannot give 10 distinct units"))
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn wide_layers_and_long_lists_draw_the_networks_they_drew_before() {
        // Each digest is the SHA-256 of the network's text as 0.8.6 drew it, before a layer of
        // more than `COMPARE_EACH` units found its kept units by key and the values were counted
        // only up to the widest layer's units (0.8.7).
        use crate::ground::seed::Seed;
        use crate::ground::text::{hex, render, sha256, Digits, Layout};
        let long: Vec<i128> = (-2000..=2000).filter(|&n| n != 0).collect();
        let forty: Vec<i128> = (1..=40).collect();
        let twelve: Vec<i128> = (1..=12).collect();
        let ends = [i128::MIN, i128::MAX, -1, 1];
        type Case<'a> = (&'a [usize], &'a [i128], &'a [i128], &'a str);
        let cases: [Case; 6] = [
            // Every one of the 5^3 units of two inputs, so the last draws are mostly drawn again.
            (
                &[2, 125, 1],
                &[1, 2, 3, 4, 5],
                &[1],
                "1a4f1fc8d7056d2e35c43b68d72c9e6d4e1a25764ba7b84853018936d05d0f2a",
            ),
            // Units of ten values keyed by eight: about four kept units a key, walked in chains.
            (
                &[9, 1000, 1],
                &[1, 2],
                &[1],
                "c9c3d288ae998b267bad0593fc919a4dcd57a7bfba0e2ea13d77e56b4ddbf71f",
            ),
            // 2/2 is 1, so {1, 2}/{1, 2} is three values and every one of the 3^4 units is drawn.
            (
                &[3, 81, 1],
                &[1, 2],
                &[1, 2],
                "e23197b7b58096f42b3a679d453f3d6b6b2ed8c387c02b7882e054755e35fc64",
            ),
            // Every one of the 12^2 units: the count stops at the widest layer, not before it.
            (
                &[1, 144],
                &twelve,
                &[1],
                "706b7a17fc8a0a489cdb8f4ead1489fe595ea37f742d2405822d50e7ccbe9a91",
            ),
            // One unit a layer: one value is enough, so 160,000 pairs are not all counted.
            (
                &[1, 1, 1],
                &long,
                &forty,
                "48bbc385f1621e8c639de4d0acd61dddc087d92ba8b978bd95a2ec6f844dba80",
            ),
            // The ends of i128 in a keyed layer.
            (
                &[2, 100, 1],
                &ends,
                &[1, i128::MAX],
                "35973b7b0c8f7c0e053a097f911c36e0293720d30da6ecd04dd00ee0cffbeb2d",
            ),
        ];
        for (widths, nums, dens, digest) in cases {
            let net =
                Network::random(widths, Seed(20261220), Some(nums), Some(dens), None).unwrap();
            let text = render(&net, Layout::Dense, Digits::Exact);
            assert_eq!(hex(&sha256(text.as_bytes())), digest, "{widths:?}");
            for l in net.layers() {
                let mut units: Vec<Vec<Rational>> = (0..l.rows())
                    .map(|r| (0..l.cols()).map(|c| *l.w(r, c)).chain([*l.b(r)]).collect())
                    .collect();
                units.sort();
                units.dedup();
                assert_eq!(units.len(), l.rows(), "{widths:?}");
            }
        }
        assert_eq!(
            refused(
                Network::random(&[1, 145], Seed(20261220), Some(&twelve), Some(&[1]), None),
                "a random network"
            ),
            "12 distinct values cannot give 145 distinct units of 1 input"
        );
    }

    /// The reason of an `OutsideDomain` refusal by `operation`; anything else fails the test.
    fn refused<T: std::fmt::Debug>(result: Result<T, Error>, operation: &str) -> String {
        match result {
            Err(Error::OutsideDomain {
                operation: op,
                reason,
            }) if op == operation => reason,
            other => panic!("{other:?}"),
        }
    }

    fn zero_layer(name: &str, rows: usize, cols: usize) -> Layer<Rational> {
        let (w, b) = (vec![0; rows * cols], vec![0; rows]);
        Layer::new(name, rows, cols, ints(&w), ints(&b), Act::Linear).unwrap()
    }

    #[test]
    fn an_activation_is_relu_tanh_or_linear() {
        assert_eq!("tanh".parse::<Act>(), Ok(Act::Tanh));
        assert_eq!(
            refused("sigmoid".parse::<Act>(), "an activation"),
            "there is no activation \"sigmoid\"; they are relu, tanh and linear"
        );
    }

    #[test]
    fn a_layer_is_refused_unless_its_counts_fit_its_shape() {
        let layer = |rows: usize, cols: usize, w: &[i128], b: &[i128]| {
            refused(
                Layer::new("L1", rows, cols, ints(w), ints(b), Act::Relu),
                "a layer",
            )
        };
        assert_eq!(
            layer(0, 2, &[], &[]),
            "L1 is 0×2: a layer needs a unit and an input"
        );
        assert_eq!(layer(1, 2, &[1], &[0]), "L1.W has 1 value for 2 places");
        assert_eq!(layer(2, 1, &[1, 1], &[0]), "L1.b has 1 value for 2 places");
    }

    #[test]
    fn a_network_is_refused_unless_its_layers_are_named_once_and_meet() {
        let network = |layers| refused(Network::new(layers), "a network");
        assert_eq!(network(vec![]), "it has no layers");
        assert_eq!(
            network(vec![zero_layer("x1", 1, 1)]),
            "\"x1\" is not a layer name: a name is L, a whole number from 1, then lowercase letters"
        );
        assert_eq!(
            network(vec![zero_layer("L1", 1, 1), zero_layer("L2", 1, 2)]),
            "L2 reads 2 inputs, but L1 has 1 unit"
        );
        assert_eq!(
            network(vec![zero_layer("L1", 1, 1), zero_layer("L1", 1, 1)]),
            "two layers are named L1"
        );
        assert_eq!(
            refused(d1().renamed(&["L1".into()]), "a network"),
            "1 name for 3 layers"
        );
    }

    #[test]
    fn a_missing_layer_has_no_weights_and_no_addresses() {
        let net = d1();
        assert_eq!(net.weights_of(None).unwrap(), net.weights());
        assert_eq!(
            refused(net.weights_of(Some("L9")), "a layer's weights"),
            "there is no layer L9"
        );
        let nowhere = Address {
            layer: "L9".into(),
            place: Place::B { row: 0 },
        };
        assert_eq!(
            refused(net.get(&nowhere), "an address"),
            "there is no layer L9"
        );
    }

    #[test]
    fn zeros_and_random_networks_refuse_what_they_cannot_build() {
        use crate::ground::seed::Seed;
        assert_eq!(
            refused(
                Network::<Rational>::zeros(&[2, 3, 1], &[Act::Relu]),
                "a network"
            ),
            "the widths [2, 3, 1] take 2 activations, not 1"
        );
        let random = |nums: &[i128], dens: &[i128]| {
            let net = Network::random(&[1, 1], Seed(0), Some(nums), Some(dens), None);
            refused(net, "a random network")
        };
        assert_eq!(
            random(&[], &[1]),
            "it needs at least one numerator and one denominator"
        );
        assert_eq!(
            random(&[1], &[0]),
            "a denominator of 0; denominators are at least 1"
        );
    }

    #[test]
    fn float_decides_as_exact_does_and_intervals_decide_nothing() {
        let net = d1();
        let mut seen = Vec::new();
        for quarter in 36..=48 {
            let x = [q(quarter, 4)];
            let exact = decide_in(&net, &x, Mode::Exact).unwrap();
            assert_eq!(decide_in(&net, &x, Mode::Float).unwrap(), exact, "{}", x[0]);
            seen.push(exact);
        }
        // Output 1 is 2·relu(relu(x − 10) − relu(x − 11)) against output 0's 1: the tie at
        // x = 10.5 goes to output 0, and output 1 wins above it.
        assert_eq!(seen, [[0; 7].as_slice(), &[1; 6]].concat());
        assert_eq!(
            refused(
                decide_in(&net, &[Rational::ONE], Mode::Interval(Rational::ZERO)),
                "a decision"
            ),
            "intervals bound the outputs and may overlap, so they decide nothing"
        );
    }

    #[test]
    fn it_answers_as_decide_does_or_abstains_within_the_margin() {
        // Between 10 and 11 the outputs are [1, 2(x − 10)]: at 10.25 output 0 leads by 1/2, at
        // 10.5 they tie, and at 10.75 output 1 leads by 1/2.
        let net = d1();
        let margins = [q(0, 1), q(1, 4), q(1, 2), q(1, 1), q(2, 1)];
        let cases: [(Rational, [Option<usize>; 5]); 4] = [
            (q(41, 4), [Some(0), Some(0), None, None, None]),
            (q(21, 2), [None, None, None, None, None]),
            (q(43, 4), [Some(1), Some(1), None, None, None]),
            (q(12, 1), [Some(1), Some(1), Some(1), None, None]),
        ];
        for (x, answers) in cases {
            for mode in [Mode::Exact, Mode::Float] {
                let got: Vec<Option<usize>> = margins
                    .iter()
                    .map(|m| decide_or_abstain(&net, &[x], m, mode).unwrap())
                    .collect();
                assert_eq!(got, answers, "x = {x}, {mode:?}");
                for a in got.iter().flatten() {
                    assert_eq!(*a, decide(&net, &[x]).unwrap(), "x = {x}");
                }
            }
        }
    }

    #[test]
    fn what_deciding_or_abstaining_refuses() {
        const OP: &str = "a decision that may abstain";
        let net = d1();
        let one = [Rational::ONE];
        assert_eq!(
            refused(decide_or_abstain(&net, &one, &q(-1, 2), Mode::Exact), OP),
            "a margin of -1/2; a margin is at least 0"
        );
        assert_eq!(
            refused(
                decide_or_abstain(&net, &one, &Rational::ZERO, Mode::Interval(Rational::ZERO)),
                OP
            ),
            "intervals bound the outputs and may overlap, so they decide nothing"
        );
        let single = Network::new(vec![Layer::new(
            "L1",
            1,
            1,
            ints(&[1]),
            ints(&[0]),
            Act::Linear,
        )
        .unwrap()])
        .unwrap();
        assert_eq!(
            refused(
                decide_or_abstain(&single, &one, &Rational::ZERO, Mode::Exact),
                OP
            ),
            "the network gives 1 output, and a margin needs a second"
        );
        let e = decide_or_abstain(&net, &ints(&[1, 2]), &Rational::ZERO, Mode::Exact).unwrap_err();
        assert_eq!(e.name(), "OutsideDomain");
    }

    #[test]
    fn deciding_among_the_legal_outputs_decides_only_among_them() {
        // One input, and the outputs [x, 2, 3 − x].
        let net = Network::new(vec![Layer::new(
            "L1",
            3,
            1,
            ints(&[1, 0, -1]),
            ints(&[0, 2, 3]),
            Act::Linear,
        )
        .unwrap()])
        .unwrap();
        let zero = Rational::ZERO;
        for mode in [Mode::Exact, Mode::Float] {
            let at = |x: i128, legal: &[usize], m: Rational| {
                decide_or_abstain_among(&net, &[q(x, 1)], legal, &m, mode).unwrap()
            };
            // At 0 the outputs are [0, 2, 3].
            assert_eq!(at(0, &[], zero), None, "{mode:?}");
            assert_eq!(at(0, &[0], q(5, 1)), Some(0), "{mode:?}");
            assert_eq!(at(0, &[0, 1], zero), Some(1), "{mode:?}");
            assert_eq!(at(0, &[1, 0], q(2, 1)), None, "{mode:?}");
            assert_eq!(at(0, &[1, 0], q(3, 2)), Some(1), "{mode:?}");
            assert_eq!(at(0, &[2, 0, 1], zero), Some(2), "{mode:?}");
            // At 1 they are [1, 2, 2]: a tie among the legal abstains, and one outside them
            // does not count.
            assert_eq!(at(1, &[1, 2], zero), None, "{mode:?}");
            assert_eq!(at(1, &[0, 2], zero), Some(2), "{mode:?}");
        }
        // With every output legal it is `decide_or_abstain`.
        let d1 = d1();
        for x in [q(41, 4), q(21, 2), q(43, 4), q(12, 1)] {
            for m in [q(0, 1), q(1, 4), q(1, 2), q(2, 1)] {
                for mode in [Mode::Exact, Mode::Float] {
                    assert_eq!(
                        decide_or_abstain_among(&d1, &[x], &[0, 1], &m, mode),
                        decide_or_abstain(&d1, &[x], &m, mode),
                        "x = {x}, m = {m}, {mode:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn what_deciding_among_the_legal_outputs_refuses() {
        const OP: &str = "a decision among the legal outputs";
        let net = d1();
        let one = [Rational::ONE];
        let zero = Rational::ZERO;
        assert_eq!(
            refused(
                decide_or_abstain_among(&net, &one, &[0], &q(-1, 2), Mode::Exact),
                OP
            ),
            "a margin of -1/2; a margin is at least 0"
        );
        assert_eq!(
            refused(
                decide_or_abstain_among(&net, &one, &[], &zero, Mode::Interval(zero)),
                OP
            ),
            "intervals bound the outputs and may overlap, so they decide nothing"
        );
        assert_eq!(
            refused(
                decide_or_abstain_among(&net, &one, &[0, 2], &zero, Mode::Exact),
                OP
            ),
            "output 2 is legal, and the network gives 2 outputs"
        );
        assert_eq!(
            refused(
                decide_or_abstain_among(&net, &one, &[1, 0, 1], &zero, Mode::Exact),
                OP
            ),
            "output 1 is legal twice"
        );
        // The network is run whatever is legal, so a wrong input is refused with none legal.
        let e = decide_or_abstain_among(&net, &ints(&[1, 2]), &[], &zero, Mode::Exact).unwrap_err();
        assert_eq!(e.name(), "OutsideDomain");
        // One output needs no second when it is the one legal output.
        let single = Network::new(vec![Layer::new(
            "L1",
            1,
            1,
            ints(&[1]),
            ints(&[0]),
            Act::Linear,
        )
        .unwrap()])
        .unwrap();
        for mode in [Mode::Exact, Mode::Float] {
            assert_eq!(
                decide_or_abstain_among(&single, &one, &[0], &zero, mode),
                Ok(Some(0))
            );
            assert_eq!(
                decide_or_abstain_among(&single, &one, &[], &zero, mode),
                Ok(None)
            );
        }
    }

    #[test]
    fn a_mode_is_exact_float_or_interval_and_only_an_interval_has_a_radius() {
        let half = q(1, 2);
        assert_eq!(Mode::named("exact", None), Ok(Mode::Exact));
        assert_eq!("float".parse::<Mode>(), Ok(Mode::Float));
        assert_eq!(
            "interval".parse::<Mode>(),
            Ok(Mode::Interval(Rational::ZERO))
        );
        assert_eq!(
            Mode::named("interval", Some(half)),
            Ok(Mode::Interval(half))
        );
        let named = |name, radius| refused(Mode::named(name, radius), "the forward pass");
        assert_eq!(
            named("interval", Some(q(-1, 2))),
            "a radius of -1/2; a radius is at least 0"
        );
        assert_eq!(named("float", Some(half)), "mode \"float\" takes no radius");
        assert_eq!(
            named("double", None),
            "there is no mode \"double\"; the modes are \"exact\", \"float\" and \"interval\""
        );
    }

    #[test]
    fn a_point_holds_one_value_for_each_input() {
        assert_eq!(
            refused(forward(&d1(), &ints(&[1, 2])), "the forward pass"),
            "the network reads 1 input, and the point holds 2 values"
        );
        assert_eq!(
            refused(grid(&[vec![], vec![]], 1), "a table"),
            "the domain gives 2 inputs and the network reads 1"
        );
        assert_eq!(
            refused(grid(&[vec![], vec![Rational::ONE]], 2), "a table"),
            "input 0 has no values"
        );
    }

    fn frac(v: &[(i128, i128)]) -> Vec<Rational> {
        v.iter().map(|&(n, d)| q(n, d)).collect()
    }

    /// A 2-2-1 network of fractions, relu then linear.
    fn fractions() -> Network<Rational> {
        Network::new(vec![
            Layer::new(
                "L1",
                2,
                2,
                frac(&[(1, 2), (-1, 3), (2, 5), (1, 7)]),
                frac(&[(1, 5), (-1, 4)]),
                Act::Relu,
            )
            .unwrap(),
            Layer::new(
                "L2",
                1,
                2,
                frac(&[(3, 4), (-5, 6)]),
                frac(&[(1, 9)]),
                Act::Linear,
            )
            .unwrap(),
        ])
        .unwrap()
    }

    #[test]
    fn a_scaled_network_has_whole_weights_and_gives_c_times_the_outputs() {
        let domain = vec![frac(&[(0, 1), (1, 2), (1, 1), (3, 2)]), ints(&[-2, 0, 3])];
        for net in [d1(), fractions()] {
            let domain = &domain[..net.layers[0].cols];
            let s = scaled(&net, domain).unwrap();
            assert!(s.network().weights().iter().all(Rational::is_integer));
            assert!(s.exact() && s.scale() > Rational::ZERO);
            for x in grid(domain, domain.len()).unwrap() {
                let at: Vec<Rational> = x
                    .iter()
                    .map(|v| v.checked_mul(&s.input_scale()).unwrap())
                    .collect();
                let want = forward(&net, &x).unwrap();
                let times: Vec<Rational> = want
                    .iter()
                    .map(|v| v.checked_mul(&s.scale()).unwrap())
                    .collect();
                assert_eq!(forward(s.network(), &at).unwrap(), times);
                assert_eq!(s.forward(&x).unwrap(), want);
            }
        }
        let s = scaled(&d1(), &[ints(&[0, 5, 12])]).unwrap();
        assert_eq!(
            (s.scale(), s.input_scale(), s.network()),
            (q(1, 1), q(1, 1), &d1())
        );
        let s = scaled(&fractions(), &domain).unwrap();
        // D = 2; d_1 = lcm(2, 3, 5, 7) = 210, the biases 2/5 and -1/2 adding nothing; d_2 = lcm(4, 6) and
        // 420 · 1/9 = 140/3, so 12. C = 2 · 210 · 12.
        assert_eq!((s.input_scale(), s.scale()), (q(2, 1), q(5040, 1)));
    }

    #[test]
    fn a_scaled_network_refuses_what_its_bound_does_not_hold() {
        let net = fractions();
        let domain = vec![ints(&[0, 1]), ints(&[0, 1])];
        let s = scaled(&net, &domain).unwrap();
        for x in [ints(&[2, 0]), frac(&[(1, 2), (0, 1)]), ints(&[0])] {
            assert_eq!(s.forward(&x).unwrap_err().name(), "OutsideDomain");
        }
        let tanh = Network::new(vec![Layer::new(
            "L1",
            1,
            1,
            ints(&[1]),
            ints(&[0]),
            Act::Tanh,
        )
        .unwrap()])
        .unwrap();
        assert_eq!(
            scaled(&tanh, &[ints(&[0])]).unwrap_err().name(),
            "OutsideDomain"
        );
        for bad in [vec![], vec![ints(&[0]), vec![]]] {
            assert_eq!(scaled(&net, &bad).unwrap_err().name(), "OutsideDomain");
        }
        // 2^27 · 2^27 reaches 2^54: scaled, and its f64 path refused.
        let big = 1i128 << 27;
        let wide = Network::new(vec![Layer::new(
            "L1",
            1,
            1,
            ints(&[big]),
            ints(&[0]),
            Act::Linear,
        )
        .unwrap()])
        .unwrap();
        let s = scaled(&wide, &[ints(&[0, big])]).unwrap();
        assert_eq!((s.bound(), s.exact()), (1u128 << 54, false));
        assert_eq!(s.forward(&ints(&[1])).unwrap_err().name(), "InexactRefused");
        let s = scaled(&wide, &[ints(&[0, big >> 2])]).unwrap();
        assert_eq!((s.bound(), s.exact()), (1u128 << 52, true));
        assert_eq!(s.forward(&ints(&[big >> 2])).unwrap(), ints(&[1 << 52]));
        // Denominators 2^100 and 3^40 need a scale past i128.
        let far = Network::new(vec![
            Layer::new("L1", 1, 1, vec![q(1, 1 << 100)], ints(&[0]), Act::Relu).unwrap(),
            Layer::new(
                "L2",
                1,
                1,
                vec![q(1, 3i128.pow(40))],
                ints(&[0]),
                Act::Linear,
            )
            .unwrap(),
        ])
        .unwrap();
        assert_eq!(scaled(&far, &[ints(&[0])]).unwrap_err().name(), "Overflow");
    }

    /// The 3×3 priority layer of three rules, built whole and indexed.
    fn both() -> (Network<Rational>, Network<Rational>) {
        let w = [1, 0, 0, -1, 1, 0, -1, -1, 1];
        let index: Vec<u8> = w.iter().map(|&v| u8::try_from(v + 1).unwrap()).collect();
        let b = ints(&[0, 1, -1]);
        let whole = Layer::new("L1", 3, 3, ints(&w), b.clone(), Act::Relu).unwrap();
        let indexed = Layer::indexed("L1", 3, 3, ints(&[-1, 0, 1]), index, b, Act::Relu).unwrap();
        let out = Layer::new("L2", 1, 3, ints(&[1, 2, 3]), ints(&[0]), Act::Linear).unwrap();
        (
            Network::new(vec![whole, out.clone()]).unwrap(),
            Network::new(vec![indexed, out]).unwrap(),
        )
    }

    fn hash<T: std::hash::Hash>(v: &T) -> u64 {
        use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
        BuildHasherDefault::<DefaultHasher>::default().hash_one(v)
    }

    #[test]
    fn an_indexed_layer_is_the_layer_it_names() {
        let (whole, indexed) = both();
        assert_eq!(indexed, whole);
        assert_eq!(hash(&indexed), hash(&whole));
        assert_eq!(format!("{indexed:?}"), format!("{whole:?}"));
        assert_eq!(indexed.weights(), whole.weights());
        let (a, b) = (&indexed.layers()[0], &whole.layers()[0]);
        for r in 0..3 {
            assert!(a.w_row(r).eq(b.w_row(r)));
            for c in 0..3 {
                assert_eq!(a.w(r, c), b.w(r, c));
            }
        }
        assert!(a.w_iter().eq(b.w_all()));
        assert_eq!(a.w_all(), b.w_all());
        assert!(indexed.entries().eq(whole.entries()));
        let domain = [ints(&[-2, 0, 3]), ints(&[1, 5]), ints(&[0, 7])];
        for x in grid(&domain, 3).unwrap() {
            for mode in [Mode::Exact, Mode::Float, Mode::Interval(q(1, 10))] {
                assert_eq!(
                    evaluate(&indexed, &x, mode).unwrap(),
                    evaluate(&whole, &x, mode).unwrap()
                );
            }
        }
        assert_eq!(to_float(&indexed), to_float(&whole));
        assert_eq!(
            scaled(&indexed, &domain).unwrap(),
            scaled(&whole, &domain).unwrap()
        );
    }

    #[test]
    fn a_weight_set_in_an_indexed_layer_is_read_back_everywhere() {
        let (mut whole, mut indexed) = both();
        let at = Address {
            layer: "L1".into(),
            place: Place::W { row: 2, col: 1 },
        };
        // The whole list, once asked for, does not outlive a change.
        assert_eq!(indexed.layers()[0].w_all()[7], q(-1, 1));
        whole.set(&at, q(5, 2)).unwrap();
        indexed.set(&at, q(5, 2)).unwrap();
        assert_eq!(indexed.get(&at).unwrap(), &q(5, 2));
        assert_eq!(indexed.layers()[0].w_all()[7], q(5, 2));
        assert_eq!(indexed, whole);
        // Past 256 values the layer is held whole, and stays the same layer.
        for k in 0..300 {
            let at = Address {
                layer: "L1".into(),
                place: Place::W {
                    row: k % 3,
                    col: (k / 3) % 3,
                },
            };
            let v = Rational::integer(i128::try_from(k).unwrap());
            whole.set(&at, v).unwrap();
            indexed.set(&at, v).unwrap();
            assert_eq!(indexed, whole);
        }
        assert_eq!(indexed.layers()[0].w_all(), whole.layers()[0].w_all());
        // A clone starts without the whole list, and is equal.
        let copy = indexed.clone();
        assert_eq!(copy, indexed);
        assert_eq!(hash(&copy), hash(&whole));
    }

    #[test]
    fn an_indexed_layer_names_1_to_256_values_and_only_those() {
        let refused = |values: Vec<Rational>, index: Vec<u8>| {
            Layer::indexed("L1", 1, 2, values, index, ints(&[0]), Act::Relu)
                .unwrap_err()
                .to_string()
        };
        assert!(refused(vec![], vec![0, 0]).contains("names 0 values"));
        assert!(refused(ints(&[0; 257]), vec![0, 0]).contains("names 257 values"));
        assert!(refused(ints(&[0, 1]), vec![0, 2]).contains("names value 2 of 2 values"));
        assert!(refused(ints(&[0]), vec![0]).contains("has 1 value for 2 places"));
        assert!(Layer::indexed(
            "L1",
            1,
            2,
            ints(&[0; 256]),
            vec![255, 0],
            ints(&[0]),
            Act::Relu
        )
        .is_ok());
    }
}
