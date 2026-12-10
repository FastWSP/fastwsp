//! `net`: network value, architecture, addresses; forward pass and decision.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - NET-VALUE network value, architecture, addresses: [`Network`], [`Address`], implemented
//! - NET-FORWARD forward pass and decision: [`forward`], [`decide`], implemented
//!
//! A network is a chain of fully connected layers. Layer ℓ has a weight matrix `W` with one row
//! per unit and one column per input, a bias `b`, and an activation, so it computes
//! `act(W h + b)` (NB §1.1). Its weights are always listed in one order: layer by layer, `W`
//! row by row, then `b`.

use crate::ground::num::{Float, Rational, Scalar};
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

/// One fully connected layer: `rows` units, each reading `cols` inputs.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Layer<S> {
    name: String,
    rows: usize,
    cols: usize,
    w: Vec<S>,
    b: Vec<S>,
    act: Act,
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
        let name = name.into();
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
                "{name}.W has {} values for {} places",
                w.len(),
                rows * cols
            )));
        }
        if b.len() != rows {
            return Err(refuse(format!(
                "{name}.b has {} values for {rows} places",
                b.len()
            )));
        }
        Ok(Self {
            name,
            rows,
            cols,
            w,
            b,
            act,
        })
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
        &self.w[row * self.cols + col]
    }

    /// `b[row]`.
    pub fn b(&self, row: usize) -> &S {
        &self.b[row]
    }

    /// `W`, row by row.
    pub fn w_all(&self) -> &[S] {
        &self.w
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

/// A feed-forward network: layers whose shapes chain, each reading the one before.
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
        for (i, pair) in layers.windows(2).enumerate() {
            if pair[1].cols != pair[0].rows {
                return Err(refuse(format!(
                    "{} reads {} inputs, but {} has {} units",
                    pair[1].name, pair[1].cols, pair[0].name, pair[0].rows
                )));
            }
            if layers[..=i].iter().any(|l| l.name == pair[1].name) {
                return Err(refuse(format!("two layers are named {}", pair[1].name)));
            }
        }
        Ok(Self { layers })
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
                        &l.w[row * l.cols + col],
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
            Place::W { .. } => &self.layers[i].w[at],
            Place::B { .. } => &self.layers[i].b[at],
        })
    }

    /// Sets the weight at an address.
    pub fn set(&mut self, a: &Address, value: S) -> Result<(), Error> {
        let (i, at) = self.slot(a)?;
        match a.place {
            Place::W { .. } => self.layers[i].w[at] = value,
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
                    w: l.w.iter().map(&f).collect(),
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
                    "{} widths need {} activations, not {}",
                    widths.len(),
                    widths.len().saturating_sub(1),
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

/// The outputs of the network at input `x`: each layer computes `act(W h + b)`, summing
/// `W[i, 0] h[0] + … + W[i, n−1] h[n−1]` in that order and then adding `b[i]`.
///
/// `x` must have as many values as the network has inputs. In exact arithmetic a tanh layer is
/// refused with [`Error::InexactRefused`]; it is never treated as linear.
pub fn forward<S: Scalar>(net: &Network<S>, x: &[S]) -> Result<Vec<S>, Error> {
    let inputs = net.layers[0].cols;
    if x.len() != inputs {
        return Err(Error::OutsideDomain {
            operation: "the forward pass",
            reason: format!(
                "the network reads {inputs} inputs, and {} were given",
                x.len()
            ),
        });
    }
    let mut h = x.to_vec();
    for l in &net.layers {
        let mut next = Vec::with_capacity(l.rows);
        for i in 0..l.rows {
            let mut z = S::zero();
            for (j, hj) in h.iter().enumerate() {
                z = z.add(&l.w[i * l.cols + j].mul(hj)?)?;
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

/// How [`evaluate`] computes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Exact rationals: a tanh layer is refused.
    Exact,
    /// `f64`, with the crate's own `tanh`.
    Float,
}

impl std::str::FromStr for Mode {
    type Err = Error;

    /// `exact` or `float`.
    fn from_str(name: &str) -> Result<Self, Error> {
        match name {
            "exact" => Ok(Self::Exact),
            "float" => Ok(Self::Float),
            _ => Err(Error::OutsideDomain {
                operation: "the forward pass",
                reason: format!("there is no mode {name:?}; the modes are \"exact\" and \"float\""),
            }),
        }
    }
}

/// The outputs of [`evaluate`], in the number type of its mode.
#[derive(Clone, Debug, PartialEq)]
pub enum Outputs {
    /// Exact outputs.
    Exact(Vec<Rational>),
    /// `f64` outputs.
    Float(Vec<f64>),
}

/// The forward pass of an exact network in a mode: exactly, or in `f64` on the nearest doubles of
/// its weights and input.
pub fn evaluate(net: &Network<Rational>, x: &[Rational], mode: Mode) -> Result<Outputs, Error> {
    match mode {
        Mode::Exact => forward(net, x).map(Outputs::Exact),
        Mode::Float => {
            let x: Vec<Float> = x.iter().map(|v| Float(v.to_f64())).collect();
            let out = forward(&to_float(net), &x)?;
            Ok(Outputs::Float(out.into_iter().map(|v| v.0).collect()))
        }
    }
}

/// The exact network as `f64` weights, each the nearest double within two units in the last
/// place (see [`Rational::to_f64`]).
pub fn to_float(net: &Network<Rational>) -> Network<Float> {
    net.map(|r| Float(r.to_f64()))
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
}
