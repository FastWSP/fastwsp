//! `fault`: the four planted faults; invisibility check.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - FAULT-VARAM the four planted faults: [`plant`], [`Fault`], [`Kind`], [`HOT`], [`SHIFT`], implemented
//! - FAULT-INVISIBLE invisibility check: [`is_invisible`], [`Kind::invisible`], implemented
//!
//! The four faults are those of Varam, Aminosharieh Najafi and Atienza (2026), as operations on
//! the weights (NB P2):
//!
//! | Fault | Operation | Kind |
//! | --- | --- | --- |
//! | hot unit | one first-layer unit's weights and bias multiplied by [`HOT`] = 20 | visible |
//! | output bias | [`SHIFT`] = 3 added to one output bias | visible |
//! | swapped outputs | two rows of the last layer, weights and bias, exchanged | invisible |
//! | mirrored inputs | two columns of the first layer exchanged | invisible |
//!
//! Planting a fault is exact and renames nothing; exchanging the same two rows or columns again
//! restores the network.

use std::fmt;
use std::str::FromStr;

use crate::error::amount;
use crate::ground::net::{Layer, Network};
use crate::ground::num::Rational;
use crate::Error;

/// The factor of the hot unit.
pub const HOT: i128 = 20;

/// The shift of the output bias.
pub const SHIFT: i128 = 3;

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: "a planted fault",
        reason: reason.into(),
    }
}

/// One planted fault, with where it is planted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Fault {
    /// First-layer unit `unit`, its weights and bias multiplied by [`HOT`].
    HotUnit {
        /// The unit, counted from 0.
        unit: usize,
    },
    /// [`SHIFT`] added to the bias of output `row`.
    OutputBias {
        /// The output, counted from 0.
        row: usize,
    },
    /// Two rows of the last layer exchanged.
    SwappedOutputs {
        /// The two outputs.
        rows: (usize, usize),
    },
    /// Two columns of the first layer exchanged.
    MirroredInputs {
        /// The two inputs.
        columns: (usize, usize),
    },
}

/// The kinds of fault, by name: `hot_unit`, `output_bias`, `swapped_outputs`, `mirrored_inputs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// `hot_unit`
    HotUnit,
    /// `output_bias`
    OutputBias,
    /// `swapped_outputs`
    SwappedOutputs,
    /// `mirrored_inputs`
    MirroredInputs,
}

impl Kind {
    /// The four kinds, in the order of the table.
    pub const ALL: [Self; 4] = [
        Self::HotUnit,
        Self::OutputBias,
        Self::SwappedOutputs,
        Self::MirroredInputs,
    ];

    /// Its name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::HotUnit => "hot_unit",
            Self::OutputBias => "output_bias",
            Self::SwappedOutputs => "swapped_outputs",
            Self::MirroredInputs => "mirrored_inputs",
        }
    }

    /// True for the kinds that move numbers without changing them.
    pub const fn invisible(self) -> bool {
        matches!(self, Self::SwappedOutputs | Self::MirroredInputs)
    }
}

