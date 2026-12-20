//! The fold law, one test over every fold of the crate and every policy it keeps by.
//!
//! A fold's `merge` makes it a monoid: the empty fold is its identity. For a stream cut in three,
//! with a, b and c its pieces folded, e the empty fold and one the fold of the whole stream, the
//! law takes one of three forms, by what the fold keeps:
//!
//! 1. every item, or only those a filter matches: e·a = a = a·e, (a·b)·c = a·(b·c), a·b = b·a,
//!    and a·b·c = one. One pass is then a homomorphism (Bird 1986; Gibbons 1996), and the order
//!    the pieces come in does not matter.
//! 2. the last w: identity, associativity and a·b·c = one in order, but not a·b = b·a. A case
//!    where the order changes the fold is held, so the law says order is part of it.
//! 3. the k commonest: identity and a·b = b·a. A merge is a valid summary of both streams within
//!    the bound of one pass (Agarwal et al. 2012, Theorem 1), held in any merge tree by
//!    `make::data`'s own tests, but not one pass itself: a case where a·b·c differs from one is
//!    held, so the law says it is no homomorphism.
//!
//! Equality is of the fold's state: `==` where its type has it, its bytes where it has none.
//! Every cut of the stream is taken, empty pieces included.

use fastwsp::ground::net::Mode;
use fastwsp::ground::num::Rational;
use fastwsp::ground::text::parse;
use fastwsp::law::table::{AgreementFold, Keep, Role, SupportFold};
use fastwsp::make::data::{NaiveBayesFold, ObservedFold};
use fastwsp::measure::rank::Collection;
use fastwsp::measure::stat::{
    InterCoderFold, Reply, SelectiveFold, SelectiveLeanFold, SelectivePairedFold, TwoWayFold,
};
use fastwsp::Error;

/// A fold, as the law sees it: a merge, and an equality of state.
trait Fold: Clone + std::fmt::Debug {
    fn join(&mut self, other: &Self) -> Result<(), Error>;
    fn same(&self, other: &Self) -> bool;
}

macro_rules! by_eq {
    ($($t:ty),*) => {$(
        impl Fold for $t {
            fn join(&mut self, other: &Self) -> Result<(), Error> {
                self.merge(other)
            }
            fn same(&self, other: &Self) -> bool {
                self == other
            }
        }
    )*};
}

macro_rules! by_bytes {
    ($($t:ty),*) => {$(
        impl Fold for $t {
            fn join(&mut self, other: &Self) -> Result<(), Error> {
                self.merge(other)
            }
            fn same(&self, other: &Self) -> bool {
                self.bytes() == other.bytes()
            }
        }
    )*};
}

by_eq!(
    ObservedFold,
    NaiveBayesFold,
    Collection,
    SelectiveFold,
    SelectivePairedFold,
    SelectiveLeanFold,
    TwoWayFold,
    InterCoderFold
);
by_bytes!(AgreementFold, SupportFold);

/// Which of the three forms of the law a fold keeps.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// A commutative monoid, one pass its homomorphism.
    Commutes,
    /// A monoid, one pass its homomorphism in order; the order matters.
    InOrder,
    /// A commutative merge with an identity, and no homomorphism.
    Bounded,
}

/// The law over a stream of `n` items: `empty` is the empty fold, and `add(f, i)` folds item `i`.
/// Cuts at every `step`-th place, both ends included. Returns the cases taken.
fn law<F: Fold>(
    name: &str,
    form: Form,
    n: usize,
    step: usize,
    empty: &dyn Fn() -> F,
    add: &dyn Fn(&mut F, usize),
) -> usize {
    let of = |from: usize, to: usize| {
        let mut f = empty();
        for i in from..to {
            add(&mut f, i);
        }
        f
    };
    let join = |a: &F, b: &F| {
        let mut x = a.clone();
        x.join(b).unwrap_or_else(|e| panic!("{name}: {e}"));
        x
    };
    let (e, one) = (empty(), of(0, n));
    let places: Vec<usize> = (0..=n).step_by(step).chain([n]).collect();
    let (mut cases, mut order_matters, mut not_one) = (0, false, false);
    for (k, &i) in places.iter().enumerate() {
        for &j in &places[k..] {
            let (a, b, c) = (of(0, i), of(i, j), of(j, n));
            let at = format!("{name}, cut at {i} and {j}");
            assert!(join(&e, &a).same(&a), "{at}: e·a = a");
            assert!(join(&a, &e).same(&a), "{at}: a·e = a");
            let (ab, ba) = (join(&a, &b), join(&b, &a));
            let left = join(&ab, &c);
            match form {
                Form::Commutes | Form::InOrder => {
                    assert!(
                        left.same(&join(&a, &join(&b, &c))),
                        "{at}: (a·b)·c = a·(b·c)"
                    );
                    assert!(left.same(&one), "{at}: a·b·c = one pass");
                    if form == Form::Commutes {
                        assert!(ab.same(&ba), "{at}: a·b = b·a");
                    } else {
                        order_matters |= !ab.same(&ba);
                    }
                }
                Form::Bounded => {
                    assert!(ab.same(&ba), "{at}: a·b = b·a");
                    not_one |= !left.same(&one);
                }
            }
            cases += 1;
        }
    }
    match form {
        Form::Commutes => {}
        Form::InOrder => assert!(order_matters, "{name}: no cut where the order matters"),
        Form::Bounded => assert!(not_one, "{name}: no cut where a merge is not one pass"),
    }
    cases
}