impl FromStr for Kind {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        Self::ALL
            .into_iter()
            .find(|k| k.name() == s)
            .ok_or_else(|| {
                refuse(format!(
                "there is no fault {s:?}; the faults are hot_unit, output_bias, swapped_outputs \
                 and mirrored_inputs"
            ))
            })
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl Fault {
    /// Its kind.
    pub const fn kind(&self) -> Kind {
        match self {
            Self::HotUnit { .. } => Kind::HotUnit,
            Self::OutputBias { .. } => Kind::OutputBias,
            Self::SwappedOutputs { .. } => Kind::SwappedOutputs,
            Self::MirroredInputs { .. } => Kind::MirroredInputs,
        }
    }
}

fn with(
    net: &Network<Rational>,
    index: usize,
    w: Vec<Rational>,
    b: Vec<Rational>,
) -> Result<Network<Rational>, Error> {
    let mut layers = net.layers().to_vec();
    let l = &layers[index];
    layers[index] = Layer::new(l.name(), l.rows(), l.cols(), w, b, l.act())?;
    Network::new(layers)
}

fn pair(what: &str, (i, j): (usize, usize), n: usize) -> Result<(), Error> {
    if i >= n || j >= n {
        return Err(refuse(format!(
            "{} {}; {i} and {j} must be among 0..{n}",
            if n == 1 { "there is" } else { "there are" },
            amount(n, what)
        )));
    }
    if i == j {
        return Err(refuse(format!("a fault exchanges two different {what}s")));
    }
    Ok(())
}

/// The network with the fault planted (NB P2). Refused when the unit, row or column is not in
/// the network, or when two exchanged rows or columns are the same.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::make::fault::{plant, Fault};
///
/// let r = Rational::integer;
/// let net = parse("arch 2-2 linear\nL1.W[:, :] = [1, 0, 0, 1]\nL1.b[:] = [0, 0]")?;
/// let swapped = plant(&net, Fault::SwappedOutputs { rows: (0, 1) })?;
/// assert_eq!(forward(&swapped, &[r(3), r(5)])?, [r(5), r(3)]);
/// // A unit the network does not have is refused.
/// assert!(plant(&net, Fault::HotUnit { unit: 9 }).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn plant(net: &Network<Rational>, fault: Fault) -> Result<Network<Rational>, Error> {
    let layers = net.layers();
    let (first, last) = (&layers[0], &layers[layers.len() - 1]);
    let mut w1: Vec<Rational> = first.w_iter().copied().collect();
    let mut b1 = first.b_all().to_vec();
    let mut wl: Vec<Rational> = last.w_iter().copied().collect();
    let mut bl = last.b_all().to_vec();
    match fault {
        Fault::HotUnit { unit } => {
            let (rows, cols) = (first.rows(), first.cols());
            if unit >= rows {
                return Err(refuse(format!(
                    "the first layer has {rows} units; there is no unit {unit}"
                )));
            }
            let hot = Rational::integer(HOT);
            for v in &mut w1[unit * cols..(unit + 1) * cols] {
                *v = v.checked_mul(&hot)?;
            }
            b1[unit] = b1[unit].checked_mul(&hot)?;
            with(net, 0, w1, b1)
        }
        Fault::OutputBias { row } => {
            let rows = last.rows();
            if row >= rows {
                return Err(refuse(format!(
                    "the network has {}; there is no output {row}",
                    amount(rows, "output")
                )));
            }
            bl[row] = bl[row].checked_add(&Rational::integer(SHIFT))?;
            with(net, layers.len() - 1, wl, bl)
        }
        Fault::SwappedOutputs { rows } => {
            pair("output", rows, last.rows())?;
            let cols = last.cols();
            for c in 0..cols {
                wl.swap(rows.0 * cols + c, rows.1 * cols + c);
            }
            bl.swap(rows.0, rows.1);
            with(net, layers.len() - 1, wl, bl)
        }
        Fault::MirroredInputs { columns } => {
            let cols = first.cols();
            pair("input", columns, cols)?;
            for r in 0..first.rows() {
                w1.swap(r * cols + columns.0, r * cols + columns.1);
            }
            with(net, 0, w1, b1)
        }
    }
}