/// A stream of draws below `n`, the same every run (xorshift, as the crate's own tests draw).
fn draws(seed: u64, len: usize, n: u64) -> Vec<u64> {
    let mut s = seed | 1;
    (0..len)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            s % n
        })
        .collect()
}

fn int(v: u64) -> Rational {
    Rational::integer(i128::from(v))
}

fn keep(text: &str) -> Keep {
    text.parse().unwrap()
}

const N: usize = 36;

#[test]
fn an_agreement_fold_is_a_commutative_monoid_under_each_policy_it_takes() {
    let net = parse("arch 2-2 linear\nL1.W[:, :] = [1, -1, -1, 1]\nL1.b[:] = [0, 0]").unwrap();
    let d = draws(11, 3 * N, 5);
    let point = |i: usize| {
        (
            [int(d[3 * i]), int(d[3 * i + 1])],
            (d[3 * i + 2] % 2) as usize,
        )
    };
    for mode in [Mode::Exact, Mode::Float] {
        for k in [
            "all",
            "only class 1",
            "only outcome right",
            "only outcome wrong class 0",
        ] {
            let empty = || AgreementFold::new(net.clone(), mode, keep(k)).unwrap();
            let add = |f: &mut AgreementFold, i: usize| {
                let (x, y) = point(i);
                f.add(&x, y).unwrap();
            };
            law(
                &format!("agreement {mode:?} {k}"),
                Form::Commutes,
                N,
                3,
                &empty,
                &add,
            );
        }
    }
}

#[test]
fn a_support_fold_commutes_over_all_and_keeps_its_order_over_the_last_w() {
    let net = parse("arch 2-3 linear\nL1.W[:, :] = [1, 0, 0, 1, 1, 1]").unwrap();
    let domain = vec![(0..3).map(int).collect::<Vec<_>>(); 2];
    let d = draws(13, 3 * N, 3);
    for (k, form) in [
        ("all", Form::Commutes),
        ("last 1", Form::InOrder),
        ("last 5", Form::InOrder),
    ] {
        let empty = || SupportFold::new(net.clone(), domain.clone(), 2, keep(k)).unwrap();
        let add = |f: &mut SupportFold, i: usize| {
            f.add(
                &[int(d[3 * i]), int(d[3 * i + 1])],
                (d[3 * i + 2] % 2) as usize,
            )
            .unwrap();
        };
        law(&format!("support {k}"), form, N, 3, &empty, &add);
    }
}

#[test]
fn an_observed_fold_keeps_the_law_its_policy_names() {
    let domain = vec![(0..3).map(int).collect::<Vec<_>>(); 2];
    let classes: Vec<String> = ["a", "b", "c"].map(String::from).into();
    // Skewed draws, so the k commonest have counters to keep and others to drop.
    let d: Vec<u64> = draws(17, 2 * N, 9)
        .chunks(2)
        .map(|p| p[0].min(p[1]))
        .collect();
    // The report part never teaches, so an observed fold is given aim and select items.
    let roles = draws(19, N, 2);
    let role = |i: usize| [Role::Aim, Role::Select][roles[i] as usize];
    for (k, form) in [
        ("all", Form::Commutes),
        ("only role aim", Form::Commutes),
        ("only class 1", Form::Commutes),
        ("only role select class 0", Form::Commutes),
        ("last 1", Form::InOrder),
        ("last 7", Form::InOrder),
        ("commonest 1", Form::Bounded),
        ("commonest 3", Form::Bounded),
    ] {
        let empty = || ObservedFold::new(&domain, &classes, keep(k)).unwrap();
        let add = |f: &mut ObservedFold, i: usize| {
            let x = [int(d[i] % 3), int(d[i] / 3 % 3)];
            f.add(&x, (d[i] / 3 % 3) as usize, role(i)).unwrap();
        };
        law(&format!("observed {k}"), form, N, 2, &empty, &add);
    }
}

#[test]
fn the_selective_folds_are_commutative_monoids_under_each_policy_they_take() {
    let d = draws(23, 3 * N, 6);
    let answer = |v: u64| (v < 4).then_some((v % 3) as usize);
    for k in [
        "all",
        "only form ask",
        "only outcome right",
        "only class 2",
        "only form answer outcome wrong class 1",
    ] {
        let empty = || SelectiveFold::new(keep(k)).unwrap();
        let add = |f: &mut SelectiveFold, i: usize| {
            f.add(answer(d[3 * i]), (d[3 * i + 1] % 3) as usize)
                .unwrap();
        };
        law(
            &format!("selective {k}"),
            Form::Commutes,
            N,
            3,
            &empty,
            &add,
        );
    }
    for k in ["all", "only class 0"] {
        let empty = || SelectivePairedFold::new(keep(k)).unwrap();
        let add = |f: &mut SelectivePairedFold, i: usize| {
            f.add(
                answer(d[3 * i]),
                answer(d[3 * i + 1]),
                (d[3 * i + 2] % 3) as usize,
            )
            .unwrap();
        };
        law(&format!("paired {k}"), Form::Commutes, N, 3, &empty, &add);
    }
    let reply = |v: u64, w: u64| match v {
        0..=2 => Reply::Answer((w % 3) as usize),
        3 => Reply::Ask {
            lean: Some((w % 3) as usize),
            tie: w.is_multiple_of(2),
        },
        4 => Reply::Ask {
            lean: None,
            tie: false,
        },
        _ => Reply::Nothing,
    };
    for k in [
        "all",
        "only form ask",
        "only form nothing",
        "only outcome wrong",
        "only class 1",
    ] {
        let empty = || SelectiveLeanFold::keeping(keep(k)).unwrap();
        let add = |f: &mut SelectiveLeanFold, i: usize| {
            f.add(reply(d[3 * i], d[3 * i + 1]), (d[3 * i + 2] % 3) as usize)
                .unwrap();
        };
        law(&format!("lean {k}"), Form::Commutes, N, 3, &empty, &add);
    }
}

#[test]
fn the_count_folds_with_no_policy_are_commutative_monoids() {
    let d = draws(29, 6 * N, 7);
    let doc = |i: usize| -> Vec<usize> {
        let len = d[6 * i] as usize % 4;
        (0..len).map(|j| d[6 * i + 1 + j] as usize % 6).collect()
    };
    let bayes = || NaiveBayesFold::new(6, 3).unwrap();
    let add =
        |f: &mut NaiveBayesFold, i: usize| f.add(&doc(i), (d[6 * i + 5] % 3) as usize).unwrap();
    law("naive Bayes", Form::Commutes, N, 2, &bayes, &add);
    let add = |f: &mut Collection, i: usize| f.add(&doc(i)).unwrap();
    law("collection", Form::Commutes, N, 2, &Collection::new, &add);
    let two_way = || TwoWayFold::new(3).unwrap();
    let add = |f: &mut TwoWayFold, i: usize| {
        let row: Vec<Rational> = (0..3)
            .map(|j| Rational::new(d[6 * i + j] as i128 - 3, 1 + d[6 * i + 3 + j] as i128).unwrap())
            .collect();
        f.add_row(&row).unwrap();
    };
    law("two-way", Form::Commutes, N, 2, &two_way, &add);
    let coders = || InterCoderFold::new(4).unwrap();
    let add = |f: &mut InterCoderFold, i: usize| {
        f.add(d[6 * i] as usize % 4, d[6 * i + 1] as usize % 4)
            .unwrap();
    };
    law("inter-coder", Form::Commutes, N, 2, &coders, &add);
}