/// True when `faulty` holds the same numbers as `healthy`, in other places (NB §15.1): the same
/// widths and activations, and in every layer the same multiset of weights and the same multiset
/// of biases. No statistic of a layer's weights that ignores their positions can then tell the
/// two apart. Two equal networks count as the same numbers in the same places.
///
/// # Example
///
/// ```
/// use fastwsp::ground::text::parse;
/// use fastwsp::make::fault::{is_invisible, plant, Fault};
///
/// let net = parse("arch 2-2 linear\nL1.W[:, :] = [1, 2, 3, 4]\nL1.b[:] = [5, 6]")?;
/// // Exchanged outputs: the same numbers, in other places.
/// assert!(is_invisible(&plant(&net, Fault::SwappedOutputs { rows: (0, 1) })?, &net));
/// // A shifted bias changes a number.
/// assert!(!is_invisible(&plant(&net, Fault::OutputBias { row: 0 })?, &net));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn is_invisible(faulty: &Network<Rational>, healthy: &Network<Rational>) -> bool {
    if faulty.widths() != healthy.widths() || faulty.acts() != healthy.acts() {
        return false;
    }
    let sorted = |v: &mut dyn Iterator<Item = &Rational>| {
        let mut v: Vec<Rational> = v.copied().collect();
        v.sort_unstable();
        v
    };
    faulty.layers().iter().zip(healthy.layers()).all(|(a, b)| {
        sorted(&mut a.w_iter()) == sorted(&mut b.w_iter())
            && sorted(&mut a.b_all().iter()) == sorted(&mut b.b_all().iter())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::{decide, Mode};
    use crate::ground::text::parse;
    use crate::law::count::edit_size;
    use crate::law::table::agreement;
    use crate::make::data::{from_rule, Points};

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn d5() -> (Network<Rational>, Vec<crate::law::table::Point>) {
        let t = from_rule("D5", None).unwrap();
        let Points::Classes(p) = t.points else {
            panic!("D5 has classes")
        };
        (t.reference, p)
    }

    const FOUR: [Fault; 4] = [
        Fault::HotUnit { unit: 3 },
        Fault::OutputBias { row: 0 },
        Fault::SwappedOutputs { rows: (1, 2) },
        Fault::MirroredInputs { columns: (0, 2) },
    ];

    #[test]
    fn the_four_faults_on_d5_give_the_stated_figures() {
        let (net, points) = d5();
        let faulty: Vec<Network<Rational>> =
            FOUR.iter().map(|f| plant(&net, *f).unwrap()).collect();
        let scores: Vec<Rational> = faulty
            .iter()
            .map(|f| agreement(f, &points, Mode::Exact).unwrap())
            .collect();
        assert_eq!(scores, [q(7, 16), q(11, 32), q(3, 32), q(55, 256)]);
        let sizes: Vec<usize> = faulty.iter().map(|f| edit_size(f, &net).unwrap()).collect();
        assert_eq!(sizes, [2, 1, 6, 8]);
        let hidden: Vec<bool> = faulty.iter().map(|f| is_invisible(f, &net)).collect();
        assert_eq!(hidden, [false, false, true, true]);
        assert_eq!(
            FOUR.map(|f| f.kind().invisible()),
            [false, false, true, true]
        );
        // The hot unit, unit by unit: unit 3 does the most damage.
        let by_unit: Vec<Rational> = (0..6)
            .map(|unit| {
                let f = plant(&net, Fault::HotUnit { unit }).unwrap();
                agreement(&f, &points, Mode::Exact).unwrap()
            })
            .collect();
        assert_eq!(
            by_unit,
            [
                Rational::ONE,
                q(297, 512),
                q(253, 512),
                q(7, 16),
                q(477, 512),
                q(365, 512)
            ]
        );
        // Exchanging again restores the network.
        for f in &FOUR[2..] {
            assert_eq!(plant(&plant(&net, *f).unwrap(), *f).unwrap(), net);
        }
        assert!(is_invisible(&net, &net));
    }

    #[test]
    fn invisibility_looks_at_each_layer_and_its_kind_of_number() {
        let a = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 2, 3, 4]\nL1.b[:] = [5, 6]\nL2.W[:, :] = [7, 8]")
            .unwrap();
        // A weight and a bias exchanged: the same numbers in the layer, but not of the same kind.
        let b = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [5, 2, 3, 4]\nL1.b[:] = [1, 6]\nL2.W[:, :] = [7, 8]")
            .unwrap();
        // A number moved to the next layer.
        let c = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [7, 2, 3, 4]\nL1.b[:] = [5, 6]\nL2.W[:, :] = [1, 8]")
            .unwrap();
        let tanh = parse("arch 2-2-1 tanh linear\nL1.W[:, :] = [1, 2, 3, 4]\nL1.b[:] = [5, 6]\nL2.W[:, :] = [7, 8]")
            .unwrap();
        assert!(!is_invisible(&b, &a) && !is_invisible(&c, &a) && !is_invisible(&tanh, &a));
        assert_eq!(decide(&a, &[q(0, 1), q(0, 1)]).unwrap(), 0);
    }

    #[test]
    fn a_refusal_counts_its_inputs_and_outputs_in_the_right_number() {
        let reason = |f: Fault, net: &Network<Rational>| match plant(net, f) {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, "a planted fault");
                reason
            }
            other => panic!("expected a refusal, got {other:?}"),
        };
        let one = parse("arch 1-1 linear\nL1.W[:, :] = [1]\nL1.b[:] = [0]").unwrap();
        let (d5, _) = d5();
        assert_eq!(
            reason(Fault::MirroredInputs { columns: (0, 1) }, &one),
            "there is 1 input; 0 and 1 must be among 0..1"
        );
        assert_eq!(
            reason(Fault::SwappedOutputs { rows: (0, 1) }, &one),
            "there is 1 output; 0 and 1 must be among 0..1"
        );
        assert_eq!(
            reason(Fault::OutputBias { row: 1 }, &one),
            "the network has 1 output; there is no output 1"
        );
        assert_eq!(
            reason(Fault::MirroredInputs { columns: (0, 3) }, &d5),
            "there are 3 inputs; 0 and 3 must be among 0..3"
        );
        assert_eq!(
            reason(Fault::OutputBias { row: 3 }, &d5),
            "the network has 3 outputs; there is no output 3"
        );
    }

    #[test]
    fn a_fault_outside_the_network_is_refused() {
        let (net, _) = d5();
        for f in [
            Fault::HotUnit { unit: 6 },
            Fault::OutputBias { row: 3 },
            Fault::SwappedOutputs { rows: (1, 1) },
            Fault::SwappedOutputs { rows: (0, 3) },
            Fault::MirroredInputs { columns: (2, 2) },
            Fault::MirroredInputs { columns: (0, 3) },
        ] {
            assert!(
                matches!(plant(&net, f), Err(Error::OutsideDomain { .. })),
                "{f:?}"
            );
        }
        assert_eq!(
            Kind::ALL.map(|k| k.name().parse::<Kind>().unwrap()),
            Kind::ALL
        );
        assert!("cold_unit".parse::<Kind>().is_err());
    }
}
