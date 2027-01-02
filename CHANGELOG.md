# Changelog

What each release of fastwsp changes for code that uses it, newest first. A release is the tag `v<version>` of the
commit that carries its version, and crates.io, PyPI and npm each serve it under that version. Until 1.0.0, a release
that changes the API is a new minor version, and a patch release adds and fixes; [§8 of the
design](FASTWSP-SPEC-LLD.md#8-the-road-to-10) sets out the rule.

Releases up to 0.5.0 are recorded by their tags; from 0.2.0 on, each tag's GitHub Release lists the commits it holds.

## Unreleased

### Added

- `ground::pick::Method::Adams`, `Dean` and `Huntington` (PICK-APPORTION): three more divisor methods, each with its
  divisor as Balinski & Young (1980) give it, `D(k) = k`, the harmonic mean `2k(k + 1)/(2k + 1)` and the geometric
  mean `√(k(k + 1))`, the method of equal proportions, whose bids are compared by their squares, as Huntington (1928)
  compares them. The divisor of no seats is 0 for the three, so that a claim above 0 holding no seat stands above
  every finite bid, the larger claim first, as Balinski & Young's convention orders `p/0`, and a claim of 0 stands at
  0: with at least as many seats as claims above 0, each holds a seat before any holds two. Every comparison is
  exact, in `i128` where the products fit and as `WideInteger`s past 128 bits; a tie is given whole, where Huntington
  gives it to the larger claim. `verify_shares` checks the three by ranks and limb products of its own
  ([§6.46 of the design](FASTWSP-SPEC-LLD.md#646-choosing-and-sharing-out-a-tie-never-broken-pick-decide-pick-apportion)).
- Python and JavaScript `ground.pick`: the words `"adams"`, `"dean"` and `"huntington"` wherever a method is taken.

### Changed

- `Method::ALL` is a `[Method; 6]`, with the three after `Webster`, so code that names its type as `[Method; 3]`
  stops compiling. The words of the released three and every value they give, its text and its digest, are
  unchanged.
- The refusal of a method that is not one of the words names the six, `hamilton, jefferson, webster, adams, dean or
  huntington`, in both bindings.

## 0.9.24

### Added

- `ground::wide::float_steps` and `Zeros` (WIDE-ULPS): the doubles between two doubles, signed, an `i128`, counted
  by the order of their 64-bit encoding, in which adding one gives the next double away from zero (Brent & Zimmermann
  2010, §3.1.5). The two infinities sit one place past the largest finite double, and the two zeros one place apart
  under `Zeros::Same`, the default, as `==` and every walk by the next double count them, or two under
  `Zeros::Apart`, as the bits count them. A NaN at either end is refused with `OutsideDomain`, operation `the doubles
  between`.
- `float_error` and `ErrorUnit` (WIDE-ULPS): a double's exact error against an exact value, the claim less the value,
  signed, a `WideRational` at the value's budget: `ErrorUnit::Exact`, the default, the fraction itself;
  `ClaimUlp`, in units in the last place of the double, as Goldberg (1991) measures the error; and `ValueUlp`, in
  units in the last place of the value's binade, with the exponent unbounded above and the subnormals' 2^-1074 below.
  A claim that is not a finite number is refused with `OutsideDomain`, and a result past the value's budget with
  `BudgetSpent`.
- `check_float_steps` and `check_float_error` (WIDE-ULPS): whether a claimed count or error is the true one, read
  against the two doubles, or the value and the double, alone. The first counts the doubles binade by binade from
  their significands and exponents, and the second holds the error times its unit to the double's exact value less
  the value, with no budget on its products; both call nothing of the methods
  ([§6.73 of the design](FASTWSP-SPEC-LLD.md#673-the-doubles-between-two-doubles-and-a-doubles-exact-error-against-an-exact-value-wide-ulps)).
- `Rounding::AwayFromZero` and `Rounding::NearestAway` (WIDE-FLOAT, WIDE-ROUND): rounding away from zero, the mode
  Brent & Zimmermann name beside the four (2010, p. 87), and to the nearest with a tie rounded away from zero, the
  rule Goldberg (1991) gives as the VAX's. Both reach every method and checker that takes a rounding, on doubles,
  whole numbers, decimal places and quotients; the tie to the even one stays the default.
- `fastwsp::Choice`: a choice whose values cross the bindings as plain words, with its `OPERATION`, `ALL`, `WORDS`,
  `word()` and `read(word)`, any other word refused with `OutsideDomain` under the operation, the words listed.
  Sixteen types keep it: `wide`'s `Rounding`, `Edge`, `Pivot`, `Zeros` and `ErrorUnit`, `num::BudgetEnd`,
  `pick::Method`, `seed::Scale`, `vec`'s `Family` and `Coding`, `span::Unit`, `stat`'s `Tail` and `PairOrder`,
  `text::Layout`, `count::Layout` and `repair::Winnow`
  ([§6.10 of the design](FASTWSP-SPEC-LLD.md#610-the-socket-and-the-python-carrier-socket-programmer-socket-zero-feedback-socket-budgeted-socket-recipe-socket-reader-socket-healthy)).
  `text::Layout` and `count::Layout` gain `Default`, `Dense` and `Weighted`, the layouts both bindings have always
  given when none is named.
- Python `fastwsp.ground.wide`: `float_steps(from_, to, zeros=None)`, `check_float_steps(from_, to, claimed,
  zeros=None)`, with the words `"same"` and `"apart"`, `float_error(value, claimed, unit=None)` and
  `check_float_error(value, claimed, error, unit=None)`, with the words `"exact"`, `"claim_ulp"` and `"value_ulp"`,
  the doubles `float`s and the value and the error exact numbers of any size. JavaScript `ground.wide`: `floatSteps`,
  whose count is a `number` while it is a safe integer and a `BigInt` past it, `checkFloatSteps`, which takes either,
  `floatError`, whose value and error are `WideRational`s, and `checkFloatError`. Both take the words
  `"away_from_zero"` and `"nearest_away"` wherever a rounding is taken.
- Python: every choice takes `None` for its default, and its stub types it as a `Literal` of its words with `| None
  = None`. JavaScript: every choice is typed as a union of its words.

### Changed

- The refusal of a rounding that is not one of the words names the six, `"nearest_even", "floor", "ceiling",
  "towards_zero", "away_from_zero" or "nearest_away"`, in both bindings.
- JavaScript refuses an unknown `Winnow` word in Python's words, `"halve" is not a variant: eliminate or demote`, so
  that both bindings read it by one reader.

## 0.9.23

### Added

- `ground::num::exp_fixed` and `ExpFixed` (NUM-EXP-FIXED): two whole numbers `lo` and `hi`, `WideInteger`s, with
  `lo / 2^places <= exp(x) <= hi / 2^places`, for a fraction `x` of magnitude at most `MAX_EXP_ARGUMENT` = 4,096 at
  most `MAX_EXP_PLACES` = 65,536 places, the same on every platform: the argument halved to at most one half, its
  Taylor series summed forward with a bound on the remainder and squared back, with `exp(x) = 1/exp(-x)` below zero,
  every step a whole number rounded down for the lower end and up for the upper (Brent & Zimmermann 2010, §4.3 and
  §4.4). The ends are equal only at `x = 0`, and otherwise one or two units apart; the value carries its `halvings`,
  `guard` and `terms`, with `text`, `bytes` and `digest`.
- `exp_below`, `ExpBelow`, `ExpVerdict` and `BudgetEnd` (NUM-EXP-FIXED): whether `exp(x) < q`, decided by the first
  enclosure that clears `q`, at 64, 128 and more places up to a budget of at most `MAX_EXP_EVALUATIONS` = 11
  evaluations, and exactly, with no evaluation, where `x` is 0 or `q` is not above 0: `ExpVerdict::Below`, `AtLeast`
  or `Undecided`, with the evaluations made and the last enclosure. Past the budget, `BudgetEnd::Refuse`, the
  default, refuses with `BudgetSpent`, and `BudgetEnd::Undecided` answers `Undecided` with the last enclosure, which
  is still true. Every decision ends given places enough, since `exp` of a fraction other than 0 is not a fraction.
- `verify_exp_fixed` and `verify_exp_below` (NUM-EXP-FIXED): the reasons a claimed enclosure or decision is not
  proved, empty where it is; the first evaluates again from the value's halvings, guard and terms, and the second
  compares the ends with a bound of its own, multiplying no claimed end. They call nothing of the methods, and never
  refuse a value the constructors take
  ([§6.72 of the design](FASTWSP-SPEC-LLD.md#672-the-exponential-of-a-fraction-between-two-bounds-in-fixed-point-and-expx--q-decided-or-left-undecided-num-exp-fixed)).
- Python `fastwsp.ground.num`: `exp_fixed(x, places)`, `exp_below(x, q, budget, end="refuse")`, the words
  `"refuse"` and `"undecided"`, `ExpFixed(x, places, lo, hi, halvings, guard, terms)`, each end an `int` of any size,
  decimal text or a `WideInteger`, `ExpBelow(x, q, verdict, evaluations, enclosure=None)`, the verdicts `"below"`,
  `"at_least"` and `"undecided"`, `verify_exp_fixed` and `verify_exp_below`. JavaScript `ground.num`: `expFixed`,
  `expBelow(x, q, budget, end)`, `undefined` and `null` the default end, `ExpFixed`, its ends `BigInt`s, `ExpBelow`,
  whose enclosure is read by a copy so the caller keeps it, `verifyExpFixed` and `verifyExpBelow`.

## 0.9.22

### Added

- `ground::wide::Matrix` (WIDE-BAREISS): a matrix of wide fractions, at most `MAX_ORDER` = 64 rows and columns, every
  entry held at one budget of at most `MAX_MATRIX_LIMBS` = 1,024 limbs, and `rows · (columns + rows + 1) · budget` at
  most `MAX_WORK_LIMBS` = 2²⁰, with `entry`, `bytes` and `digest`.
- `eliminate` and `Elimination` (WIDE-BAREISS): the rank, the pivot rows and columns, the two factors of the pivot
  rows, `lower` and `upper`, the reduced rows, the null space and, for a square matrix, the determinant, by an
  elimination free of fractions: each row cleared of its denominators, and each step dividing exactly by the pivot
  before, so that every whole number held is a minor of the cleared rows. `BudgetSpent` with the matrix's budget
  where a number held or a reduced part of a result needs more limbs; nothing partial is returned.
- `Pivot` (WIDE-BAREISS): the row taken in each pivot column, `First` (the default), the first row not yet taken whose
  entry is not zero, or `FewestBits`, the one whose number held has the fewest bits, the first on a tie. The rank, the
  pivot columns, the reduced rows, the null space and the determinant are the same under both; the pivot rows, the
  two factors and a refusal past the budget may differ, each way.
- `solve` and `Solution` (WIDE-BAREISS): a point `x` with `A x = b`, its free columns zero, or a combination `y` of the
  rows with `y A = 0` and `y b = 1`, which proves that no point exists (Dantzig 1963, §4-1).
- `verify_elimination` and `verify_solution` (WIDE-BAREISS): the reasons a claimed elimination or solution is not one
  of the matrix, empty where it is, read against the matrix and the right-hand side alone. They call nothing of the
  methods, and never refuse a value the methods give; a quantity past the ceiling of 4,096 limbs, which only a forged
  value can need, is `BudgetSpent`
  ([§6.71 of the design](FASTWSP-SPEC-LLD.md#671-the-rank-the-null-space-and-the-determinant-of-a-matrix-of-wide-fractions-and-a-solution-of-a-x--b-or-its-refutation-wide-bareiss)).
- Python `fastwsp.ground.wide`: `Matrix(rows, columns, entries, budget=64)`, entries any exact number, `eliminate(a,
  pivot="first")`, `solve(a, b, pivot="first")`, the words `"first"` and `"fewest_bits"`, `Elimination`, `Solution`
  with `Solution.solved(x)` and `Solution.refuted(y)`, `verify_elimination` and `verify_solution`, each list a tuple
  and the null space a tuple of tuples. JavaScript `ground.wide`: `Matrix`, `Elimination`, `Solution`, `eliminate(a,
  pivot)`, `solve(a, b, pivot)`, `verifyElimination` and `verifySolution`, `undefined` and `null` the default rule,
  an entry an exact number as text, a `BigInt`, a safe integer or a class whose text is one.

### Fixed

- `check_division` and `check_fraction` were refused with `BudgetSpent` where their method's true answer reaches the
  ceiling of 4,096 limbs, since they formed their products at the ceiling: `check_division(−(2²⁶²¹⁴⁴ − 1), 2, …)` of
  `div_rem`'s own answer, and `check_fraction` of `(2²⁶²¹⁴⁴ − 1)/(2²⁶²¹⁴³ + 1)`, whose parts share the factor 3. Both now
  form their products with no budget and answer: true for the method's answer, false for any other. The other
  checkers of `ground::wide` already answered at the ceiling.

### Tests

- The worked matrices M1 to M15 and systems S1 to S13, every byte and digest equal in Rust, Python and JavaScript; the
  extremes of no row, no column, `i128::MIN` and the ends of `i128`; every matrix of up to six entries from
  `{−1, 0, 1, 2}` under both rules, the five values that do not depend on the rule equal on all 8,619 and the pivot
  rows differing on 1,983; seeded matrices of fractions up to 8 × 8 and systems, each value held to its laws on Python's
  `Fraction`s and on `BigInt`s; the two systems of Dantzig's §4-1 as examples; one system refuted under each rule by
  a different combination, each a proof; two matrices whose refusal at a budget of one limb falls on each rule in turn;
  forged eliminations and solutions, each field changed in turn, refused, and any multiple of a refutation passed;
  every refusal by its variant and operation; the checkers at the largest budget; and in Rust a test that reads the
  two checkers' sources and holds them apart from what they check. The memory run gains `wide-matrix-64` and
  `wide-matrix-cap` in Rust, Python and JavaScript.
- `check_division` and `check_fraction` at the ceiling, true for the method's answers and false for their neighbours,
  in Rust, Python and JavaScript, where the released tests held the refusal.

## 0.9.21

### Added

- `ground::wide::WideRational::whole` and `whole_of` (WIDE-ROUND): the whole number a `Rounding` gives of a wide
  fraction, as a `WideInteger` at its budget, or of a `num::Rational`, as an `i128`: the floor (`Floor`), the ceiling
  (`Ceiling`), the truncation (`TowardsZero`) or the nearest with a tie to the even one (`NearestEven`, the default).
  Neither refuses.
- `WideRational::round_to` and `round_of` (WIDE-ROUND): the multiple of `10^-digits` a `Rounding` gives, a negative
  `digits` rounding to tens, hundreds and so on; `round_of` with `NearestEven` is `Rational::round`, refused exactly
  where it is refused, and `round_to` is refused with `BudgetSpent` where the power of ten, the scaled value or the
  result passes the value's budget, a power past it before it is formed.
- `WideInteger::div_rem_rounded` (WIDE-ROUND): the quotient a `Rounding` gives of one wide whole number by another,
  and the remainder `n − d·q`, below the divisor's magnitude and on the side its rounding gives: `Floor` is Python's
  `//` and `%`, and `TowardsZero` is Rust's `/` and `%` and JavaScript's on `BigInt`. `div_rem` stays Euclidean and
  unchanged.
- `check_whole`, `check_rounded` and `check_division_rounded` (WIDE-ROUND): a claimed whole number, decimal place or
  quotient with its remainder, decided by the order of fractions, the claim's place on the grid and the side of the
  remainder, with no budget on their products, so that none refuses an answer the methods give. They call nothing of
  the methods they check; `check_whole` refuses nothing, `check_division_rounded` only a divisor of zero, and
  `check_rounded` only a power of ten past the ceiling of 4,096 limbs
  ([§6.70 of the design](FASTWSP-SPEC-LLD.md#670-an-exact-number-to-a-whole-number-or-a-decimal-place-in-a-chosen-direction-and-a-quotient-by-a-chosen-rounding-wide-round)).
- Python `fastwsp.ground.wide`: `WideRational.whole(rounding="nearest_even")`, `WideRational.round_to(digits,
  rounding="nearest_even")`, `WideInteger.div_rem_rounded(divisor, rounding)`, `whole_of`, `round_of`, `check_whole`,
  `check_rounded` and `check_division_rounded(dividend, divisor, claimed, rounding)`, a rounding one of the words
  `"nearest_even"`, `"floor"`, `"ceiling"` and `"towards_zero"`; `WideInteger`'s `//`, `%` and `divmod`, the floor,
  as `int` gives them, with an `int` on either side, `divmod` a tuple; and `round(x)` and `round(x, n)` of a
  `WideRational`, a tie to the even one, as on a `Rational`. JavaScript `ground.wide`: `WideRational.whole`,
  `roundTo`, `WideInteger.divRemRounded`, `wholeOf`, whose whole number is its decimal text, `roundOf`, `checkWhole`,
  `checkRounded` and `checkDivisionRounded`, with the same words, a rounding left out, `undefined` or `null` taking
  its default where Python has one and refused by `divRemRounded` and `checkDivisionRounded`.

### Fixed

- Python `math.floor` and `math.ceil` of a `Rational` or a `WideRational` were read through a float, and so were wrong
  past 2⁵³: `math.floor(Rational(2**100 + 1))` was one below the value. Both now give the `int` of the exact value,
  and `math.trunc` and `int`, which truncates, are defined, as on a `Fraction`, where they were a `TypeError`.
- The documentation of JavaScript's `Rational.toNumber` and of `net::evaluate`'s float mode said they give the nearest
  float; both use `Rational::to_f64`, within three units in the last place and the nearest where the numerator and
  the denominator are below 2⁵³, and now say so, naming `f64_of` and `nearest_f64_of` for the nearest. No result
  changes.

### Tests

- The worked figures in Rust, Python and JavaScript: −7/2, ±5/2, 7/2, ±1/3, 2¹⁰⁰ + 1, (2¹⁰⁰ + 1)/2 and the ends of
  `i128` over 2 and 3 to whole numbers, eight fractions to decimal places, and nine quotients with their remainders,
  in every direction, each checked and its neighbours refused; every claim near the answer for small fractions and
  quotients; Boute's three conditions and the side of the remainder on small, extreme and seeded numbers of up to 64
  limbs, against `i128`'s, Python's and `BigInt`'s own division; `whole_of` and `round_of` against `Rational::round`
  and against `WideRational` at two limbs; the laws of order, sign, whole shifts, monotony and decimal places, with a
  decimal enclosure; the answers at the ceiling of 4,096 limbs, each checked; every refusal by its operation; and in
  Rust a test that reads the three checkers' sources and holds them apart from what they check. In Python, the floor,
  the ceiling, the truncation, `int` and `round` of a `Rational` and a `WideRational` against `fractions.Fraction` on
  every fraction of parts below 2⁸, at the ends of `i128`, past 2⁵³ and on seeded fractions of up to 64 limbs.
  The built packages are held to a plain reference written apart, the part of `tests/reference/wide.py` for these
  roundings (each direction's whole number from the largest whole number at or below the value, searched bit by bit
  and held to its definition, each decimal place the multiple of 10^−d chosen the same way, each quotient held to
  Boute's three conditions), in Python on every fraction p/q with |p| and q up to 36, every quotient of n from −40 to
  40 by d from −12 to 12, digits from −6 to 6 on a grid and at the ends of `i128` and `i32`, parts that fill the budget
  and the answers at the ceiling, and in JavaScript to a model written in the test on `BigInt`s; claims forged one way
  at a time, a whole number one either way, the other neighbour, a decimal place a step or a tenth of a step either
  way or at another place, a quotient one either way with its remainder made to fit, a remainder on the wrong side or
  of the divisor's magnitude, are each refused where the reference refuses them.

## 0.9.20

### Added

- `ground::wide::Rounding`, `Edge`, `WideRational::to_f64` and `f64_of` (WIDE-FLOAT): a wide fraction, or a
  `num::Rational`, as a 64-bit float in a chosen direction, to nearest with a tie to the even float (the default),
  towards −∞ (`Floor`), towards +∞ (`Ceiling`) or towards zero, each first as if the exponent were unbounded, the
  subnormal floats included and a zero result keeping the value's sign; and past the largest finite float the chosen
  edge: refused with `Overflow` (the default), the directions read on the floats with the two infinities added
  (`Extended`), or the largest finite float with the value's sign (`Largest`). `nearest_f64` is `to_f64` with the two
  defaults, and `nearest_f64_of` is `f64_of` to nearest. `f64_of` and `nearest_f64_of` never refuse.
- `WideRational::enclose_f64` (WIDE-FLOAT): the largest float at or below a wide fraction and the smallest at or above
  it, one float where the fraction is one; under `Refuse` it is refused where an end would pass the largest finite
  float, under `Extended` that end is an infinity, and `Largest` is refused for every value, since a saturated end
  would not hold it.
- `WideRational::from_f64` (WIDE-FLOAT): every finite float as its exact fraction, read from its bits, in at most 17
  limbs, −0.0 as 0; NaN and the infinities are refused with `OutsideDomain`, and a part past the budget with
  `BudgetSpent`.
- `check_f64`, `check_f64_exact`, `check_nearest_exact` and `check_enclosure` (WIDE-FLOAT): a claimed float read by
  its bits, or a claimed exact number read by its value, decided at the claim's own scale against the midpoints to its
  neighbours, or against the neighbours themselves for a direction, by the order of fractions; a zero claimed by its
  value matches either zero. They call nothing of the methods they check and refuse nothing
  ([§6.69 of the design](FASTWSP-SPEC-LLD.md#669-a-wide-fraction-as-a-double-in-a-chosen-direction-and-a-double-as-a-wide-fraction-wide-float)).
- Python `fastwsp.ground.wide`: `WideRational.to_f64(rounding="nearest_even", edge="refuse")`,
  `enclose_f64(edge="refuse")`, which gives a tuple, `WideRational.from_f64(x, budget=64)`, which takes a `float`
  alone, `f64_of`, `nearest_f64_of`, `check_f64`, `check_f64_exact`, `check_nearest_exact` and `check_enclosure`;
  a direction is one of the words `"nearest_even"`, `"floor"`, `"ceiling"` and `"towards_zero"`, an edge one of
  `"refuse"`, `"extended"` and `"largest"`, and any other word is refused with `OutsideDomain`. JavaScript
  `ground.wide`: `toF64`, `encloseF64`, which gives a frozen array, `WideRational.fromF64`, `f64Of`, `nearestF64Of`,
  `checkF64`, `checkF64Exact`, `checkNearestExact` and `checkEnclosure`, with the same words, a choice left out,
  `undefined` or `null` taking its default.

### Changed

- Python `check_nearest(value, claimed)` takes for `value` an exact number of any size, as `check_nearest_exact`
  does: a `WideRational`, a `WideInteger`, a `Rational`, an `int` or a `Fraction`. A `float` value is refused with
  `InexactRefused` and text with `OutsideDomain`; the claim is still a `float` and nothing else.

### Fixed

- Python `WideRational.from_rational(x, budget)` reads an `int` or a `Fraction` of any size exactly, and refuses it
  with `BudgetSpent` only past `budget`, where a part past 127 bits was refused with `Overflow` at any budget; a
  `WideRational` or a `WideInteger` given is restated at `budget`. A `bool` is now refused with `OutsideDomain`, as
  the `WideRational` constructor refuses one, where it was read as 0 or 1.

### Tests

- The worked figures in Rust, Python and JavaScript: 1/3, −1/3, 1/10, 2¹⁰²⁴ − 2⁹⁷¹ + 1, ±2¹¹⁰⁰ and ±1/2¹¹⁰⁰ in
  every direction under every edge, bit for bit, with their enclosures, the exact values of seven floats and fourteen
  exact claims. Every direction under every edge at the largest finite float, at the value where each direction
  passes it, at the zeros, the least subnormal and the least normal, a hair either side and in both signs, against
  the definitions, with the checkers passing the result and refusing its neighbours, the other zero, the largest
  float, the infinities and a NaN; the round trip of every boundary float and of seeded bit patterns through
  `from_f64`; the exact and the float claims agreeing; the float of a `Rational` against the plain reference's
  nearest float in Python; and a share of `measure::score::pairs_in_order` to its nearest float and back. In Rust a
  test reads the four checkers' sources and holds them apart from what they check. The built packages are held to a
  plain reference written apart, the part of `tests/reference/wide.py` for these floats (each direction by its
  definition, the two floats either side found by `math.nextafter` and compared as fractions), in Python on every
  fraction of parts below 64, floats of five significands at 124 exponents with the midpoints to their neighbours,
  every threshold of the edge, fractions of two 4,096-limb parts and seeded bit patterns, and in JavaScript to a
  model written in the test, a bisection over the ordered floats on `BigInt`s; claims forged one way at a time, a
  float a step either way, the other sign, the other zero, an exact claim that is no float's value and an enclosure
  with an end moved or its ends swapped, are each refused where the reference refuses them.

## 0.9.19

### Added

- `ground::wide::WideInteger::sqrt_rem`, `Root` and `check_root` (WIDE-INTEGER): the floor of a square root with its
  remainder, the one pair with s² + r = n and 0 ≤ r ≤ 2s, both at the number's budget, by Newton's iteration on whole
  numbers (Brent & Zimmermann's SqrtInt) from two to the power of half the bit length, rounded up; a number below zero
  is refused. `check_root` decides a claimed root and remainder by its signs and sizes, then one product and one sum,
  and never divides.
- `ground::wide::WideRational::nearest_f64` and `check_nearest` (WIDE-RATIONAL): the nearest 64-bit float to a wide
  fraction, a tie going to the even one, the subnormal floats included and a zero keeping the fraction's sign, by one
  long division of whole numbers rounded by its doubled remainder; a fraction of magnitude 2¹⁰²⁴ − 2⁹⁷⁰ or more, whose
  nearest float would pass the largest finite one, is refused with `Overflow`. `check_nearest` reads a claimed float
  by its bits and decides it against the midpoints to its two neighbours by the order of fractions, so it refuses
  nothing, whatever the size of the fraction
  ([§6.48 of the design](FASTWSP-SPEC-LLD.md#648-whole-numbers-and-fractions-of-any-size-under-a-budget-of-limbs-wide-integer-wide-rational)).
- Python `fastwsp.ground.wide`: `WideInteger.sqrt_rem()`, `Root(root, remainder)`, `check_root`,
  `WideRational.nearest_f64()`, `float(x)` and `check_nearest(value, claimed)`, which takes a `float` and refuses
  anything else; JavaScript `ground.wide`: `sqrtRem()`, `Root`, `checkRoot`, `nearestF64()` and `checkNearest`, which
  takes a `number` and refuses anything else.
- The worked numbers of Brent & Zimmermann (2010) for the square root among the tests: the root of 123 456 789,
  11 111 with the remainder 2 468, and the values SqrtInt passes through from that number and from 12 000 (p. 26).
- The memory cases `wide-sqrt-4096` and `wide-nearest-4096`, in Rust, Python and JavaScript: the root of the largest
  number of 4,096 limbs with its check, at a peak of 114,720 bytes in Rust, and the nearest float to a fraction of two
  parts of 4,096 limbs with its check, at 131,120.
- `tests/reference/wide.py` gains a plain reference for the square root and the nearest float, the slow and obvious
  method in standard-library Python, written apart from the crate: the root as the largest whole number whose square
  is not above the number, by bisection, with its remainder; the nearest float by its definition, the two floats
  either side of the value found by `math.nextafter` and compared with it as `Fraction`s, the nearer taken and a tie
  to the even one; and each check's verdict by its stated rule. `tests/test_wide.py` holds the built package to it on
  every number to 2¹⁶, squares and their neighbours at every power of two below 2²⁶⁰ and at limb boundaries to the
  ceiling, every fraction of parts below 2⁸, floats of three significands at every exponent with the midpoints to their
  neighbours, the boundary of the refusal, fractions of two 4,096-limb parts, and claims forged one way at a time,
  each refused while the true one passes; `tests/test_js_wide.mjs` holds the npm package to the same rows and
  verdicts.

### Changed

- The registry entries of WIDE-INTEGER and WIDE-RATIONAL name the new items, the square root and the rounding as read
  in Brent & Zimmermann, and what the library does differently: the start of the iteration, the remainder given with
  the root, the subnormal floats where the book's three steps of its page 88 give zero, and a refusal where the book
  says the standard gives an infinity.

## 0.9.18

### Added

- `measure::score::pairs_in_order`, `PairsFold`, `PairsInOrder` and `MAX_SCORES` (SCORE-PAIRS-IN-ORDER): for the
  scores of a high side and a low side, the pairs of one item of each that the score puts in order, those it ties
  and those it puts the wrong way, counted exactly, and their share with a tied pair one half, which is Mann and
  Whitney's U over the number of pairs where no score is tied; the share over no pair is no value, and `twice`, the
  pairs in order counted twice and the tied once, is given whole. `PairsFold` holds each distinct score with its
  count on each side, takes items one at a time or by count and merges with another fold, and its result walks the
  distinct scores once in order; it is refused past 65,536 distinct scores, past 2⁶⁴ − 1 items on a side and at 2¹²⁶
  pairs. `check_pairs` decides a claimed result by comparing every pair within a stated budget, and calls nothing of
  the method. Canonical bytes, a SHA-256 digest and `read`
  ([§6.68 of the design](FASTWSP-SPEC-LLD.md#668-the-share-of-pairs-a-score-puts-in-order-score-pairs-in-order)).
- Python `fastwsp.measure.score`: `PairsFold`, `PairsInOrder`, `pairs_in_order` and `check_pairs`, a score an `int`
  or a `Fraction`, a float score refused as inexact, and the share a `Fraction` or `None`; JavaScript
  `measure.score`: `PairsFold`, `PairsInOrder`, `pairsInOrder` and `checkPairs`, a score a safe integer, a `BigInt` or
  exact text, the three counts and `twice` decimal text, a side a number or a `BigInt` past 2⁵³ − 1, and the share
  exact text or `undefined`.
- The memory case `score-pairs`, in Rust, Python and JavaScript: 200,000 items over the most distinct scores a fold
  holds, 65,536, folded and their pairs counted, at a peak of 4,744,320 bytes in Rust.
- `tests/reference/score.py` gains a plain reference for the pairs in order, the slow and obvious method in
  standard-library Python, written apart from the crate: every pair of a high score and a low one compared one by one,
  the share as a `Fraction`, the fold a plain multiset of sides and scores merged by adding counts, the bytes, and the
  check counting every pair within its budget. `tests/test_score_reference.py` holds the built package to it on every
  pair of lists of up to four scores over three values and of up to three at the ends of `i128`, every order within a
  side, the sides swapped, every stream of up to four items cut and merged in every order, Mann and Whitney's example
  and Table I, every limit at its value and one past, every refusal in its order and its words, and claims forged one
  way at a time, each refused while the true one passes; `tests/test_js_score_reference.mjs` holds the npm package to
  the same counts and verdicts.

## 0.9.17

### Added

- `ground::graph::strong_components`, `StrongComponents` and `strong_check` (GRAPH-STRONG): the strongly connected
  parts of weighted rows, their edges read with direction and their weights not at all, by Tarjan's (1972)
  depth-first search with a stack of its own in place of recursion, so that no input is too deep for it. The parts
  are numbered so that every edge between two goes from a lower number to a higher, and `StrongComponents::order`
  lists the nodes in that order, which, where the rows have no cycle, is an order in which every edge goes forward.
  Each node is given with its part, its parent and depth in a tree out of its part's least node and in a tree into
  it, by shortest paths inside the part, and a cycle is named where the rows have one: the root alone where it has an
  edge to itself, or the path of the tree out of the root to the least node with an edge back to it, in the part of
  least number that holds one. `strong_check(rows, parts)` reads the rows and the parts and nothing else, and passes
  only where they are the strongly connected parts of the rows in an order the edges follow, with a cycle of the rows
  named or none there to name; it refuses with `OutsideDomain`, naming the first node or edge that fails, and passes
  any true witness of the same parts, not only the one `strong_components` gives. `StrongComponents::from_parts`
  makes a value from its six lists so that a witness from elsewhere can be put to the check; it refuses lists of
  unequal lengths and a part number not below the number of nodes. `StrongComponents::bytes` is one line and twenty
  bytes a node and four a node of the cycle, and `digest` its SHA-256. In Python:
  `fastwsp.ground.graph.strong_components`, `StrongComponents` and `strong_check`, the lists as lists of whole numbers.
  In JavaScript: `ground.graph.strongComponents`, `StrongComponents` and `strongCheck`, the lists as `Uint32Array`
  ([§6.67 of the design](FASTWSP-SPEC-LLD.md#667-strongly-connected-parts-in-an-order-the-edges-follow-and-a-cycle-where-there-is-one-graph-strong)).
- The memory case `strong`, in Rust, Python and JavaScript: the strongly connected parts of a ring of 100,000 nodes
  found and checked, held in Rust to the bounds the design states.

### Fixed

- `ground::align::edit_script` and `diff_script`, and the same functions in Python and JavaScript, reserve the room
  for a script's runs, `2·min(m, n) + 1` of 16 bytes each, the most a script can have, with the table and the two
  rows, before the first cell. A reservation of the runs that failed was refused after the whole table had been
  filled; every refusal for want of memory is now made before any two tokens are compared, as [§6.41 of the
  design](FASTWSP-SPEC-LLD.md#641-two-token-sequences-side-by-side-align-edit-align-diff) says. The scripts are the
  same.

## 0.9.16

### Added

- `ground::align::common_runs`, `SharedRuns` and `MAX_RUNS` (ALIGN-COMMON-RUN): every maximal run of at least a
  stated number of tokens that two token sequences share, each with its position in both and its length, strictly in
  order of the two positions, found by one walk along each diagonal of the two sequences' pairs, with no table and no
  index, and refused past 1,048,576 runs before anything is reserved. `SharedRuns::check` proves each run listed
  against the two sequences, every pair inside it equal and neither end extendable, with no allocation, and calls
  nothing of `common_runs`; it does not prove that none is missing. `window_pairs(width)` counts the position pairs
  at which the two sequences hold the same window of that width. Canonical text, a SHA-256 digest and `read`
  ([§6.66 of the design](FASTWSP-SPEC-LLD.md#666-shared-runs-and-the-overlap-of-windows-align-common-run-align-resemblance)).
- `ground::align::overlap`, `Overlap` and `MAX_WINDOWS` (ALIGN-RESEMBLANCE): the exact overlap of two sequences'
  sets of windows of a stated width, the different windows of each, those in both and the position pairs that hold
  equal windows, counted from the whole of both sequences by comparing whole tokens, with no sketch, no fingerprint
  and no sample; and the resemblance and the two containments of Broder, Glassman, Manasse and Zweig's account, as
  exact fractions, a ratio over no window refused. `Overlap::check` recounts by equality alone, with no order and
  no allocation, within a stated limit of comparisons, and `check_runs` ties the count of pairs to the shared runs
  of the same sequences without reading a token.
- Python `fastwsp.ground.align`: `SharedRuns`, `common_runs`, `Overlap` and `overlap`, the runs a list of
  `(i, j, l)` and the ratios a `Fraction`; JavaScript `ground.align`: `SharedRuns`, `commonRuns`, `Overlap` and
  `overlap`, the runs a frozen array, a count a number or a `BigInt` past 2⁵³ − 1, and a ratio exact text.
- The memory case `align-runs`, in Rust, Python and JavaScript: the shared runs of two sequences of 1,000 tokens, 132
  runs held in 3,168 bytes in Rust, then the overlap of their windows of 2, at a peak of 15,984 bytes in Rust.
- `tests/reference/align.py` gains a plain reference for the shared runs and the overlap of windows, the slow and
  obvious method in standard-library Python, written apart from the crate: every maximal run found by trying every
  pair of positions and extending both ways, the windows of each sequence held as sets of tuples, the three ratios
  as a `Fraction`, the canonical texts and digests, and each checker's verdict. `tests/test_align_reference.py`
  holds the built package to it on every pair of sequences of up to four tokens over three letters, the two domains
  of the design to their sums, the answer under a renaming of the tokens, every limit at its value and one past,
  every refusal in its order and its words, and forged runs, counts and texts, each refused while the true ones
  pass.

### Fixed

- The refusal of a table of one cell, two empty sequences at a stated product of 0, now reads "a table of 1 cell",
  where it read "1 cells"; every other refusal of `ground::align` reads as before.

## 0.9.15

### Added

- `make::concept::Context`, `Listing`, `next_intent`, `concepts`, `verify_listing`, `MAX_OBJECTS`,
  `MAX_ATTRIBUTES`, `MAX_CELLS` and `MAX_LISTED` (CONCEPT-CLOSURE), in the new module `make::concept`: a table of
  objects and attributes, each object's row a `Bits` set of the attributes it has, taken and not copied, and its
  closed sets, each set of attributes that is everything its group of objects shares, the group being every object
  that has them all. `next_intent` gives the closed set that follows any set in one order, fixed by the smallest
  attribute in which two sets differ, the set that holds it coming later; `concepts` lists the next closed sets from
  any set, up to a stated count, as a `Listing` that goes on from its last set with nothing changed. Up to 1,024
  attributes, 65,536 objects, 4,194,304 cells and 65,536 sets a listing. `verify_listing` reads the table and the
  listing alone, closing each set by its own scan: a whole listing by meeting every listed set with every row, a part
  by testing each set to be the next after the one before
  ([§6.65 of the design](FASTWSP-SPEC-LLD.md#665-the-closed-sets-of-a-table-and-the-fewest-rules-that-hold-in-it-concept-closure-concept-implications)).
- `make::concept::Basis`, `implications`, `verify_basis` and `MAX_RULES` (CONCEPT-IMPLICATIONS): the canonical base
  of the rules that hold in a table, one rule for each pseudo-closed set, its premise that set and its conclusion
  what the set's closure adds to it, the premises in the order: every rule of the table follows from it, and no list
  of fewer rules does, the minimal family of Guigues & Duquenne (1986), with the pseudo-closed sets as Borchmann
  (2012) defines them. The walk meets the closed and the pseudo-closed sets in the order, one unit of a stated budget
  each, and is refused with `BudgetSpent` past the budget and with `OutsideDomain` past 65,536 rules: no part of a
  base is given. `Basis::closure` is the least set that holds a set and keeps every rule. `verify_basis` proves from
  the table and the whole listing of its closed sets that a list of rules is the canonical base, calling nothing of
  what made it.
- Python `fastwsp.make.concept.Context`, `Listing`, `Basis`, `next_intent`, `concepts`, `verify_listing`,
  `implications` and `verify_basis`, a set given as any sequence of whole numbers and given back as a tuple of its
  members, an absent set `None`; JavaScript `make.concept.Context`, `Listing`, `Basis`, `nextIntent`, `concepts`,
  `verifyListing`, `implications` and `verifyBasis`, a set a frozen array of its members and an absent one
  `undefined`. The bindings live in `lib/python/src/concept.rs` and `lib/js/src/concept.rs`, and the Node tests in
  `tests/test_js_concept.mjs`.
- The memory case `concept`, in Rust, Python and JavaScript: the 4,096 closed sets of a table of 12 objects and 12
  attributes listed and checked, and the base of 2,016 rules of a table of 64 objects and 64 attributes made and
  checked, held in Rust to the bounds the design states.
- `tests/reference/concept.py`, a plain reference for the closed sets of a table and its canonical base, written
  apart from the method in standard-library Python, which tries every set of attributes;
  `tests/test_concept_reference.py` holds the built package to it on every table of up to four objects and four
  attributes, on tables crossing a word, on every limit and one past it, on the minimal nodes of Guigues & Duquenne
  (1986) by their own definitions, and on 141,103 forged listings and 75,200 forged bases.

## 0.9.14

### Added

- `ground::assign::matching`, `verify_matching`, `Matching`, `MAX_NODES` and `MAX_PAIRS` (ASSIGN-MATCHING): a
  largest pairing of a two-sided relation, left nodes and right nodes numbered apart, with a cover of its size, a set
  of nodes that holds an end of every pair, which proves the pairing largest. The cover is the one that holds every
  left node some smallest cover holds and every right node all of them hold, so it is the same whichever largest
  pairing is found. The pairing is found by passes of shortest augmenting paths, each search with a stack of its own.
  `verify_matching` reads the relation and the answer alone, tests that every pair of the answer is a pair of the
  relation before it counts, and calls nothing of `matching`. Canonical bytes, a SHA-256 digest and `read`
  ([§6.64 of the design](FASTWSP-SPEC-LLD.md#664-pairings-proved-by-a-cover-and-assignments-proved-by-their-prices-assign-matching-assign-cost)).
- `ground::assign::cheapest`, `verify_cheapest`, `Cheapest`, `Assignment`, `Only`, `cheapest_bytes`,
  `cheapest_read`, `cheapest_digest`, `MAX_SIDE`, `MAX_COST` and `MAX_PRICE` (ASSIGN-COST): a cheapest one-to-one
  assignment of the rows of a square table of whole-number costs to its columns, some cells forbidden, with a price
  for every row and column that proves it cheapest. Of several cheapest the least in order is given, with the
  greatest prices of the rows that are at most 0, and whether it is the only one is proved either way, by an order of
  the rows or by a second cheapest assignment. Where the allowed cells cannot seat every row, the answer is a largest
  pairing of them with its cover. Costs are at most `2^100` in size, so no sum leaves 128 bits; `verify_cheapest`
  reads the table and the answer alone and calls nothing of `cheapest`.
- Python `fastwsp.ground.assign`: `Matching`, `matching`, `verify_matching`, `Assignment`, `cheapest`,
  `verify_cheapest`, `cheapest_bytes`, `cheapest_read` and `cheapest_digest`, a forbidden cell `None` and an answer
  the tuple `("found", Assignment)` or `("short", Matching)`; JavaScript `ground.assign`, the same names in
  camelCase, a cost, a price and a total a `BigInt`, a forbidden cell `null` or `undefined`, and an answer a frozen
  pair.
- The memory cases `pairing` and `cheapest`, in Rust, Python and JavaScript: a largest pairing of 65,536 pairs
  between sides of 4,096, at a peak of 425,988 bytes in Rust, and a cheapest assignment of side 128 with one cell
  forbidden, at a peak of 201,720 bytes in Rust, each then checked.
- `tests/reference/assign.py` is a plain reference for the pairing and the assignment, the slow and obvious method
  in standard-library Python, written apart from the crate: a largest pairing by trying every pairing, the fixed
  cover by trying every set of left nodes, the least cheapest assignment by trying every permutation, the greatest
  prices by their definition, and each checker's verdict. `tests/test_assign_reference.py` holds the built package to
  it on every relation of up to 4 by 4, every table of side up to 3 over three costs and a forbidden cell, every table
  of side 4 over one cost and a forbidden cell, seeded tables of side 4 and 5, the sizes at their limits and one past,
  every refusal in its order and its words, and forged pairings, assignments and shortfalls, each refused while the
  true ones pass.

## 0.9.13

### Added

- `ground::num::Shown`, `Side`, `verify_reading` and `MAX_SHOWN_DIGITS` (NUM-SHOWN): a decimal as shown, read as
  every value that rounds to it. `Shown::read` takes a text of the form `-?[0-9]+(\.[0-9]+)?` with at most 36
  digits and gives its exact value with the two ends `lo` and `hi`, half a unit of its last place either side, which
  hold every value that any rule of rounding to nearest shows as that text; `Shown::new(value, digits)` takes a value
  already on its places, and `decimal()` writes it back. `against(q)` says whether every such value is below `q`, at
  or above it, or the text cannot tell, and never refuses. A shown number has canonical bytes and a SHA-256 digest,
  and `verify_reading` holds the ends and the side against the text by a scan of its own, calling nothing of the
  method
  ([§6.63 of the design](FASTWSP-SPEC-LLD.md#663-a-decimal-as-shown-a-fraction-rounded-by-chance-and-an-option-drawn-by-its-weight-num-shown-seed-round-seed-choice)).
- `ground::seed::round_onto`, `verify_rounded` and `Rounded` (SEED-ROUND): a fraction rounded onto a grid, up with
  the exact chance of its remainder, `(x - low) / grid`, decided by one uniform draw below its denominator, so the
  mean of the result is the fraction: stochastic rounding as Croci, Fasi, Higham, Mary & Mikaitis (2022) describe it,
  onto a grid of exact fractions. The answer is a pure function of the stream and the position it reads from, which
  it does not move, and records the words it read; `verify_rounded` replays the draw from the words.
- `ground::seed::choose`, `verify_choice`, `Choice`, `Scale` and `MAX_CHOICES` (SEED-CHOICE): one option of up to
  2²⁰ drawn in proportion to its weight, or to exp of it, with no float. An option is picked uniformly and accepted
  with its share of the largest weight, or by a coin of bias exp of its gap to the largest, made from uniform draws
  alone by Algorithm 1 of Canonne, Kamath & Steinke (2020), each of its coins of bias γ/K two draws; a refused round
  draws again, under a budget of draws. The answer records the position, the words read, the draws and the refused
  rounds, and `verify_choice` replays it at the level of words.
- Python `fastwsp.ground.num.Shown` and `verify_reading`, and `fastwsp.ground.seed.Rounded`, `round_onto`,
  `verify_rounded`, `Choice`, `choose` and `verify_choice`, a stream given as a seed and a name and a fraction a
  `Fraction`; JavaScript `ground.num.Shown` and `verifyReading`, and `ground.seed.Rounded`, `roundOnto`,
  `verifyRounded`, `Choice`, `choose` and `verifyChoice`, a fraction exact text and a position a `BigInt`.
- The memory case `seed-choice`, in Rust, Python and JavaScript: one draw from 2²⁰ weights of 1 and its check, held
  in Rust to at most 256 bytes and to nothing held.
- `tests/reference/num_shown.py`, a plain reference for a decimal as shown, written apart from the method in
  standard-library Python, which reads the text character by character; `tests/test_num_shown_reference.py` holds the
  built package to it on every decimal of up to two digits each side of the point and every whole number below
  10,000, either sign, on every text of up to four characters over the digits, the sign, the point and characters a
  decimal is not written with, on 36 digits split at every place and one more, on every value of up to four places
  `Shown::new` takes or refuses, and on every end and side forged.
- `tests/reference/seed_draw.py`, a plain reference for a rounding onto a grid and a weighted draw, written apart
  from the method in standard-library Python, its stream ported from the design of the seeded streams and held to
  `Seed.draw`; `tests/test_seed_draw_reference.py` holds the built package to it on every small fraction on six
  grids and every list of up to three weights or gaps at 65 positions of four streams, with their budgets, scalings
  and shifts, on weights at the extremes and 2²⁰ of them and one more, on every refusal in its order and its words,
  and on every field of 204 roundings and 208 draws forged in turn.

## 0.9.12

### Added

- `ground::vec::Int16Vectors` (VEC-INT16): vectors as int16 codes in [−32767, 32767], each vector with one dyadic
  scale, in the form of `Int8Vectors`: `from_f64`, `from_i64` and `from_sparse`, `code_dot`, `cosine`, `cosines`,
  and `similarity` and `bound` as exact numbers, with canonical bytes, a SHA-256 digest and `read`. The scale is the
  least 24-bit dyadic number `s` with `32767·s` at least the vector's peak, each code is rounded to the nearest, ties
  to even, and for the same values the bound is at most that of the int8 codes. Memory for the codes is reserved with a
  check, and its failure is refused as `Overflow`
  ([§6.62 of the design](FASTWSP-SPEC-LLD.md#662-int16-codes-and-the-space-a-vector-was-made-in-vec-int16-vec-space)).
- `ground::vec::Space`, `Family`, `Coding`, `Meeting`, `meet` and `verify_meeting` (VEC-SPACE): a space as a value,
  the digests of the splitter and of the rules that made a row, its hash family, its width and its coding, named by
  the SHA-256 of its six lines of text. `same` refuses two spaces whose digests differ, `counts` makes a row by the
  space's own hashing, and `holds_int8` and `holds_int16` hold a set of codes of its coding and width. `meet` refuses
  two rows of different spaces before it reads them, and otherwise tells a disjoint pair, which shares no slot, from
  a scored one, with the number of shared slots, the least of them and the exact dot product over them in `i128`,
  which may be 0. `verify_meeting` checks a meeting from the two spaces and rows alone, by digests it computes
  itself and a pass of its own, and never calls `meet`.
- Python `fastwsp.ground.vec.Int16Vectors`, `Space`, `Meeting`, `meet` and `verify_meeting`, a family and a coding
  as their words, `first` and `dot` `None` where there is none, and numpy reading the codes in place; JavaScript
  `ground.vec.Int16Vectors`, `Space`, `Meeting`, `meet` and `verifyMeeting`, the codes an `Int16Array`, a count a
  number while it is safe and a `BigInt` past it, `dot` decimal text and an absent value `undefined`.
- `tests/reference/vec.py` is a plain reference for the int16 codes, the space and the meeting, the slow and obvious
  method in standard-library Python, written apart from the crate; `tests/test_vec_reference.py` holds the built
  package to it on every small vector, pair, space, meeting and pair of rows, with their bytes and digests, on seeded
  vectors of doubles drawn over the whole range of `f64` and of whole numbers over all of `i64`, and on every byte of
  a worked value changed in turn, and gives the checker forged meetings and rows, each found while the true one
  passes.
- The memory run's cases `vectors-int16` and `meeting`, in Rust, Python and JavaScript: the 2,000 hashed sentences
  of `vectors` read as int16 codes, 16,464,064 bytes held in Rust, and two rows of 100,000 entries met and checked,
  the meeting at a peak of 236 bytes in Rust.

## 0.9.11

### Added

- `ground::tally::Association`, `order`, `check_association`, `check_enclosure` and `PLACES` (TALLY-ASSOCIATION):
  the association ratio of Church & Hanks (1990, §4), held as its counts, `pair`, `first`, `second`, `tokens` and the
  `reach` they were counted at, their window of w words being a reach of w − 1. `Association::of(fold, first,
  second)` takes them from a `PairFold`. `ratio()` is `pair·tokens / (first·second)` in lowest terms; `order` compares
  two ratios over their reaches and `exceeds(bits)` a ratio with `2^bits`, both by whole numbers alone, with no
  logarithm; `information()` and `adjusted()` give log₂ of the ratio and of the ratio over the reach, their
  adjustment for the window, as two fractions, whole multiples of 2⁻⁴⁸ at most 2⁻⁴⁴ and 20·2⁻⁴⁸ apart, with the value
  between them, the same on every platform and one point where the ratio is a power of two; `likelihood()` is
  `lex::pair_likelihood` of the same counts at reach 1. An association has canonical bytes and a SHA-256 digest.
  `check_association` counts the marks again for the two words in one pass, reading each mark at most three times
  whatever the reach, and `check_enclosure` forms each end's terms again by a ladder of its own, calling nothing of the
  method
  ([§6.61 of the design](FASTWSP-SPEC-LLD.md#661-the-association-ratio-of-two-words-its-order-exact-and-its-logarithm-enclosed-tally-association)).
- Python `fastwsp.ground.tally.Association`, `order`, `check_association` and `check_enclosure`, the ratio a
  `Fraction` and the ends a tuple of two; JavaScript `ground.tally.Association`, `order`, `checkAssociation` and
  `checkEnclosure`, the ratio and the ends exact text.
- The memory run's case `tally-association`, in Rust, Python and JavaScript: 100,000 associations, each with both
  enclosures, its bytes and its order against the one before, held in Rust to the same peak as 10,000 and to nothing
  held.
- `tests/reference/tally.py` gains a plain reference for the association ratio, whose enclosure is a ladder of 700
  binary places; `tests/test_tally.py` holds the built package to it on every association with at most 12 tokens and
  a reach up to 3, and on the order of every two with at most 6 tokens.
- `tests/reference/tally_association.py`, a second plain reference for the association ratio written apart from the
  crate and from the first, which forms the method's ends from the definition and decides whether two ends hold the
  value by a ladder of powers of two of its own; `tests/test_tally_association_reference.py` holds the built package
  to it on every short sequence of marks with every count forged by one, on every small association and the order of
  every two, on 3,000 drawn by a seed with counts up to 2⁶⁴ − 1, on every byte of four values forged and on forged
  ends.

## 0.9.10

### Added

- `measure::ledger::Claim`, `Verdict`, `verify_claim`, `MAX_REASONS` and `MAX_REASON_BYTES` (LEDGER-CLAIM): the
  record of one check, as a record in the ledger's one form. It holds the SHA-256 and the length of a claim's bytes
  and of its certificate's, the checker's name, the verdict and the checker's reasons. A verdict is one of four
  words, none folded into another: `holds` and `nothing` carry no reason, `refused` and `unevaluated` one or more.
  The library runs no checker; the verdict is handed in. `verify_claim` gives the reasons a record is not that of
  the check handed in, whatever `prev` it is chained after, and builds no `Claim`
  ([§6.59 of the design](FASTWSP-SPEC-LLD.md#659-a-check-on-record-the-ruling-in-force-and-what-a-comparison-met-ledger-claim-ledger-supersede-ledger-exposure)).
- `measure::ledger::Ruling`, `Succession`, `Standing`, `in_force`, `verify_in_force` and `MAX_RULINGS`
  (LEDGER-SUPERSEDE): rulings for a key, each chained after the one it replaces, its id the SHA-256 of its bytes,
  and read back from those bytes by `Ruling::read`. `in_force` gives how a key stands in a list: absent, one chain
  with its last ruling in force, a fork with the rulings that replace one id, or a ruling whose predecessor is not
  there. The answer is the same for any order of the list and any ruling given again, and a fork is never resolved.
  `verify_in_force` checks an answer from the list alone and accepts every true witness of a fork or a missing link.
- `measure::ledger::Exposure`, `Sight`, `exposure`, `verify_exposure`, `MAX_DIFFER` and `MAX_RECOUNT`
  (LEDGER-EXPOSURE): the calls a comparison met, counted against each argument where two routes can differ, with
  their sum, the differing arguments met, the share exposed over calls as an exact `Rational`, and one of the words
  `exposed`, `blind` and `nothing`, recorded with the digests of both lists. `verify_exposure` counts again by the
  plain method. At most 2¹⁵ differing arguments and 2³⁰ calls times differing arguments are read.
- Python `fastwsp.measure.ledger.Claim`, `Ruling`, `Succession`, `Exposure`, `verify_claim`, `in_force`,
  `verify_in_force`, `exposure` and `verify_exposure`, the verdicts, standings and sights as their words, the
  reasons, ids and counts tuples, and the share a `Fraction` or `None`; JavaScript `measure.ledger.Claim`,
  `Ruling`, `Succession`, `Exposure`, `verifyClaim`, `inForce`, `verifyInForce`, `exposure` and `verifyExposure`, a
  count a number or a `BigInt` past 2⁵³ − 1 and the share exact text or `undefined`. On both, a claim, a succession
  and an exposure have `kind` and `fields()`, so `ledger.append(value.kind, value.fields())` chains one.
- The memory run's cases `claim-record`, `in-force` and `exposure`, in Rust, Python and JavaScript, each held in
  Rust to its figure of §6.59 (8,816, 524,288 and 49,152 bytes measured).
- `measure::stat::many_coders`, `verify_many_coders`, `ManyCoders` and `ManyCodersFold` (STAT-FLEISS): how far any
  number of coders agree beyond chance, with one distribution of the categories for all, multi-pi as Artstein &
  Poesio (2008) give it. Every item is judged by the same number of coders; the value holds the count of each
  category, the agreeing pairs of judgements, and the observed agreement, the expected and pi as exact fractions,
  with canonical bytes and a SHA-256 digest. The fold holds the count of each category, never the items, and takes
  an item's counts, the same row for many items, or one label a coder; folds of the same categories and coders
  merge. With two coders the value is `inter_coder`'s Scott's pi. An item with a gap or a judgement too many is
  refused, never filled, and so is a table whose judgements all fall in one category, where pi is 0/0.
  `verify_many_coders` reads the table again with its own counts and gives the reasons a value does not hold
  ([§6.60 of the design](FASTWSP-SPEC-LLD.md#660-many-coders-and-a-test-within-blocks-that-replays-stat-fleiss-stat-permutation-block)).
- `measure::stat::block_test`, `verify_block_test`, `BlockTest` and `Tail` (STAT-PERMUTATION-BLOCK): the permutation
  test within blocks with its statistic declared as data, a weighted sum, each place's weight times the value of the
  unit put there, judged at every arrangement where they number at most the draws and at the arrangements dealt from
  the seed otherwise, under the upper tail, the lower, or both by magnitude about zero; `p` is Phipson & Smyth's
  `(b + 1)/(m + 1)`. The answer is a value with its key (the blocks, the tail, the draws, the seed, the stream's name
  and the digest of the data), with canonical bytes and a SHA-256 digest, and `verify_block_test` replays it from
  the key and the data alone. At most 2¹⁶ units and 2²⁶ steps; past these a call is refused. `Permutations` and
  `PValue` are unchanged.
- Python `fastwsp.measure.stat.ManyCoders`, `ManyCodersFold`, `many_coders`, `verify_many_coders`, `BlockTest`,
  `block_test` and `verify_block_test`, the tail as its word; JavaScript `measure.stat.ManyCoders`,
  `ManyCodersFold`, `manyCoders`, `verifyManyCoders`, `BlockTest`, `blockTest` and `verifyBlockTest`, a fraction as
  its text and a count a number while it is safe, a `BigInt` past it, and the seed a `BigInt`.
- `tests/reference/stat.py` is a plain reference for the agreement of many coders and the block test, the slow and
  obvious method in standard-library Python, written apart from the crate; `tests/test_stat_reference.py` holds the
  built package to it on every small table and every small test, with the bytes of each answer, deals the drawn
  tests by its own port of the seeded stream, and gives each checker forged values, each found while the true one
  passes.
- The memory run's cases `many-coders` and `block-test`, in Rust, Python and JavaScript: a fold of three coders over
  65,536 categories and 100,000 items, and a test of 65,536 units in pairs with 100 arrangements drawn, held in Rust
  to the figures of §6.60.

## 0.9.9

### Fixed

- The test that holds `make::data::verify_bayes_prefix` apart from the method it checks reads the crate's own source,
  and looked for the checker's end as a line feed, a closing brace and a line feed. A checkout on Windows writes a
  carriage return before each line feed, so there the end was not found and the test failed, and 0.9.8, which
  carried it, was not published. The test now looks for a line feed and a closing brace, and reads the source both
  as it is checked out and with a carriage return before every line feed. The library is unchanged: this release is
  the first to publish the additions, changes and fixes listed under 0.9.8.

## 0.9.8

### Added

- `make::data::bayes_prefix`, `verify_bayes_prefix`, `BayesPrefix`, `BAYES_PREFIX_MAX_CLASSES` and
  `BAYES_PREFIX_MAX_WORK` (DATA-BAYES-PREFIX): the fewest words of a document that prove a naive Bayes fold's
  leading class ahead of every other by given odds, or that no prefix does. It is the stopping rule of the
  sequential probability ratio test, put on the fold's posterior: each score is held as an enclosure
  `[score, score + 2(1 + m))` after `m` words of the vocabulary, and a position is counted only where the lead less
  that width reaches the bar, `log2_fixed(odds)` at a whole power of two and 2 units more otherwise. So the leader's
  real posterior is above the odds times every other's, strictly, and its share above `odds/(odds + K − 1)`. A
  `BayesPrefix` holds the odds, the places, the bar, the document's length, the prefix or none, the words of the
  vocabulary in it, the leader and the runner-up there and the lower end of each one's score, with a canonical
  text, bytes and a SHA-256 digest; `verify_bayes_prefix` forms the scores again word by word from the fold's counts
  and gives the reasons a value is not the answer. At most 2¹⁶ classes and 2²⁴ words times classes are read; past
  these, or for a fold with a class of no documents, a call is refused. `NaiveBayesFold` is unchanged
  ([§6.57 of the design](FASTWSP-SPEC-LLD.md#657-the-fewest-words-that-prove-the-leading-class-data-bayes-prefix)).
- Python `fastwsp.make.data.BayesPrefix`, `bayes_prefix` and `verify_bayes_prefix`, the odds an `int` or a
  `Fraction` and `words` an `int` or `None`; JavaScript `make.data.BayesPrefix`, `bayesPrefix` and
  `verifyBayesPrefix`, the odds exact text, a score decimal text and `words` a number or `undefined`.
- The memory run's case `bayes-prefix`, in Rust, Python and JavaScript: a fold of 2¹⁶ classes, the method held in
  Rust to the `32K + 512` bytes of §6.57 (2,097,152 measured) and the checker to `16K + 512`.
- `tests/reference/data.py` is a plain reference for the naive Bayes prefix, the slow and obvious method in
  standard-library Python, written apart from the crate; `tests/test_data_reference.py` holds the built package to it
  on every small fold and document, 2,824,640 answers to the byte, each prefix that clears checked against the odds in
  exact fractions and each answer passing the checker, and gives the checker every field of an answer changed in
  turn: each is refused, by the constructor or with a reason, unless it is the answer at its own odds and places,
  and the true one passes beside it.
- `ground::pattern`, regular patterns over numbered symbols with "or", "and" and "not", matched by derivatives
  (PATTERN-DERIVATIVE). A `pattern::Pattern` is built by `Pattern::nothing()`, `Pattern::empty()`,
  `Pattern::symbols(ranges)`, a class of symbols given as ranges of 32-bit numbers, `Pattern::seq(parts)`,
  `Pattern::alt(parts)` and `Pattern::both(parts)`, each of any number of parts, `complement()` and `star()`, or read
  from its own text by `Pattern::read(text)`; it is kept in one normal form, and `kind()` (`pattern::Kind`),
  `parts()`, `ranges()`, `nodes()`, `nullable()`, `derivative(symbol)`, `text()`, `bytes()` and a SHA-256 `digest()`
  read it. `pattern::Automaton::compile(pattern, budget)` takes the pattern's derivatives into an automaton of at
  most `budget` states, a letter being a stretch of symbols that no class of the pattern tells apart, and refuses with
  `BudgetSpent` a pattern that needs more; the automaton gives `states()`, `cuts()`, `letter`, `next`, `accepts`,
  `alive`, `matches(text)`, `dead_at(text)`, the first position past which no continuation can match,
  `longest(text, start)` and `spans(text, budget)`, the leftmost-longest non-empty matches, with its own text,
  bytes and digest. `pattern::simulate(pattern, text)` decides a whole match by a second matcher that takes no
  derivative and builds no automaton, and `pattern::check_spans(pattern, text, spans)` gives the reasons a list of
  spans is not the leftmost-longest one, from that matcher alone. A pattern has at most 256 nodes (`MAX_NODES`), a
  class is handed at most 512 ranges (`MAX_RANGES`), an automaton has at most 1,024 letters (`MAX_LETTERS`) and a
  budget of at most 4,096 states (`MAX_STATES`), and the second matcher fills at most 2²² cells (`MAX_CELLS`); past
  these a call is refused ([§6.58 of the design](FASTWSP-SPEC-LLD.md#658-regular-patterns-with-intersection-and-complement-matched-by-derivatives-pattern-derivative)).
- Python `fastwsp.ground.pattern.Pattern`, `Automaton`, with `Automaton.compile`, `simulate` and `check_spans`, a
  text being `bytes`, a `bytearray` or a sequence of ints and a `str` refused; JavaScript `ground.pattern.Pattern`,
  `Automaton`, with `Automaton.compile`, `simulate` and `checkSpans`, a text being a `Uint8Array`, a `Uint32Array` or
  an array of whole numbers, and a JavaScript `Pattern` having `copy()`. The bytes and digests of a pattern and of
  its automaton are the same on the three.
- The memory run's cases `pattern-growth`, an automaton of 2,049 states of 4 letters, and `pattern-shared`, one of
  17 states of 1,024 letters whose states share one class's ranges, in Rust, Python and JavaScript, held in Rust to
  the figure of §6.58 for an automaton; and the regression case `pattern_derivatives`.
- `tests/reference/pattern.py` is a plain reference for the module, written apart from the crate in standard-library
  Python, which means a pattern by the sets of places each node can end at and takes no derivative to do so;
  `tests/test_pattern_reference.py` holds the built package to it on every small pattern, as written, against every
  short text, with the bytes of each value and automaton, gives the checker every other list of spans, each refused
  while the true one passes, and gives the reader every text one bit or one line away from a pattern's own.

### Changed

- The lowered estimate of WIDE-INTEGER's division, each digit of the quotient tested against the divisor's second
  digit before the product is subtracted, is credited to step D3 of Knuth's Algorithm D (The Art of Computer
  Programming, volume 2, §4.3.1), which has not yet been read here, in place of a source file, which was read only
  to find where the step comes from. Brent & Zimmermann (2010) stay the book read, and leave that step as their
  Exercise 1.20. The registry, the index, the attributions and the design say so; no code changed
  ([§6.48 of the design](FASTWSP-SPEC-LLD.md#648-whole-numbers-and-fractions-of-any-size-under-a-budget-of-limbs-wide-integer-wide-rational)).

### Fixed

- The refusals of `make::data::NaiveBayesFold` and `measure::stat::InterCoderFold` counted their classes as
  "classs" and their categories as "categorys", in `add`, `merge` and a label past the categories, in Rust, Python
  and JavaScript. They now say "1 class" and "2 classes", "1 category" and "2 categories"; each is held by a test on
  every surface. Nothing else in them changed
  ([§6.27](FASTWSP-SPEC-LLD.md#627-naive-bayes-counted-then-compiled-data-naive-bayes) and
  [§6.31 of the design](FASTWSP-SPEC-LLD.md#631-two-coders-agreement-beyond-chance-stat-cohen-kappa-stat-scott-pi)).

## 0.9.7

### Added

- `ground::fact`, a set of typed statements over numbers and two such sets joined (FACT-STORE, FACT-MERGE). A
  `fact::Fact` is a subject, a relation, a value (`fact::Value`: the number of a name or a whole number), whether it
  is denied, a source and a sureness from 0 to 1, the numbers being those of a `scan::Names` table. `fact::Store::new(
  names, single, limit)` holds statements as a set in one canonical order: `insert`, `len`, `get`, `contains`,
  `range(subject, relation)`, and `bytes()`, `digest()` and `Store::read(bytes, names, limit)`, the same bytes and
  digest for every order of arrival. `fact::merge(a, b)` is the union of two stores over one table, commutative,
  associative and idempotent, with nothing overwritten: where two holders disagree both statements stand.
  `count(found)` and `findings(found, skip, most)` give every agreement of two sources, every statement beside its
  denial and every two values where a relation allows one (`fact::Found`), each a `fact::Finding` with both
  witnesses, in pages of at most 65,536. `fact::verify_merge(a, b, merged)` and `fact::verify(store, found, findings,
  budget)` give the reasons a merged store or a list of findings is not exactly right, from the stores alone. A store
  holds at most 4,194,304 statements and refuses past its limit
  ([§6.55 of the design](FASTWSP-SPEC-LLD.md#655-statements-held-as-a-set-and-two-sets-joined-fact-store-fact-merge)). Python `fastwsp.ground.fact.Store`,
  `merge`, `findings_bytes`, `findings_digest`, `verify_merge` and `verify`, a statement the tuple `(subject,
  relation, kind, value, denied, source, sureness)` and a finding `(found, first, second)`; JavaScript
  `ground.fact.Store`, `merge`, `findingsBytes`, `findingsDigest`, `verifyMerge` and `verify`, a statement a frozen
  record whose whole value is its decimal text and whose sureness is exact text. The digests of a store and of a list
  of findings are the same on the three.
- The memory run's cases `fact-store` and `fact-merge`, in Rust, Python and JavaScript, and the regression case
  `fact_store_and_merge`. In Rust a store of 100,000 statements holds 10,485,764 bytes, 131,072 places of 80 and its
  one single relation, and two such stores joined, with a page of 65,536 findings, 27,534,340, the figures §6.55
  gives.
- `measure::rank::best_match`, `match_terms`, `match_slack`, `verify_match` and `Match` (RANK-MATCH): the best match
  for a query as one tie group, or nothing. The score is BM25's with each term's part floored at 0, so a term found
  in half the collection or more adds nothing and never takes away; `match_terms` gives the sum each query term
  carries for one document. `best_match` scores every document in whole numbers and gives the decision to
  `ground::pick::decide` under the caller's rule, its margin widened by `match_slack`, 3 units for every place of the
  query whose term can add, which is how far a computed score may lie below the real one. So every document outside
  the tie group is below the best, in the real scores, by more than the caller's margin; where the best fails the
  rule's floor, or there is no document, the answer is nothing; and it never picks among the tied. A `Match` holds
  the slack, the decision and the sums each term carried for each tied document, with a canonical text, bytes and a
  SHA-256 digest, and `verify_match` computes it again from the collection's counts and gives the reasons it does
  not hold. At most 2¹⁶ documents, 2¹⁶ query terms and 2¹⁸ carried pairs are read; past these a call is refused.
  `Collection::bm25` and `Collection::rank` are unchanged
  ([§6.56 of the design](FASTWSP-SPEC-LLD.md#656-a-match-that-can-say-nothing-or-these-tie-rank-match)).
- Python `fastwsp.measure.rank.Match`, `best_match`, `match_terms`, `match_slack` and `verify_match`, the rule and
  the decision those of `fastwsp.ground.pick`; JavaScript `measure.rank.Match`, `bestMatch`, `matchTerms`,
  `matchSlack` and `verifyMatch`, a sum as decimal text.
- The memory run's case `match`, in Rust, Python and JavaScript: the BM25 case's 1,000 documents matched for its
  query of five terms under a margin that ties them all, held in Rust to the figure of §6.56 for a match.

## 0.9.6

### Fixed

- `ground::lp::verify_feasible` refused with `Overflow` true answers that `feasible` itself gave, where a product or
  a part of a sum of the check passed 128 bits: `x_1 ≤ −2¹²⁷` with `2¹²⁶ x_0 − x_1 < M` at `(−1/2¹²⁵, −2¹²⁷)`, or a
  product with no lowest terms in 128 bits. Every sum of the check is now exact, held over the least common
  multiple of its products' denominators in whole numbers of up to 4,096 limbs (`ground::wide`), and a product is
  added in time linear in the limbs held. No answer of `feasible` comes near that ceiling, so every one is passed; a
  forged answer that used to end in `Overflow` now gets its reasons, `M/2 − M` is `−M/2` and `M + M − M` is `M`.
  LP-STRICT now rests on WIDE-INTEGER and WIDE-RATIONAL
  ([§6.43 of the design](FASTWSP-SPEC-LLD.md#643-rows-with-strict-ones-a-point-or-multipliers-that-refute-them-lp-strict)).
- `ground::lp::feasible` took the rows as given, and Bland's rule follows the order of the columns, so turning two
  rows round could decide a system one way and refuse it with `Overflow` the other: `x ≤ 0` with `−2¹²⁷ x ≤ 0`. The
  rows are now taken in one order of their own, by the bits their numbers are written in, fewest first, then by the
  numbers, then a row not strict before the same row strict, and the multipliers are given back in the rows' order.
  The same rows in any order get the same answer, or the same refusal. Every answer the tests pinned is unchanged.
- In Python a mark of `feasible` or `verify_feasible` that is not `True` or `False` raised the binding's own
  `TypeError`; it is now refused with `OutsideDomain`, under the operation `the marks of strict rows`, as JavaScript
  refuses it.
- `ground::align::edit_script` and `diff_script` kept their two rows of counts along the second sequence, so a
  script of none against many tokens took 16 bytes a cell more than the byte a cell the documents state: up to 1 GiB
  at the ceiling. The rows now run along the shorter sequence: the table is filled row by row when the second is the
  shorter and column by column when the first is, each cell from the same three cells and taking the same step, so
  the script is the same. A script's memory is `(m + 1)(n + 1) + 16·(min(m, n) + 1)` bytes and 16 bytes a run, and the
  memory run holds a script of 4,000,000 tokens against none, both ways round, within a byte a cell and 4 KiB
  ([§6.41 of the design](FASTWSP-SPEC-LLD.md#641-two-token-sequences-side-by-side-align-edit-align-diff)).
- In JavaScript the five functions of `ground.align` copied both token arrays into the module's memory before the
  size of the table was tested, so a call refused for its size first grew that memory, by 65 MB for a million tokens
  a side, and WebAssembly memory never shrinks. The size is now tested from the arrays' lengths first, with the
  core's own refusal word for word, and a refused call copies no token.
- `ground::lex::PunktContextFold::read`, and `Splitter::read` under it, tested each terminator against every one
  before it, so a record of many terminators was read in time quadratic in them: 2.4 s for 1.6 MB in release. A
  repeat is now found in a set, and 320,000 terminators read in 0.1 s
  ([§6.44 of the design](FASTWSP-SPEC-LLD.md#644-a-fold-written-carried-and-gone-on-with-lex-fold-bytes-graph-rows-bytes-rank-collection-bytes)).
- `ground::lex::PunktFold::read` took a type made of nothing but the full stop, which no call makes, and
  `result()` then divided by its length of 0: it refused with the error of an interval, or gave a type of length 0.
  It is now refused with the other types a fold cannot hold.
- In JavaScript `measure.rank.Collection`'s `documents`, `length`, `terms` and `containing()` were cast to a
  double, so a collection read with a count past 2⁵³ − 1 told it rounded: 9007199254740993 as 9007199254740992.
  Each is now a number, or a `BigInt` past 2⁵³ − 1, exact, as every other count of the binding is.
- Sentences of `ground::span` that said more than the code does. `convert` and `neighbours` refuse a text of
  another length in bytes and one the marks are found not to fit while it is read; any other text is the
  caller's to vouch for, with `check_index`, and the documents of the three surfaces now say so. In Python a text
  with a lone surrogate is refused by Python itself, with `UnicodeEncodeError`, before the crate reads a byte; in
  JavaScript a number from 2⁵³ is not exact and is refused with `OutsideDomain`, a `BigInt` past the range with
  `Overflow`; and the TypeScript type of the spans of `cover`, `checkCover`, `nest` and `checkNesting` now takes
  the records with `start`, `end` and `label` that the binding reads. Each is pinned by a test
  ([§6.42 of the design](FASTWSP-SPEC-LLD.md#642-offsets-in-three-units-a-tiling-and-a-forest-of-spans-span-units-span-cover-span-nest)).
- `ground::scan::Matcher::push`, `close` and `find` (SCAN-AHO-CORASICK) under a class walked, at each byte that
  settles, every name inside the longest match, and tested each against the byte before it, so a text could cost its
  length times `most_at_once()` and give few hits: with the names `xa`, `xaxa` and so on to 1,000 repeats under the
  class of `a`, 400,000 bytes of `xa` took a second. Whether a name inside a node stands is fixed by a byte of the
  node's own, so each node's link to the names inside it now goes, under a class, to the longest that stands, and the
  walk passes over every name that does not. A push of `n` bytes that gives `h` hits takes fewer than `2n` moves and
  at most `2(n + h)` steps, and the case above takes 2.5 ms. The hits, the bytes and the digests of tables, matchers,
  states and lists of hits are unchanged, and so are `most_at_once()` and the memory a matcher holds; while it is made
  it holds one byte a node more
  ([§6.45 of the design](FASTWSP-SPEC-LLD.md#645-a-table-of-names-and-every-place-they-stand-in-a-text-scan-trie-scan-aho-corasick)).

### Changed

- The credits of ALIGN-EDIT and ALIGN-DIFF are written again from Wagner & Fischer (1974), read by page: the distance
  is their table, filled by Algorithm X; their Algorithm Y reads a least trace back trying a deletion first, so the
  canonical script, which takes a kept token first, is the crate's choice; and the longest common subsequence from the
  same table, a change priced 2, is their §5, which ALIGN-DIFF no longer claims as its own. SCAN-TRIE is credited to
  Fredkin (1960), trie memory, in place of a dictionary entry, and SCAN-AHO-CORASICK to Aho & Corasick (1975) read by
  page: the goto, failure and output functions and Algorithms 1 to 4 as the paper numbers them, with what the crate
  adds, the boundary class, the scan across chunks, the budget of hits and the checker. The registry, the index, the
  attributions and the design say so
  ([§6.41](FASTWSP-SPEC-LLD.md#641-two-token-sequences-side-by-side-align-edit-align-diff) and
  [§6.45 of the design](FASTWSP-SPEC-LLD.md#645-a-table-of-names-and-every-place-they-stand-in-a-text-scan-trie-scan-aho-corasick)).

### Tests

- The papers' own examples, in Rust, Python and JavaScript: Wagner & Fischer's trace (p. 169) and its split (p. 171),
  with Algorithms X and Y and the costs of their §5 written out as printed; Aho & Corasick's Fig. 1 (p. 334), the goto,
  failure and output functions for `he`, `she`, `his` and `hers`, Fig. 2, the states on `ushers`, and Fig. 3
  (p. 339), the next move of each state on each byte; and Fredkin's Fig. 1 (p. 490), nine words in seventeen nodes.
  In the crate, every node's links under a class reach exactly the names that stand inside it.

## 0.9.5

### Added

- `ground::graph::components`, `Components`, `ComponentsFold` and `components_check` (GRAPH-COMPONENTS): the connected
  parts of weighted rows, their edges read without direction and their weights not at all, each part with a witness a
  check reads. `components(rows)` gives for each node the least node of its part, the other end of its parent edge and
  its depth. `ComponentsFold` finds the parts one edge at a time: `push(u, v)` says whether the edge joined two parts,
  the fold keeps only the edges that did, and two folds over the same nodes `merge`, so the parts do not depend on the
  order of the edges or on where a stream was cut. A fold takes at most 16,777,216 nodes
  (`PARTS_FOLD_MAX_NODES`) and holds at most 16 bytes a node. `components_check(rows, parts)` reads the rows and the
  parts and nothing else: every parent edge is an edge of the rows, the depths fall by one along the parents, no edge
  joins two parts, and each part is named by its least node; it refuses with `OutsideDomain`, naming the first node or
  edge that fails, and passes any true witness, not only the one `components` gives. `Components::from_parts` makes a
  value from its three lists so that a witness from elsewhere can be put to the check. `Components::bytes` is one
  line and twelve bytes a node, and `digest` its SHA-256. In Python: `fastwsp.ground.graph.components`, `Components`,
  `ComponentsFold` and `components_check`. In JavaScript: `ground.graph.components`, `Components`, `ComponentsFold` and
  `componentsCheck`, the lists as `Uint32Array`. Each part is held as a tree, as Galler & Fisher (1964) hold an
  equivalence class, the smaller tree hung under the larger; the witness is one of the connected components as
  McConnell, Mehlhorn, Näher & Schweitzer (2011) give it, each node with the parent edge and the number that Alkassar,
  Böhme, Mehlhorn & Rizkallah (2014) give for a connected graph. Nothing that existed changes its result ([§6.53 of the
  design](FASTWSP-SPEC-LLD.md#653-connected-parts-each-with-a-witness-the-check-reads-graph-components)).
- `measure::sample` (SAMPLE-QUANTILE, SAMPLE-PROPORTION): a sample quantile by a rule named by its number, and exact
  limits for a share of an endless pool. `quantile(sorted, p, rule)` takes a sample in order and one of the nine rules
  in common use, 1 to 9, with no default: with `h = n·p + m`, `j = ⌊h⌋` and `g = h − j`, the value is `(1 − γ)·x_j +
  γ·x_(j+1)`, where `m` and `γ` are the rule's; an index below 1 is the first value and one above `n` the last. A
  `Quantile` holds the two order statistics, their places, the weight and the value, all exact fractions, formed in wide
  numbers inside, so that only a weight or a value that does not fit is refused as `Overflow`. `proportion(successes,
  trials, alpha, bits, budget)` gives the limits of the shares under which a count as low and a count as high as the one
  seen each keep a chance above `alpha/2`; each limit is the root of a polynomial, so a `Proportion` encloses it between
  two neighbours of the grid `2^-bits` and never rounds it. The grid is halved level by level under a budget of limbs,
  and level `j` is done exactly when `⌈j·trials/64⌉ + 3 ≤ budget`: a smaller budget gives a coarser, true enclosure with
  `bits` below what was asked, and `BudgetSpent` only where nothing was done. `proportion_at_least` decides exactly
  whether a stated share is at or below the lower limit. `check_quantile` judges a claim by counting the sample, in any
  order, and `check_proportion` by summing the other side of the distribution; neither calls the method it checks. Both
  values have canonical bytes and a digest, the same in Rust, Python and JavaScript. The nine rules are built as
  Hyndman and Fan (1996) state them; the limits are the Clopper–Pearson interval as Brown, Cai and DasGupta (2001) state
  it, a later account that names Clopper and Pearson (1934) as its source, which has not yet been read here. Limits for a
  pool of stated size are not built
  ([§6.54 of the design](FASTWSP-SPEC-LLD.md#654-a-sample-quantile-by-a-numbered-rule-and-exact-limits-for-a-share-sample-quantile-sample-proportion)).
- Python `fastwsp.measure.sample.quantile`, `Quantile`, `check_quantile`, `proportion`, `Proportion`,
  `proportion_at_least` and `check_proportion`, each fraction a `Fraction`; JavaScript `measure.sample.quantile`,
  `Quantile`, `checkQuantile`, `proportion`, `Proportion`, `proportionAtLeast` and `checkProportion`, each fraction
  exact text and each count a `BigInt`.
- The memory run's case `sample`, in Rust, Python and JavaScript, and the regression cases `sample_quantile` and
  `sample_proportion`.

## 0.9.4

### Added

- `ground::pick`, a new module: `Rule`, `Decision`, `Verdict`, `decide` and `verify_decision` (PICK-DECIDE), and
  `Method`, `Shares`, `apportion` and `verify_shares` (PICK-APPORTION). `decide(scores, rule)` reads exact fractions
  and gives the best score, the options within the rule's margin of it, and the gap to the best of the rest. It says
  nothing where there is no option or the best fails the rule's floor, and it never picks among the tied: one tied
  option is a choice, and two or more are a tie the caller settles by its own rule. `apportion(claims, seats, method)`
  shares whole seats by largest remainders (`Hamilton`) or by the divisor method that rounds down (`Jefferson`) or
  at one half (`Webster`), and gives the set of every fair answer as one value: the seats each claim gets in all of
  them, the claims that tie, and the seats left open among them. `Shares::only` is the answer where nothing ties,
  `answer(chosen)` the one a caller's choice gives, and `contains` says whether a seat vector is fair. Each value is
  its own certificate: `verify_decision` and `verify_shares` check one against the scores or the claims alone and
  give the reasons it does not hold. Each has a canonical text, bytes and a SHA-256 digest. At most 2²⁰ options, 2¹⁶
  claims and 2²⁰ seats are read, and the claims' least common denominator and scaled sum may not pass 2¹⁰⁰; past
  these a call is refused
  ([§6.46 of the design](FASTWSP-SPEC-LLD.md#646-choosing-and-sharing-out-a-tie-never-broken-pick-decide-pick-apportion)).
- Python `fastwsp.ground.pick.Rule`, `Decision`, `Shares`, `decide`, `verify_decision`, `apportion` and
  `verify_shares`, exact numbers as `Fraction`s and a method and a verdict as their words; JavaScript
  `ground.pick.Rule`, `Decision`, `Shares`, `decide`, `verifyDecision`, `apportion` and `verifyShares`, exact numbers
  as text.
- `ground::tally`, counts over tokens as folds that can be cut anywhere and merged, in Rust, Python
  (`fastwsp.ground.tally`) and JavaScript (`ground.tally`). Tokens are values handed in, each at most 65,535 bytes
  of UTF-8; nothing is split or normalised
  ([§6.47 of the design](FASTWSP-SPEC-LLD.md#647-counts-over-tokens-cut-anywhere-and-merged-tally-pairs-tally-heavy)).
- `TALLY-PAIRS`: `PairFold(reach, budget)` counts every token and every ordered pair of tokens at most `reach`
  places apart with no cut between them. `push(tokens)` takes a list, `cut()` marks a place no pair crosses, and
  `merge(other)` adds the fold of what follows and counts the pairs across the join, so a text cut anywhere and
  merged in order gives the fold of the whole, to the byte. The budget is the greatest number of distinct tokens
  and pairs held: a call that would pass it is refused with `BudgetSpent` and the fold is as it was. `bytes()`,
  `digest()` and `read(bytes, budget)` hand a fold on; `check_pairs(marks, reach, fold)` counts again from the
  marks and says whether the fold is theirs. The count is Church and Hanks's (1990): one word followed by another
  within a window of w words, with each word's own count. Their window of w words is a reach of w − 1, and the
  sentence their paper works, f(prohibited) = 1 and f(prohibited, from) = 2 at a window of five, is among the
  tests. The association ratio they build on these counts is not computed.
- `TALLY-HEAVY`: `HeavyFold(counters)` keeps the frequent tokens under a fixed number of counters, the summary of
  Misra and Gries (1982) merged as Agarwal and others (2012) merge it. For every token `floor(token)` is never
  above its true count and `ceiling(token)` never below it, the two apart by `slack()`, which is
  `(seen − kept) div (counters + 1)`. `merge(other)` keeps that bound; it is commutative and not associative, and a
  merged fold need not hold what one pass over the whole would. `check_heavy(tokens, fold)` counts again from the
  tokens and says whether the bound holds.
- `ground::wide` (WIDE-INTEGER, WIDE-RATIONAL): whole numbers and fractions of any size, under a stated budget of
  64-bit limbs. `WideInteger` holds as many limbs as its value needs, from 1 to `MAX_LIMBS` = 4,096, and
  `WideRational` is a fraction of two of them in lowest terms, which implements `Scalar`. Every value carries its
  budget; a result's budget is the smaller of its operands', and a result that needs more limbs is refused with
  `BudgetSpent`, never cut short. A fraction's text is read part by part before it is reduced, and a part that as
  written holds more than 8,192 limbs is refused. `Rational` is unchanged and stays the default: nothing that takes
  one takes a wide number. Division is Euclidean (`div_rem`: the remainder is never negative), and its kernel,
  `divide_digits`, takes the digit size as a parameter, so the rare add-back step is run on every dividend and divisor
  of bases 4 and 8, and the same code divides 64-bit limbs. `check_division` and `check_fraction` confirm a quotient
  with its remainder, and a fraction, by multiplication alone. Both values have canonical bytes and a digest, the same
  in Rust, Python and JavaScript. Python: `fastwsp.ground.wide` gives `WideInteger`, `WideRational`, `Division`,
  `DigitDivision`, `check_division`, `check_fraction` and `divide_digits`; an `int` of any size goes in and comes out,
  and `+ - *` (and `/` on fractions) take Python's numbers on either side. JavaScript: `ground.wide` gives the same
  names in camelCase, a `BigInt` or decimal text going in and `toBigInt()` coming out. The methods are classical:
  the sum, the schoolbook product, division by an estimated digit with its add-back, Euclid's algorithm and decimal
  text, each credited in `ATTRIBUTIONS.md` to Brent & Zimmermann's Modern Computer Arithmetic (2010), read by the
  page and with its worked numbers among the tests, and the one step the book leaves as an exercise to the earliest
  record of it that has been read. The memory run has two cases of it, `wide-64` and `wide-4096`, in Rust, Python
  and JavaScript. The mathematics, and what holds it, are in [§6.48 of the design](FASTWSP-SPEC-LLD.md#648-whole-numbers-and-fractions-of-any-size-under-a-budget-of-limbs-wide-integer-wide-rational).
- The module's bindings live in files of their own, `lib/python/src/wide.rs` and `lib/js/src/wide.rs`, and its tests
  in `tests/test_wide.py` and `tests/test_js_wide.mjs`.
- `ground::token`, a new module of two capabilities: words and sentences as offsets that tile the text, and a name
  cut into words by a delivered table ([§6.49 of the design](FASTWSP-SPEC-LLD.md#649-words-sentences-and-the-words-of-a-name-as-offsets-that-tile-the-text-token-span-token-names)). It adds no rule to the
  splitter's: a token is exactly what `Splitter::words` or `Splitter::split` gives in that place.
- `Tokens`, `words`, `sentences`, `check_words` and `check_sentences` (TOKEN-SPAN): a text cut into pieces that tile
  it, each a token with a label or the gap between two tokens, so that every position lies in exactly one piece and
  `at(offset)` finds it. `words` labels a word 1 and a number 2; `sentences` labels a sentence with the number of its
  paragraph. The offsets are bytes of UTF-8, and `convert(text, index, to)` gives the same pieces in scalar values or
  in UTF-16 units, where a piece is a slice of a Python `str` or of a JavaScript string. A value holds no text,
  12 bytes a piece on a 64-bit platform and at most 2^22 pieces, and has one byte form with `bytes()`, `digest()`
  and `read`.
- `NameRules`, `name`, `name_words` and `check_name` (TOKEN-NAMES): a name such as an identifier cut into its words
  by a table the caller hands in, the characters that part words and the classes of character between which a word
  begins, as `l|U` between a lower-case letter and an upper-case one. A word is labelled with the rule that began it,
  and `name_words` gives the words lower-cased, so one name written in several ways gives one list. No way of
  writing names is built in.
- Each of these answers is checked apart: `check_words`, `check_sentences` and `check_name` read the text, the
  delivered value and the answer, and never call the function that made it.
- Python `fastwsp.ground.token`: `Tokens`, `words`, `sentences`, `check_words`, `check_sentences`, `NameRules`,
  `name`, `name_words` and `check_name`. JavaScript `ground.token`: the same, with `checkWords`, `checkSentences`,
  `nameWords` and `checkName`; pieces are read from an array of `Span`s or of records. The labels cross as their
  numbers.
- `ground::logic` (LOGIC-FORMULA), a new module: claims over declared yes/no statements and declared numbers, each a
  formula of `not`, `and`, `or`, `implies` and `iff` over statements and comparisons of two linear sides (`<=`, `<`,
  `>=`, `>`, `=`, `!=`). `parse(text)` reads a value, `Claims`, from one line a declaration (`statement p`, `real x`,
  `whole n`) and one line a claim (`name: formula`), and `render(&claims)` writes its one canonical text, which reads
  back to the same value; a text with lines that do not read is refused with every such line. `Claims::value` answers
  each claim at a full assignment and `Claims::digest` is the SHA-256 of the canonical text. `clauses(&claims)` gives
  the normal form, `Clauses`: every comparison a base row `a · x ≤ β` or `a · x < β` in whole numbers with no common
  divisor, kept once, and the claims clauses over the statements, the base rows and one new variable for each joined
  part, with one literal a claim; `Clauses::rows_of(literals)` gives the rows and strict marks that literals of base
  rows say, the two arguments of `ground::lp::feasible`. `Claims::new` admits a value built by hand under the same
  rules. It refuses a text, or a value's text, over 1,048,576 bytes, a formula deeper than 64, base rows past
  1,048,576 cells, and with `Overflow` a number past 128 bits. It searches and decides nothing
  ([§6.50 of the design](FASTWSP-SPEC-LLD.md#650-formulas-over-linear-comparisons-one-text-one-normal-form-of-rows-and-clauses-logic-formula)).
- Python `fastwsp.ground.logic.canonical`, `digest`, `value`, `clauses` and `rows`, each taking the text: `clauses`
  gives `(statements, rows, definitions, clauses, tops)` and `rows` gives `(rows, strict)`, every number a `Fraction`;
  JavaScript `ground.logic.canonical`, `digest`, `value`, `clauses` and `rows`, with arrays and exact text. The crate
  has the same five as functions of the module.
- **What follows from if-then rules over atoms** (`INFER-HORN`): `know::infer`, a new module, with `HornRules`,
  `HornClosure`, `horn_closure` and `horn_check`. Rules "if every atom of this body follows, this head follows" over
  numbered atoms are kept in one canonical form with bytes and a digest. `horn_closure` gives the least model,
  bottom-up, in a number of steps linear in the size of the rules: for every atom the least round in which it follows
  (its stage) and the least rule that gives it there (its reason), and `derivation` lists the rules that lead to an
  atom, each body atom the head of an earlier entry. The result is its own certificate, and `horn_check` reads the
  rules and a result, never calls the method, and accepts exactly that one result. Refused: more than 2^22 atoms,
  more than 2^24 occurrences, an atom out of range, and bytes not exactly as written
  ([§6.51 of the design](FASTWSP-SPEC-LLD.md#651-what-follows-from-if-then-rules-over-atoms-infer-horn)).
- Python `fastwsp.know.infer.HornRules`, `HornClosure`, `horn_closure` and `horn_check`: rules are pairs
  `(body, head)`, `len(rules)` counts them, and `reason` and `rule` give `None` where there is none. JavaScript
  `know.infer.HornRules`, `HornClosure`, `hornClosure` and `hornCheck`: rules are pairs `[body, head]`, with `len()`
  and `isEmpty()`, and `reason` and `rule` give `undefined` where there is none.
- `measure::score`, a new module: `Confusion`, `ClassCounts`, `ClassMean`, `confusion`, `check_confusion` and
  `MAX_CLASSES` (SCORE-CONFUSION). `Confusion` is the table of true against given classes, a fold: `add`,
  `add_count` and `add_all` count items, `merge` adds another table of the same classes, and any cut and any order
  of the items gives the same table, the same bytes and the same digest. `class(c)` gives the three counts of a
  class, and precision, recall and F1 are each one division of them, an exact fraction, and none where the
  denominator is 0, never 0. `mean_precision`, `mean_recall` and `mean_f1` give a share's mean over the classes both
  ways: over the classes where it is defined, and over all with an undefined share counted as 0. `pooled` is the
  share of the items given their true class. `bytes()` is one byte form, `digest()` its SHA-256, and `read` reads
  it back. `check_confusion(truth, given, claim)` decides whether a table is the table of two lists by taking every
  item out of a copy of its cells. A table has at most 1,024 classes and 2⁶⁴ − 1 items; past these, and where a
  mean, or a step of its sum taken in the order of the classes over the common multiple of two denominators, does
  not fit an exact fraction, a call is refused, even where the sum itself would fit. A weight other than equal
  between precision and recall is not given
  ([§6.52 of the design](FASTWSP-SPEC-LLD.md#652-the-table-of-true-against-given-classes-score-confusion)).
- Python `fastwsp.measure.score.Confusion`, `ClassCounts`, `ClassMean`, `confusion` and `check_confusion`, a share as
  a `Fraction` or `None`, the counts of a class read by `class_(c)`; JavaScript `measure.score.Confusion`,
  `ClassCounts`, `ClassMean`, `confusion` and `checkConfusion`, a share as exact text or `undefined`.

### Tests

- `tests/test_token.py` and `tests/test_js_token.mjs` hold the module's cases on the two packages, with the same
  digests as the crate's own tests. The memory run has a case `token`: the words and the sentences of a text of
  1 MiB.
- `tests/reference/token.py` is a plain reference for the module, the slow and obvious method in standard-library
  Python, written apart from the crate; `tests/test_token_reference.py` holds the built package to it on every
  small input, with the bytes of each answer, gives each checker every other tiling of a short text, each refused
  while the true one passes, and reads bytes forged a field at a time.

## 0.9.3

### Added

- `ground::lex::PunktFold::bytes`, `digest` and `read`, and the same three on `PunktContextFold` (LEX-FOLD-BYTES);
  `measure::rank::Collection::bytes`, `digest` and `read` (RANK-COLLECTION-BYTES); and `ground::graph::Rows::record`,
  `digest` and `read` (GRAPH-ROWS-BYTES): a fold begun in one place can be written, carried and gone on with in another.
  Each value is written as ledger fields, the form a table's bytes take, in one canonical spelling: two values are equal
  exactly when their bytes are, and `digest` is the SHA-256 of the bytes in lowercase hex. A fold that is written after
  some of its texts, read back and given the rest has the digest of the fold made in one piece, and so do two parts
  written, read and merged; the cut is between two texts, never inside one. `read` trusts none of the bytes: it refuses
  with `OutsideDomain`, naming the first field that does not read, bytes that are not ledger fields, another kind of
  record, a field missing, out of place or past the end, a number that does not read, anything out of order or twice,
  counts that break a relation the value's own counting keeps (more tokens in the types than the fold counted, a term in
  more documents than there are, a target that is no node), and any spelling but the one it writes. No number written in
  a record sizes memory: a record of 34 bytes that names four thousand million nodes is refused before anything is
  built. A value that was read is safe to go on with at the ends of 64 bits: a count that would leave them is
  `Overflow`, and nothing is counted. For rows the writer is `record`, since `Rows::bytes` is the number of bytes the
  rows hold and stays so. Each is also a function of its module, under the name Python gives it:
  `ground::lex::punkt_fold_bytes(&fold)` is `fold.bytes()`, and so for the other eleven. In Python they are those
  functions: `fastwsp.ground.lex.punkt_fold_bytes`, `punkt_fold_digest`, `punkt_fold_read`, `punkt_context_fold_bytes`,
  `punkt_context_fold_digest` and `punkt_context_fold_read`; `fastwsp.measure.rank.collection_bytes`,
  `collection_digest` and `collection_read`; `fastwsp.ground.graph.rows_record`, `rows_digest` and `rows_read`. In
  JavaScript: `ground.lex.punktFoldBytes`, `punktFoldDigest`, `punktFoldRead`, `punktContextFoldBytes`,
  `punktContextFoldDigest` and `punktContextFoldRead`; `measure.rank.collectionBytes`, `collectionDigest` and
  `collectionRead`; `ground.graph.rowsRecord`, `rowsDigest` and `rowsRead`, the bytes a `Uint8Array`. `read` does not
  prove that a record is the fold of some text, only that it keeps the relations the design lists. Nothing that existed
  changes its result ([§6.44 of the
  design](FASTWSP-SPEC-LLD.md#644-a-fold-written-carried-and-gone-on-with-lex-fold-bytes-graph-rows-bytes-rank-collection-bytes)).
- `ground::scan`, a table of names and every place its names stand in a text of bytes (SCAN-TRIE, SCAN-AHO-CORASICK).
  `scan::Names::new(names, limit)` holds byte strings as a tree in which names that begin alike share nodes, numbers
  them in increasing byte order whatever order they came in, and gives `number(name)`, `name(number)`,
  `longest_prefix(text)`, `len()`, `nodes()`, and `bytes()`, `digest()` and `Names::read(bytes, limit)`.
  `scan::Matcher::new(names, boundary)` reads a text once and gives every occurrence of every name as a `scan::Hit` of
  `start`, `end` and `pattern`, a name that ends inside a longer one included, in increasing order of the end and then
  the start. The boundary is a class of byte values: an occurrence stands when the byte before it and the byte after
  it are outside the class, or the text ends there, and with no class every occurrence stands. `find(text, budget)`
  gives the hits of a whole text; `start()`, `push(state, chunk, budget)` and `close(state)` read it in chunks cut
  anywhere, a `scan::ScanState` carrying the scan between them; `push` stops before a byte whose hits would pass the
  budget and says how many bytes it read, and `most_at_once()` is the least budget that always reads a byte.
  `state_bytes`, `state_digest` and `read_state` hand a scan over as bytes that number no node. `scan::verify(names,
  boundary, text, hits)` gives the reasons a list of hits is not exactly the standing occurrences, by the text and the
  names alone and a recount by plain search; it takes no budget and its cost is at most the length of the text times
  the bytes of all names. `scan::hits_bytes` and `scan::hits_digest` write and name a list of hits. A table holds at
  most `scan::MAX_NODES`, 16,777,216, nodes, and fewer where the caller's limit says so. The method is Aho &
  Corasick's pattern matching machine (1975), built here from its definition and held against a plain search; only the
  record of the paper and its abstract have been read, not its body. The table is a trie, built from the definition
  in the earliest record of it that has been read, a dictionary entry (Black, 2019); the papers that entry lists, de
  la Briandais (1959) and Fredkin (1960), have not been read ([§6.45 of the
  design](FASTWSP-SPEC-LLD.md#645-a-table-of-names-and-every-place-they-stand-in-a-text-scan-trie-scan-aho-corasick)).
- Python `fastwsp.ground.scan.Names`, `Matcher`, `ScanState`, `hits_bytes`, `hits_digest` and `verify`, names and
  texts as `bytes` and a hit a tuple `(start, end, pattern)`; JavaScript `ground.scan.Names`, `Matcher`, `ScanState`,
  `hitsBytes`, `hitsDigest` and `verify`, names and texts as `Uint8Array`s and a hit a frozen record `{start, end,
  pattern}` whose offsets are numbers, or `BigInt`s past 2⁵³ − 1. The digests of a table, a matcher, a state and a
  list of hits are the same on the three.
- The memory run's cases `scan-names` and `scan-matcher`, in Rust, Python and JavaScript, and the regression case
  `scan_names_and_hits`.

## 0.9.2

### Added

- `ground::span`, a new module of three capabilities: offsets in three units, labelled intervals as a tiling, and
  intervals as a forest ([§6.42 of the design](FASTWSP-SPEC-LLD.md#642-offsets-in-three-units-a-tiling-and-a-forest-of-spans-span-units-span-cover-span-nest)). Nothing in it knows a language or a script: it reads the
  first byte of each character and nothing else.
- `Unit`, `UnitIndex` and `check_index` (SPAN-UNITS): an offset counted in bytes of UTF-8, in scalar values or in
  UTF-16 units is converted to another unit, exactly. `UnitIndex::new(text, stride)` keeps the text's three lengths
  and a mark every `stride` bytes, 24 bytes a mark and no copy of the text; `convert(text, offset, from, to)` reads at
  most `stride + 8` bytes of the text. An offset inside a character is refused, with the two boundaries beside it,
  and `neighbours` gives those two. The widths are the ones RFC 3629 and RFC 2781 define, read from the first byte of
  each character; nothing is encoded or decoded.
- `Span`, `Run`, `Cover`, `cover` and `check_cover` (SPAN-COVER): any labelled intervals over a sequence, as its one
  partition into maximal runs, each with the set of labels at its positions, the gaps included. Every position lies in
  exactly one run, so the pieces of a byte sequence, joined, are the sequence. The intervals may overlap, repeat and
  come in any order.
- `Nesting`, `Forest`, `nest` and `check_nesting` (SPAN-NEST): whether intervals nest, any two being disjoint or one
  inside the other. Where they do, the forest: each interval's parent and depth, the innermost interval at a position
  and the chain of those that contain it. Where they do not, two that cross. Of two equal intervals the one given
  later is the inner.
- Each of the three answers is checked apart: `check_index`, `check_cover` and `check_nesting` read the input and the
  answer and call nothing of the method that made it. Each value has one byte form with `bytes()`, `digest()` and
  `read`, every offset 8 bytes wide on every platform; on a 32-bit platform a number past `2^32 − 1` is refused on
  reading with `Overflow`.
- Python `fastwsp.ground.span`: `UnitIndex`, `Span`, `Run`, `Cover`, `cover`, `Nesting`, `Forest`, `nest`,
  `check_index`, `check_cover` and `check_nesting`, a unit by its name, `"byte"`, `"scalar"` or `"utf16"`.
  JavaScript `ground.span`: the same, with `checkIndex`, `checkCover` and `checkNesting`, a run a plain frozen
  record; spans are read from an array of `Span`s or of records and are not consumed.
- `ground::lp::feasible`, `verify_feasible` and `Feasible` (LP-STRICT): rows `a · x ≤ β`, each with a mark that makes
  it strict, `a · x < β`, decided with a proof either way. `feasible(rows, strict)` gives `Feasible::Point { x, gap }`,
  a point that meets every row and every strict one by the gap, which is above zero and the largest there is up to 1;
  or `Feasible::None { y }`, one multiplier a row, none negative, that combine the rows to `0 ≤ a negative number`, or
  to `0 < 0` where a strict row is among those used. `verify_feasible(rows, strict, &answer)` checks either against
  the rows and the marks alone and gives its reasons, without running the method. The decision is one exact linear
  program through `maximize`, which keeps every result it had; it refuses past 1,048,576 numbers, counted as
  `(m + 1)(n + 2) + (n + 1)(m + n + 3)` for `m` rows of `n`, and with `Overflow` where `maximize` does. An answer has
  canonical bytes, `Feasible::bytes`, `read` and `digest`, also as the module's `feasible_bytes`, `feasible_read` and
  `feasible_digest`, and `read` takes only bytes an answer writes
  ([§6.43 of the design](FASTWSP-SPEC-LLD.md#643-rows-with-strict-ones-a-point-or-multipliers-that-refute-them-lp-strict)).
- Python `fastwsp.ground.lp.feasible`, `verify_feasible`, `feasible_bytes`, `feasible_read` and `feasible_digest`, an
  answer a tuple `("point", x, gap)` or `("none", y)` of `Fraction`s; JavaScript `ground.lp.feasible`,
  `verifyFeasible`, `feasibleBytes`, `feasibleRead` and `feasibleDigest`, an answer an array of exact text.

### Tests

- `tests/test_span.py` and `tests/test_js_span.mjs` hold the module's cases on the two packages, with the same
  digests as the crate's own tests. The memory run has a case `span`: the index of a text of 1 MiB at a stride of 64
  and the cover and the nesting of 100,000 spans.
- `tests/reference/span.py` is a plain reference for the module, the slow and obvious method in standard-library
  Python, written apart from the crate; `tests/test_span_reference.py` holds the built package to it on every small
  input, with the bytes of each answer, and gives each checker answers forged as bytes: each is refused, and a true
  one passes beside it.
- `tools/stubs.py` reads a class of the binding that another file of the binding reaches, `pub(crate) struct`.

## 0.9.1

### Added

- `ground::align`, a new module: two token sequences set side by side. `edit_distance(first, second, cells)` is the
  fewest substitutions, deletions and insertions that turn the first into the second, and `edit_script` the least
  script that does it (ALIGN-EDIT); `common_length` is the length of their longest common subsequence, and
  `diff_script` a shortest script of deletions and insertions only (ALIGN-DIFF). Tokens are any values with an
  equality, compared whole and never hashed. A `Script` holds steps only, as runs of `Step::Keep`, `Substitute`,
  `Delete` and `Insert` under a `Kind`, `Edit` or `Diff`; its lengths and its cost are counted from its runs, and
  `Script::check(first, second)` reads it against the two sequences in one pass, so a script proves that its cost
  is reached. It does not prove that none is less: that rests on two methods agreeing and on an exhaustive
  comparison over short sequences. Of several least scripts the one given is always the same: read back from the
  end of the table, a kept token before a substitution before a deletion before an insertion. A script has one
  canonical text, the lines `alignment` and `kind edit` or `kind diff` and then a line a run, with `bytes()`,
  `digest()` and `Script::read`, which accepts no other text. `error_rate(reference, hypothesis, cells)` is the
  edit distance over the reference's length as an exact fraction, what is called the word error rate when the
  tokens are words; it can pass 1, and an empty reference is refused. The caller states the product it allows:
  every function refuses, before any work, two sequences of `m` and `n` tokens where `(m + 1) × (n + 1)` is more
  than `cells`. A value needs two rows along the shorter sequence. A script needs a byte a cell, and is refused
  past `MAX_CELLS`, 67,108,864, whatever the caller states: two sequences of more than about 8,000 tokens each
  get their distance and their common length, and no script
  ([§6.41 of the design](FASTWSP-SPEC-LLD.md#641-two-token-sequences-side-by-side-align-edit-align-diff)).
- Python `fastwsp.ground.align.Script`, `edit_distance`, `edit_script`, `error_rate`, `common_length` and
  `diff_script`: tokens are a list of `str`, a step and a kind are their words (`"keep"`, `"substitute"`,
  `"delete"`, `"insert"`; `"edit"`, `"diff"`), and the rate is a `Fraction`. JavaScript `ground.align.Script`,
  `editDistance`, `editScript`, `errorRate`, `commonLength` and `diffScript`: tokens are an array of strings, a
  count is a number, or a `BigInt` past 2⁵³ − 1, and the rate is exact text. A string that holds a lone surrogate has
  no UTF-8 form and is refused as a token, where it would otherwise be read as another.

## 0.9.0

### Changed

- Nothing changes for code that uses the library: every function, value and result is as in 0.8.19, and the three
  packages carry the same names.
- A module's binding and its Node tests can now be written in files of their own, so two modules added at the same
  time no longer write into the same block of `lib.rs` or of `tests/test_js.mjs`. A module's Python binding may live
  in `lib/python/src/<module>.rs`, which holds `pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()>`;
  `lib.rs` declares it (`mod <module>;`) and calls it (`<module>::register(m)?;`), one line each. A module's JavaScript
  binding may live in `lib/js/src/<module>.rs`, declared by `mod <module>;` in `lib.rs`. `tools/stubs.py` and
  `tests/test_layout.py` read every `*.rs` file of a binding, `lib.rs` first, then the others by name, and
  `tools/stubs.py` refuses a type alias, a class or a flat function written twice across them. The code already in
  `lib.rs` is not moved.
- A module's Node tests may live in `tests/test_js_<module>.mjs`: `tools/npm.sh` copies and runs every
  `tests/test_js*.mjs`, and `tools/npm.sh --only <file>` runs the named ones alone and stops before the timing and
  memory runs.
- `tools/lane.sh <module>` is the quick lane of one module, in any checkout or worktree: the core's lints, the
  module's tests, the registry test and the dependency laws; a release wheel built from that tree and installed into
  `.lane/venv` of the tree, with `tests/test_<module>.py` and the tests every release is held to run against it; the
  npm package built from that tree, with `tests/test_js_<module>.mjs` run against it. It never builds into the
  virtualenv `tools/gate.sh` uses. A module with no test of its own in the core fails it. `--all` runs every test
  rather than the module's, and for the core also clippy on the test targets `--all-targets` leaves out, the
  documentation with warnings denied and the memory run. Each step is timed, and the last line is `lane: green` or
  names the step that failed ([§9.2 of the design](FASTWSP-SPEC-LLD.md#92-tests-across-the-libraries)).
- The check runs of `main` no longer cancel one another: each is grouped by its commit, so every version pushed is
  checked to the end. A new push to a pull request still cancels that request's run before.

## 0.8.19

### Added

- `ground::lex::PunktContextFold`, `PunktContext`, `PunktMark`, `PunktTag`, `PunktReason` and `punkt_marks`
  (LEX-PUNKT-TOKEN): the second stage of Kiss & Strunk's Punkt (2006), which decides each full stop of a text from the
  token after it. The type stage says which types are abbreviations; this one says where the sentences end: after an
  abbreviation or an ellipsis that also ends its sentence, and not after an initial or an ordinal number. The fold
  counts, in one pass, how each type is written, which types start sentences, and which follow a single letter or a
  number. `result()` decides that evidence, and `PunktContext::marks(text)` tags every full stop with the paper's
  `A`, `E`, `S`, `AS` or `ES`, where it stands, and the heuristic that set it: the orthographic one, a frequent
  sentence starter, a collocation, or the rule for an initial before a name. The two ties are `pair_likelihood`'s
  enclosed ratio against the paper's 7.88 and 30, or a caller's thresholds; a tie is taken only where its interval
  clears the threshold, and `undecided()` counts each one that does not. `PunktContextFold::with` also says whether
  numbers are treated as possible ordinals. `punkt_marks(splitter, text)` is the two stages over one text. An
  abbreviation is whatever the type stage takes as a type, so a learnt list is never refused; a number of any script
  has no case and is never a single letter; a single letter is told by the token as written; and a question mark or
  a full stop set apart by a space is no token and gets no mark, but what follows it is in doubt
  ([§6.40 of the design](FASTWSP-SPEC-LLD.md#640-each-full-stop-decided-from-the-token-after-it-lex-punkt-token)).
- Python `fastwsp.ground.lex.PunktContextFold`, `PunktContext`, `PunktMark` and `punkt_marks`, a mark's `stop` and
  `end` counting characters; JavaScript `ground.lex.PunktContextFold`, `PunktContext` and `punktMarks`, a mark a plain
  frozen record whose `stop` and `end` count UTF-16 units.

### Fixed

- `know::read::RuleList::decide` and `grade` answered a point that is not a whole number, and could answer it
  wrongly. A reading stores `x <= c` as `x < c + 1`, `x > c` as `x >= c + 1` and `x == c` as both, which is the
  written comparison only on whole numbers, as the rule compiler's steps are exact only there. The compiler refused
  such a domain; these two did not. At `3/2` a reading written `x0 <= 1` or `x0 == 1` answered as if the comparison
  held and one written `x0 > 1` as if it did not, and `grade` gave a right reading 3/4 over the points 0, 1, 3/2 and
  2. Both now refuse a value that is not whole with `OutsideDomain`, and so do `general` and `smallest`, in Rust,
  Python and JavaScript. Readings written with `>=` and `<` alone, as the three readers write them, were right
  everywhere, and nothing computed on the crate's own tables changes: their inputs are whole numbers. Reported from
  a review of 0.8.18 ([§6.12 of the design](FASTWSP-SPEC-LLD.md#612-readings-the-grader-and-the-two-readers-read-decision-list-read-grade-read-structure-read-position)).
- Three sentences that contradicted others, from the same review: the READMEs said the npm package carries part of
  the API, where it carries every name of the Python package; the design's summary said three of the seven wheel
  platforms run the cross-library tests, where each does; and two comments in the build scripts counted 125 notebook
  checks, where there are 165.

### Tests

- Kiss & Strunk's Table 3 decided as their Figure 3 says and the four words of their Table 1 as starters or not, in
  Rust and Python; a text in which every change of their Figure 1 happens, each by its heuristic, in Rust, Python and
  JavaScript; an ellipsis standing alone after a full stop, which leaves that full stop as the type stage has it, in
  all three; 300 seeded texts whose marks are the same lines in all three, by six shared digests; and in Python the
  paper's rules written again, the binding held to them mark for mark, on two model texts with a known answer for
  every full stop.
- What the second scoring of LEX-PUNKT-TOKEN found, each written as a failing test before it was put right, in Rust,
  Python and JavaScript: a text whose learnt type ends with a mark that is no letter (`İ`), which the token stage
  refused; five numerals of other scripts in the place of `5`, which gave a number a case or read it as a single
  letter; `?`, `!` and `.` set apart by a space, after which a word was counted as clearly inside a sentence; and
  `İ.` as a single letter. An abbreviation is refused in the type stage's words, and every word it takes is taken.
- The memory run's case `punkt-token`, in Rust, Python and JavaScript, and the regression cases `lex_punkt_token` and
  `lex_punkt_token_edges`.
- A reading's five comparisons against the written ones at every whole point of a grid, for one input and for a sum
  of two, and each refused between whole numbers, both ends of `i128` and the smallest fraction among the points;
  the grader, the two readers that grade and the compiler on a domain holding 3/2, in Rust, Python and JavaScript;
  and the regression cases `read_between_whole_numbers` and `read_grade_between_whole_numbers`.

## 0.8.18

### Added

- `ground::lex::log_likelihood`, `pair_likelihood` and `LogLikelihood` (LEX-DUNNING): Dunning's log-likelihood ratio
  of two binomials (1993), `k1` of `n1` against `k2` of `n2`, for counts too small for a test that assumes a normal
  distribution. `ratio()` is an interval of doubles that holds `−2 log λ`, the same on every platform, about
  `(n1 + n2)·10^-14` wide, and `[0, 0]` exactly where the two proportions are equal. The ratio is as large for a
  proportion far below the other as for one far above it, so `ordering()` says which is the larger, exactly, by whole
  numbers. `reaches(threshold)` reads a threshold only where the interval's ends clear it, and says so where they do
  not. `pair_likelihood(pair, first, second, tokens)` takes a pair of words by the four counts Kiss & Strunk (2006)
  write: the second word after the first against it after any other token, its ordering their one-sidedness
  condition. It allocates nothing
  ([§6.39 of the design](FASTWSP-SPEC-LLD.md#639-two-proportions-compared-by-their-likelihood-lex-dunning)).
- Python `fastwsp.ground.lex.log_likelihood`, `pair_likelihood` and `LogLikelihood`, the ordering -1, 0 or 1 and
  `reaches` `True`, `False` or `None`; JavaScript `ground.lex.logLikelihood`, `pairLikelihood` and the class
  `LogLikelihood`, `reaches` giving `true`, `false` or `null`.

### Tests

- All 56 rows of Dunning's Table 2 as printed, by rows and by columns, and Kiss & Strunk's Table 1, in Rust and
  Python, against the definition to 60-digit decimals in Python; equal proportions exactly 0; seeded counts, the
  same interval whichever binomial comes first; a threshold at, inside and above an interval; the refusals and the
  ends of `u64`; six intervals pinned to the bit in Python and JavaScript; a regression case; and the memory run's
  `likelihood` case in all three.

## 0.8.17

### Added

- `ground::lex::PunktFold`, `PunktTypes`, `PunktType`, `PunktVerdict` and `punkt_types` (LEX-PUNKT): the first stage
  of Kiss & Strunk's Punkt (2006), which learns a text's abbreviations from the text's own counts, with no list and
  no language. A type that occurs with a final full stop is a candidate. Its score is the paper's revised
  log-likelihood ratio, of "a full stop follows it as often as it follows any token" against "it almost always
  does", times three factors: `e^(−length)`, its internal full stops plus 1, and `length^(−c)` for its `c` tokens
  without a full stop. It is an abbreviation where the score reaches `3/10`. The counts and the two probabilities are
  exact. The ratio and the score are intervals of doubles that hold the real values, the same on every platform,
  the ratio's about `(k + c)·10^-14` wide. The verdict is read only where the interval's ends clear the threshold:
  `abbreviation`, `ordinary`, or `undecided` where the interval holds it. `PunktFold::with` takes another alternative
  probability and threshold, `add_counts` and `add_tokens` take counts made by any other token rule, and `merge`
  joins two folds. The fold keeps two counts a distinct type, however long the text
  ([§6.38 of the design](FASTWSP-SPEC-LLD.md#638-abbreviations-learnt-from-a-texts-counts-lex-punkt)).
- `Splitter::with_abbreviations`: a splitter with more abbreviations beside its own, each checked as `Splitter::read`
  checks one. A learnt list goes in beside a delivered one, and the new splitter's text and digest record it.
- Python `fastwsp.ground.lex.PunktFold`, `PunktTypes`, `PunktType`, `punkt_types` and
  `Splitter.with_abbreviations`, the alternative and the threshold as `Fraction`s; JavaScript `ground.lex`
  `PunktFold`, `punktTypes` and `Splitter.withAbbreviations`, each result a plain frozen record that holds no
  WebAssembly memory.

### Changed

- For a value outside `[2^-60, 2^60)` whose neighbouring doubles could not be read back, `Rational::enclose` and
  `Interval::of` gave a pair four units in the last place wide. They now give the tightest pair there too: the two
  doubles next to each other either side of the value, or one double twice where the value is that double. So
  `2^127 − 1` lies between the double below `2^127` and `2^127`, and `−2^127` is itself. Values inside that range
  are enclosed as before, bit for bit.

### Fixed

- `Rational::enclose`, and `Interval::of` with it, did not hold every value. Below about `2^-73` in size, where a
  neighbouring double can have no exact reading in 128 bits, the value could lie just outside the two doubles
  given: `1/((2^53 + 3)·2^22)` was given a pair it lies above. Found by the second scoring of LEX-PUNKT
  ([§4.5 of the design](FASTWSP-SPEC-LLD.md#45-the-second-scoring)). The two doubles are now found by long division
  in whole numbers at every size, and no double is read back on the way.

### Tests

- Kiss & Strunk's Table 2 by its equations in Rust, Python and JavaScript, each ratio and score inside its interval,
  against 60-digit decimals in Python, and the same doubles in all three; `ln 2` and `1/e` proved between their
  doubles by integers; the token rule case by case, and written again in Python for a text; the fold's law, texts
  added in parts or merged, over 300 seeded texts too, each learnt list one a splitter takes; the three verdicts,
  by thresholds set at, inside and above an enclosure; a ratio that is exactly 0 given as `[0, 0]`; 300 seeded
  counts enclosed; counts at the ends of `u64`, every refusal, and thresholds of every size taken; the learnt list
  in a splitter; a regression case; and the memory run's `punkt` case in all three.
- An enclosure against a long division written apart from the code, in Rust: 40,000 seeded fractions down to
  `2^-127`, the smallest rational and doubles near `2^-126`, of both signs. In Python, 16,000 seeded values from
  `2^-127` to `2^127` against the fraction itself. The ends of `i128` and the value 0.8.16 left outside are pinned
  to the bit in Python, JavaScript and the regression suite.

## 0.8.16

### Added

- `measure::stat::mcnemar` and `McNemar` (STAT-MCNEMAR, STAT-MCNEMAR-MID-P): the exact McNemar test of two
  classifiers compared item by item, and its mid-p, as Fagerland, Lydersen & Laake (2013) give them. It takes the
  wins and losses that `selective_paired`, `SelectivePairedFold::result` and `selective_lean_paired` count, the items
  only one of the two got right. The exact conditional p is twice the smaller binomial tail and at most 1; the mid-p
  takes away the chance of the count seen, or half of it when the counts are equal, so 1/2 with no discordant item.
  `exact` and `mid_exact` are the fractions where they fit `i128`, every pair of up to 127 and 126 discordant items,
  and `None` otherwise; `bounds` and `mid_bounds` are always intervals of doubles that hold them. Past the fractions a
  walk over the smaller count's binomial terms, in doubles with a power of two kept apart, encloses each p, its
  rounding bounded once at the end: about 3 ns a step in a release build, `2^-23` wide relatively at `2^28` steps,
  the most it takes before it refuses, and no memory
  ([§6.37 of the design](FASTWSP-SPEC-LLD.md#637-the-exact-mcnemar-test-and-its-mid-p-stat-mcnemar-stat-mcnemar-mid-p)).
- Python `fastwsp.measure.stat.mcnemar` and `McNemar`, the exact values as `Fraction`s; JavaScript `measure.stat`
  `mcnemar` and `McNemar`, exact texts or `null`, the counts safe integers or `BigInt`s.

### Tests

- Fagerland, Lydersen & Laake's two tables exactly in Rust, Python and JavaScript; every pair of up to 126 discordant
  items against a row of Pascal's triangle in Rust, and inside the walk's intervals; 300 seeded pairs of up to 2,000
  items against `Fraction` in Python; the first pairs past `i128`, a value below every double, `u64::MAX` and the
  walk's limit, timed in the release build; the paired folds' counts fed to it; a regression case; and the memory
  run's `mcnemar` case in all three, which takes nothing in Rust or JavaScript.

## 0.8.15

### Added

- **`measure::stat::choose` shows a question chosen.** Its documentation runs an example: eight candidates held as a
  `ground::bits::Bits`, and three yes-or-no questions, each the set it answers yes for. A question's gain is its
  split's, yes against no, counted by `intersection_count` and given by `split_gain`. The two questions that halve the
  candidates tell one bit each, exactly, and both are chosen. `ChoiceFold` reaches the same choice one gain at a time,
  and a question already answered tells nothing and is not chosen. The page also says how it differs from
  `search::choose`, which chooses among candidate networks by their scores.

### Changed

- **The documentation of 0.8.11 to 0.8.14's additions.**
  - The `measure::stat` module's summary, the line docs.rs shows in the module list, now names information gain.
  - `rank::PageRank` and `graph::Propagated` point to the examples that read them, and `stat::ChoiceFold` to
    `choose`'s.
- **Every example under its heading.** Nine functions ran their example under no "# Example" heading:
  - `ground::edit::apply` and `project_out`;
  - `ground::text::parse`;
  - `law::count::params`, `edit_share` and `rounding_shift`;
  - `law::table::tabulate` and `support`;
  - `make::data::from_points`.

  Each now has one, as every other example does. Nothing the packages do changes.

### Tests

- **An example is found by its heading.** `tests/test_rustdoc.py` refuses an item whose documentation runs an example
  under no "# Example" heading (`tools/cds.py`'s `unheaded_examples`), so a reader that finds an item's example by its
  heading finds them all. See [LLD §9.1](FASTWSP-SPEC-LLD.md#91-tests-inside-each-library).

## 0.8.14

### Added

- `measure::rank::precision_at_k` (RANK-PRECISION-AT-K): the relevant documents among a ranking's first `k`, over
  `k`, an exact fraction. A ranking is its documents' gains, whole numbers in rank order, and a gain above 0 is
  relevant; places past a shorter ranking hold none.
- `measure::rank::average_precision` and `AveragePrecision` (RANK-AVERAGE-PRECISION): the precision after each
  relevant document, summed, over the relevant documents retrieved (Harman 1994) or over a recall base given (the
  TREC appendix, NIST 2007). `exact` is the fraction where every partial sum fits `i128`, and `None` otherwise;
  `bounds` is always an interval of doubles that holds it, a few units in the last place wide below `2^30`
  documents, however small the value.
- `measure::rank::cumulated_gain` and `discounted_cumulated_gain` (RANK-DCG): Järvelin & Kekäläinen's cumulated gain,
  exactly, and their discounted cumulated gain at a base of at least 2, ranks below the base undiscounted (2002),
  which at base 2 is their 2000 rule. Each discounted value is an interval that holds it, summed in fixed point, so it
  is the same on every platform and is widened by its logarithms, about `2^-46` of it, however long the ranking.
- `measure::rank::normalized_cumulated_gain` and `normalized_discounted_cumulated_gain` (RANK-NDCG): each rank's
  value over the ideal ranking's, the ideal a recall base's gains highest first; the first exact, the second an
  interval that holds the quotient. Both walk the ranking and its ideal a rank at a time: the average precision, DCG
  and nDCG of a ranking of 10,000 documents peak at 352,768 bytes in Rust and hold 320,000, the two vectors of
  intervals ([§6.36 of the design](FASTWSP-SPEC-LLD.md#636-a-ranking-measured-by-its-gains-rank-precision-at-k-rank-average-precision-rank-dcg-rank-ndcg)).
- Python `fastwsp.measure.rank` `precision_at_k`, `average_precision`, `AveragePrecision`, `cumulated_gain`,
  `discounted_cumulated_gain`, `normalized_cumulated_gain` and `normalized_discounted_cumulated_gain`, exact values
  as `Fraction`s; JavaScript `measure.rank` `precisionAtK`, `averagePrecision`, `AveragePrecision`, `cumulatedGain`
  (a `BigUint64Array`), `discountedCumulatedGain`, `normalizedCumulatedGain` (exact texts) and
  `normalizedDiscountedCumulatedGain`, the intervals as `{lo, hi}`, two `Float64Array`s, 16 bytes a value and nothing
  to free. The same case grows JavaScript's module memory by 524,288 bytes.

### Tests

- Järvelin & Kekäläinen's example ranking and the TREC appendix's, exactly, in Rust, Python and JavaScript; seeded
  rankings against exact fractions (Rust) and against values to 60 digits (Python), the bounds within four units in
  the last place; a small average precision, a short ranking past `i128` and huge late gains, each held narrow; the
  same bits pinned in Python and JavaScript; and the memory run's `ranking` case in all three, held to limits in Rust
  and JavaScript.

## 0.8.13

### Changed

- **An information gain is built in about a quarter of the time, every bit of it the same.** `information_gain` and
  `split_gain` take each count's logarithm once for the three intervals, where they took it for each interval it is
  in, and enclose each interval's ends in integers without reducing them. `log2_fixed` scales a value by a shift and
  one division where the numerator fits, where it divided a bit at a time, and squares in one 64-bit product.
  `Rational::enclose`, and so `Interval::of`, finds the doubles either side of a value between `2^-60` and `2^60` by
  one division, and walks to them as before elsewhere. Every gain, interval, logarithm and enclosure is what it was,
  bit for bit. Measured on one machine, release builds: `split_gain` of 12 counts in 3.4 µs instead of 12 µs, and
  `log2_fixed` in 150 ns instead of 260; choosing the next of 16 attributes over 10,000 items, each split counted
  from bitsets, in 0.048 ms instead of 0.158 in Rust, 0.072 instead of 0.181 in Python and 0.163 instead of 0.353 in
  Node. The logarithms are taken in one walk over the counts that holds nothing, so the memory run's gain case peaks
  at 2,552 bytes in Rust, as 0.8.12's source does; 0.8.12's entry above and the design gave 2,880. See
  [LLD §6.35](FASTWSP-SPEC-LLD.md#635-sets-as-bitsets-and-the-attribute-of-the-most-information-chosen-exactly-bits-set-stat-information-gain).

### Tests

- A gain takes one logarithm for each distinct count (Rust); `log2_fixed` gives what the long division gave, and the
  doubles found in integers are the walk's, over seeded draws of every size, in lowest terms or not (Rust); a gain's
  three intervals are pinned to the bit at the extremes of `u64` in Rust, Python and JavaScript, and enclosures and
  logarithms at the extremes of `i128` in Python and JavaScript.

## 0.8.12

### Added

- `ground::bits::Bits` (BITS-SET): a set of members below `n` held as `⌈n/64⌉` words, 8 bytes for every 64 members
  it may hold, its size the words' population counts. `intersection`, `union` and `difference` give new sets;
  `intersect_with`, `union_with` and `difference_with` change one in place and allocate nothing;
  `intersection_count` counts two sets' meeting without building it. `n` is at most `2^32 − 1`, so every member fits
  32 bits, WebAssembly's too.
- `measure::stat::information_gain`, `split_gain` and `InformationGain` (STAT-INFORMATION-GAIN): what an attribute's
  values tell of `N` items' classes, in bits, Quinlan's (1986) gain over any number of classes in Shannon's (1948)
  entropy; `split_gain` is the entropy of a split itself, each item its own class. The gain is held as a sum of
  `k · log₂ k` terms of whole counts, so `is_zero` is exact and `order` compares two gains exactly: by their
  intervals in bits where those are apart, else in fixed point where that settles it, else over a coprime base of
  the counts, where a tie is every exponent 0, else by multiplying out whole numbers of at most 2^20 bits. The values
  in bits are intervals that hold the true values
  ([§6.35 of the design](FASTWSP-SPEC-LLD.md#635-sets-as-bitsets-and-the-attribute-of-the-most-information-chosen-exactly-bits-set-stat-information-gain)).
- `measure::stat::choose`, `Choice` and `ChoiceFold`: the largest gain, exactly, every index of a tie given so the
  caller's rule settles it; a gain of 0 is never chosen. `ChoiceFold` takes one gain at a time and holds only the best,
  so a caller may compute each gain and let it go: three questions over 50 attributes of 10 values on 10,000 items
  peak at 2,880 bytes in Rust.
- Python `fastwsp.ground.bits.Bits` (with `&`, `|` and `-`) and `fastwsp.measure.stat` `information_gain`,
  `split_gain`, `InformationGain`, `choose`, `Choice` and `ChoiceFold`; JavaScript `ground.bits.Bits` (members as a
  `Uint32Array`, words as a `BigUint64Array`) and `measure.stat` `informationGain`, `splitGain`, `InformationGain`,
  `choose` (each gain read through a copy, so the caller keeps its own), `Choice` and `ChoiceFold`.
- A limit: two gains whose intervals in bits meet and whose `N · gain` the fixed point cannot separate are compared by
  multiplying out whole numbers, each counted as at most 2^20 bits, and refused with `Overflow` past that, so near 2^64
  items two splits a few items apart are refused; at 2^40 items they settle. Over counts that differ, both above
  about 2^62, two gains within about 2^-44 bits are refused too, a coefficient at their common count passing `i128`.

## 0.8.11

### Added

- `ground::graph::Rows` (GRAPH-ROWS): a weighted graph held by its rows, each node's edges in increasing order with a
  whole weight and the row's total, so an edge's share of its row is exact. Built from counts or from exact weights
  (each row scaled by the least common multiple of its denominators); repeated edges add and an edge of weight 0 is
  dropped. It holds 20 bytes an edge and 20 a node, and is built in place: 2,000 nodes and 100,000 edges hold
  2,040,004 bytes, the build's peak too.
- `ground::graph::propagate` and `Propagated` (GRAPH-PROPAGATE): a fixed number of steps of `x = d·x·P + (1 − d)·v`
  from `v`, in integers at 2^62. Every floor is counted, so each true value lies exactly in `[lower, lower + slack]`;
  `top(k)` gives the highest nodes in order, as groups where the intervals do not separate them. The iteration is
  Page, Brin, Motwani & Winograd's (1998) and the form Haveliwala's (2002)
  ([§6.34 of the design](FASTWSP-SPEC-LLD.md#634-weighted-rows-and-personalised-pagerank-graph-rows-graph-propagate-rank-pagerank)).
- `measure::rank::pagerank` and `PageRank` (RANK-PAGERANK): personalised PageRank's top `k`, its order proved. It
  iterates in doubles until the order is proved, a step stops falling, or `max_steps` are taken, then bounds every
  node's distance from the true PageRank by `‖r‖₁ / (1 − d)`, computed in outward-rounded intervals for the
  exact shares and `d`. Neighbours not apart by twice that radius come in one group, so an exact tie is never broken. An
  edge's share is its weight over its row's total, and a row of no weight passes nothing on.
- Python `fastwsp.ground.graph` (`Rows`, `Propagated`, `propagate`) and `fastwsp.measure.rank.pagerank` and
  `PageRank`; JavaScript `ground.graph` (`Rows`, taking the edges as typed arrays, `Propagated`, `propagate`) and
  `measure.rank.pagerank` and `PageRank`.

### Changed

- `Rational::to_f64`'s documentation said its double is within two units in the last place of the exact value. It
  can be more: the numerator and the denominator are each rounded and their quotient rounded again, and
  `1252281126245216946637/9938239455012149` comes out 2.19 units away. It now says three units, and the nearest
  double where both are below 2^53. `Rational::enclose` is unchanged and sound: it widens by two units only where the
  numerator or the denominator is exact. The second scoring of 0.8.11's capabilities found it.

## 0.8.10

### Added

- `measure::stat::segment_probes` and `SegmentProbes` (STAT-PK, STAT-WINDOWDIFF): how far a segmentation of a text
  agrees with a reference one, by a probe of `k` units moved along the text. Pk penalises a probe whose two ends lie in
  one segment in one segmentation and in two in the other; WindowDiff, one that covers a different number of
  boundaries in the two. Each is given as an exact share of the probes, with the counts. A segmentation is its
  boundaries as gaps, the form `lex::tile` gives them in. The probes are counted from one change to the next, so the
  cost is in the boundaries, not in the length of the text. WindowDiff is Pevzner & Hearst's (2002); Pk is credited to
  them as the earliest record of it read, and they attribute it to Beeferman, Berger & Lafferty (1999), not yet read
  ([§6.33 of the design](FASTWSP-SPEC-LLD.md#633-a-segmentation-against-a-reference-stat-pk-stat-windowdiff)).
- Python `fastwsp.measure.stat.segment_probes` and `SegmentProbes`; JavaScript `measure.stat.segmentProbes` and
  `SegmentProbes`, where a count past 2^53 − 1 is a `BigInt`.

## 0.8.9

### Added

- **An example on every capability.** Each of the 121 capabilities' first entry items now carries a runnable
  example in its documentation, a doctest: it shows the capability at work and asserts what it returns. Before, 7 had
  one.
- **The crate's page on docs.rs teaches.** It starts with where to start, a network written as text, read back as a
  rule, checked and recorded, and then one example from each stratum. Below them is the capability index, each code
  linked to its entry item. The `registry` module's page now shows the levels and the tree. docs.rs builds the crate
  with every feature, and marks the items that need the `trained` feature. The crate also declares its keywords and
  categories for crates.io. See [LLD §11](FASTWSP-SPEC-LLD.md#11-the-documents-and-their-authority).

### Changed

- **One CSV: `CAPABILITIES.csv`.** `FASTWSP-DETERMINISM-SCORE-INDEX.csv` and
  `FASTWSP-DETERMINISM-SECOND-SCORING.csv` are merged into it: the index's columns, then the second scoring's, one row
  per capability. `tools/cds.py --csv CAPABILITIES.csv` writes it. The two old files are removed; links to them now
  point at the release that held them. Nothing in the packages changes.

### Tests

- **The page and the examples in the gate.** `tests/test_rustdoc.py` holds the two generated pages to what
  `tools/cds.py --rustdoc` renders from the crate, and counts the examples from the source. A capability without one
  must be declared with its reason, and one declared that has gained an example is refused.

## 0.8.8

### Added

- **`FASTWSP-SCAFFOLD.ipynb`, how the capabilities rest on one another.** A second notebook beside the main one, in
  Python against the installed package. It runs the laws over the registry: layers, no loop, the tree as the
  transitive reduction, no checker resting on what it checks, and the guarantee, cost and scope laws with each named
  exception and its reading. Then five chains of the mathematics, each with the broken part that breaks it where one
  exists: a reduced rational to the canonical form, intervals to dead units, each grow move undone by its shrink move,
  XOR as parity and parity as a symmetric function, and the fold law. Each law names the test that holds it in the
  gate. Nothing in the packages changes. See
  [LLD §5.9](FASTWSP-SPEC-LLD.md#59-how-the-capabilities-rest-on-one-another).

### Tests

- **The scaffold notebook in the gate.** `tests/test_notebook.py` runs it from the top and holds its stored output to
  the run, each law's imports to the entries of the capabilities it names, each law's named test to the file it names,
  and its exceptions, readings included, to the ones `lib/rust/tests/registry.rs` names.

## 0.8.7

### Changed

- **`Network.random` draws the same networks in less memory and time.** A layer was drawn beside a copy of its units,
  and each unit drawn was searched for among all of them, so a layer took twice its memory while it was drawn, and
  time quadratic in its width and in the lists of numerators and denominators. Now each unit is drawn into one buffer
  and compared with the units the layer holds, in place: one by one in a layer of at most 64 units, and in a wider one
  only with those whose first values fold to the same key. The values are counted only up to the widest layer's
  units, which is enough, so a refusal still names their exact count. Every network, every refusal and every draw
  from the seed's stream is what it was. Measured on one machine: a layer of 16,384 units in 6 ms instead of 443 ms;
  a 1-1-1 network over numerators −2000 … 2000 and denominators 1 … 40 in 7 µs instead of 3.3 s; a 784-512-10
  network at a heap peak of 13.1 MB instead of 29.8; and the 3-4-4-2 default in about half the instructions. See
  [LLD §6.9](FASTWSP-SPEC-LLD.md#69-oracle-seed-and-ledger-oracle-budget-oracle-free-gates-oracle-host-oracle-batch-oracle-rescore-oracle-run-bytes-seed-streams-ledger-hash-chain-ledger-replay).
- **A `Splitter` looks a character up among its terminators by a binary search,** in a sorted copy made when it is
  read, so a long list of terminators costs each character the logarithm of its length. The pieces are what they
  were. Splitting 245,000 characters takes 24 % fewer instructions with 60 terminators, and 5 % fewer with the 3 of
  the crate's test list. See [LLD §6.22](FASTWSP-SPEC-LLD.md#622-words-as-data-that-flows-through-lex-split-lex-porter-lex-hashing).
- **The memory run's `forward` limits.** Rust's falls to 1,390,592 bytes with its figure. JavaScript's rises from 8
  pages to 10: the copy `Network.random` no longer makes had grown the module's memory, which `scaled` then reused,
  and now `scaled` grows it itself, by two pages more in that case. See
  [LLD §9.6](FASTWSP-SPEC-LLD.md#96-the-memory-run).

### Tests

- **Drawn as before.** Random networks with saturated layers, layers wider than 64 units, units whose keys collide,
  values at the ends of 128 bits and a list of 160,000 pairs, and a long list of terminators in scripts other than
  Latin, each pinned in Rust, Python and JavaScript to the digest 0.8.6 gives, with a regression case of the same.

## 0.8.6

### Fixed

- **−2^127 reads back as it is written.** A rational's text, `-170141183460469231731687303715884105728` for the least
  128-bit number, was refused by every reader as too large, though the crate writes it. So a network holding that
  weight did not read back from its own text, an edit read from its text was refused (the `Edit` itself applied), and
  a fold whose bytes held it, an observed fold over such a value, did not read back. The reader now puts the sign on
  before the number becomes 128 bits, so both ends of the range read as written, and a number past either end is still
  refused as `Overflow`, never wrapped. Every text that read before reads the same. See
  [LLD §6.1](FASTWSP-SPEC-LLD.md#61-numbers-rational-float-interval-and-the-scalar-trait-num-rational-num-interval-num-float).

### Tests

- **The fold law.** One test in each language holds every fold, all ten, under every policy it takes, over every cut
  of a seeded stream in three: a commutative monoid, one pass its homomorphism, for every item and only what matches;
  the same in order for the last w; identity and commutation for the k commonest, whose merge keeps one pass's bounds
  and not one pass. See [LLD §6.20](FASTWSP-SPEC-LLD.md#620-folds-data-that-passes-through-table-keep-data-count-then-compile).
- **Equalities between capabilities.** XOR is parity of two; `apply(a, diff(a, b)) = b` over seeded pairs, the empty
  edit and the ends of 128 bits included; and the canonical form is kept by each move alone, a permutation, a positive
  rescaling and a flip.

## 0.8.5

### Changed

- **One interval arithmetic.** The bounds' interval step, in `interval`, in `linear`'s intersection and in
  `decision_safe`, is now NUM-INTERVAL's arithmetic at exact ends, written once with `Interval`'s own. In the index,
  BOUND-INTERVAL, BOUND-LINEAR-RELAXATION and BOUND-SAFE-DECISION rest on NUM-INTERVAL. Every answer and every
  refusal is what it was, `Interval`'s bits included, and nothing public is added or removed. See
  [LLD §6.1](FASTWSP-SPEC-LLD.md#61-numbers-rational-float-interval-and-the-scalar-trait-num-rational-num-interval-num-float)
  and [§6.5](FASTWSP-SPEC-LLD.md#65-bounds-on-a-box-bound-interval-bound-linear-relaxation-bound-branch-and-bound-bound-safe-decision-bound-unit-status).

## 0.8.4

### Added

- **Linear programs, exact and certified.** Rust's `ground::lp` (LP-SIMPLEX): `lp::maximize(rows, g)` answers
  `max g · x` subject to rows `a_r · x ≤ β_r`, `x` free, in exact rationals, by the simplex method on the dual with
  Bland's rule. The answer is `Solution::Optimal { value, x, u }`, `Unbounded { x, ray }` or `Infeasible { y }`, each
  with its certificate, and `lp::verify(rows, g, &solution)` gives the reasons a certificate fails, empty when it
  holds. Python's `fastwsp.ground.lp` gives `maximize` and `verify`, an answer a tuple tagged `"optimal"`,
  `"unbounded"` or `"infeasible"` with `Fraction`s; JavaScript's `ground.lp` gives them with arrays of exact texts.
  BOUND-BRANCH-AND-BOUND's program is now this one, and the bound rests on it; its answers are what they were. The
  program it had answered "unbounded" where the primal and the dual are both infeasible, a case no released path
  reached; LP-SIMPLEX answers it as infeasible. See
  [LLD §6.32](FASTWSP-SPEC-LLD.md#632-linear-programs-exact-and-certified-lp-simplex).

## 0.8.3

### Added

- **A batch draws itself.** Rust's `Batch::draw(stream, points)` gives the batch's size in picks from `0..points`, each
  the next uniform draw below `points` on the stream it is given, with replacement; `points = 0` is refused and moves
  the stream not at all. The host draws each call's batch this way from its stream `oracle.batch`, so every batch and
  every score is what it was. In the index, ORACLE-BATCH names it and rests on SEED-STREAMS, and ORACLE-HOST rests on
  ORACLE-BATCH instead of carrying it. See [LLD §6.9](FASTWSP-SPEC-LLD.md#69-oracle-seed-and-ledger-oracle-budget-oracle-free-gates-oracle-host-oracle-batch-oracle-rescore-oracle-run-bytes-seed-streams-ledger-hash-chain-ledger-replay).

### Fixed

- **PROTOCOL-RUN's cost law is polynomial.** For a read task, its plan makes a symmetric copy of the task's network for
  each repeat, and each copy is a pass over the whole network, so the cost scores 15, not 20 (the reading *repeat* of
  [LLD §4.4](FASTWSP-SPEC-LLD.md#44-scores-the-code-decides)). Its CDS is 90, in the Proof band, and the host
  stratum's mean CDS is 48.8.

## 0.8.2

### Added

- **Each capability says what it rests on, what it carries and what checks it.** Rust's `Capability` gains
  `rests_on`, `carries` and `checked_by`, Python's the attributes of the same names, and JavaScript's record `restsOn`,
  `carries` and `checkedBy`, each the codes of other capabilities in index order. A capability rests on another when
  its law cites the other's, so a wrong one could make it wrong; it carries one whose values it only holds or passes
  on; and it is checked by one a second party runs to confirm its outputs. Every capability its code reaches is
  declared one of the first two, and resting on has no loop. `Capability` is non-exhaustive in Rust, so the fields
  break no code. See [LLD §5.9](FASTWSP-SPEC-LLD.md#59-how-the-capabilities-rest-on-one-another).
- **The index has the levels.** Resting on puts the capabilities in 8 levels, as Parnas defines them. The design draws
  the tree (the transitive reduction), and `FASTWSP-DETERMINISM-SCORE-INDEX.csv` gains the columns `rests_on`,
  `carries`, `checked_by` and `level`, after the ones it had.

## 0.8.1

No change for code that uses fastwsp.

### Changed

- **The Rust documentation names an owner for every public item.** Each module's page opens with a line for each of
  its capabilities, and those lines now link every public function, type and constant that implements one, 106 more
  than before. A method goes with its type unless another capability names it, so a table's `digest` is listed with its
  `bytes` under DATA-TABLE-BYTES. The `registry` and `error` modules are outside the capabilities. See
  [LLD §5](FASTWSP-SPEC-LLD.md#5-capability-index).

## 0.8.0

A minor, so it may change the API, and it does, as below: four changes, the last with what it means for a merged
fold's bytes. §8 of the design says why such changes wait for a minor.

### Changed

- **`SuccessRule.digest` is a method in Python and JavaScript**, `rule.digest()`, as `digest` is on every record and
  fold and as Rust has it. It was a property there, so code that reads `rule.digest` must now call it.
- **Rust: `#[non_exhaustive]`** on the records and open enums that may grow: `host::protocol::Record`,
  `host::protocol::Judgement`, `host::task::Reply`, `make::fault::Fault`, `measure::ledger::Record`,
  `measure::stat::Gains`, `Selective`, `SelectiveLean` and `SelectiveLeanPaired`. Code outside the crate can no
  longer write one of those structs as a literal, or match one of those enums without a wildcard arm. A
  `ledger::Record` is made with `Record::new(kind, streams, fields)`, and its fields can still be set. A later
  release can add a field or a variant to one of them without breaking that code. Python and JavaScript are unchanged.
- **An observed table's network is smaller, and differs.** Its rules never overlap: one rule for each distinct input
  seen, fixing every input. So `from_points` and a fold's result now compile the majority lookup without the priority
  layer, in three layers, relu, relu, linear. It grows with the inputs seen, not with their square: 1,000 inputs of
  a 64 × 64 domain took 1.92 MB in Rust and now take 0.81 MB, and 4,096 took 21 MB in JavaScript and now take 4.2.
  It decides as before at every point of the domain, but it is another network, so its text and its digest change.
  See [LLD §6.4](FASTWSP-SPEC-LLD.md#64-compilers-and-the-one-rulelist-build-decision-list-build-symmetric-build-truth-table-read-decision-list).
- `ObservedFold::merge` (Python `ObservedFold.merge`, JavaScript `ObservedFold.merge`) now merges two folds that
  keep the k commonest, where it refused them before. It merges them as Agarwal, Cormode, Huang, Phillips, Wei & Yi
  (2012, §2, Theorem 1) merge Misra–Gries summaries. The counts are added; when more than k are held, the (k + 1)-th
  largest comes off every count, and `drops` grows by it. The merged fold keeps one pass's bounds, and its default
  stays exact, but what it keeps may differ from one pass and with the order of the merges. Two folds whose points
  together pass `u64::MAX` are refused with `Overflow`, and the fold is left as it was. See
  [LLD §6.20](FASTWSP-SPEC-LLD.md#620-folds-data-that-passes-through-table-keep-data-count-then-compile).
- **The bytes of a merged fold need this release to read.** A fold that keeps the k commonest now reads back with
  `(k + 1)·drops ≤ seen − kept`, where readers of 0.6.x wanted equality, so an earlier release refuses a fold this
  release has merged. A fold that was never merged writes the same bytes as before, and every release reads it.

## 0.6.24

### Added

- `measure::stat::inter_coder`, `InterCoder` and `InterCoderFold` (STAT-COHEN-KAPPA, STAT-SCOTT-PI): how far two
  coders agree beyond chance, having each put the same items into one of `k` categories. `InterCoder` gives Cohen's
  kappa and Scott's pi, with the agreement observed and the agreement each expects by chance, all exact; Artstein &
  Poesio's (2008) worked example comes out as kappa 121/151 and pi 2393/2993. The fold takes an item, a cell of a
  confusion table or two lists of labels at a time, keeps one count a category for each coder, and is the same in any
  order and split. Where both coders put every item in one category, both values are 0/0, and that is refused as
  `OutsideDomain`, never given as NaN or as 1. The credits to Cohen (1960) and Scott (1955) rest on Artstein &
  Poesio's account and are not yet checked against the published papers ([§6.31 of the
  design](FASTWSP-SPEC-LLD.md#631-two-coders-agreement-beyond-chance-stat-cohen-kappa-stat-scott-pi)).
- Python `fastwsp.measure.stat.inter_coder`, `InterCoder` and `InterCoderFold`; JavaScript
  `measure.stat.interCoder`, `InterCoder` and `InterCoderFold`, where a count past 2^53 − 1 is a `BigInt`.

## 0.6.23

### Fixed

- `canonical` could panic, in a release build too, on a ReLU unit whose weights and bias hold the least 128-bit
  number, −2^127: it took the greatest common divisor by negating its numbers, and the magnitude of −2^127 is no
  128-bit number. A row such as (−2^127, −1) panicked in a release wheel and trapped in WebAssembly; a row of 0 and
  −2^127 alone panicked in a debug build and was refused in a release build only because the negation wrapped. The
  greatest common divisor is now taken on magnitudes, as `Rational` already took it, and the whole crate uses that one.
  A row whose divisor is 2^127 is refused as an `Overflow` of "the canonical form"; every other row is reduced exactly,
  and every result that did not panic is the same.
- `repair::visible` and the structure reader took a row's common factor the same way and could panic in a debug build.
  `visible` now refuses a common factor of 2^127, which its edit program cannot write, as an `Overflow` of "a visible
  repair"; the structure reader reads such a network as having no reading, as it did a row whose factor overflowed.

## 0.6.22

No change for code that uses fastwsp.

## 0.6.21

No change for code that uses fastwsp. Not released: a test of a host package was wrong on one platform, so its check could not pass; 0.6.22 holds what it held.

## 0.6.20

No change for code that uses fastwsp.

## 0.6.19

### Changed

- [examples/live](examples/live/README.md)'s page is dark: its colours no longer follow the system's, and the charts'
  lines are brightened to read on the dark ground.

## 0.6.18

### Added

- [examples/live](examples/live/README.md)'s text run ranks by BM25 with `Collection.rank`, the top 10 in one call, and
  learns with the averaged perceptron beside the perceptron, from Bayes's network and from zeros. At 6,000 documents
  of 4,096 slots, the averaged perceptron from zeros gets 2,840 of the 3,000 held-out documents right where the
  perceptron gets 2,717, and the module's memory peaks at 74.8 MB as before.

## 0.6.17

### Added

- `repair::averaged_perceptron(start, points, passes)` (REPAIR-PERCEPTRON): the averaged parameters of Collins (2002,
  §2.5). Each weight and bias is the exact mean of its values after every point of every pass. The run, its mistakes
  and its convergence are the perceptron's, and the `Learned` holds the averaged network and the edit to it. A run that
  converges early holds its last weights through the passes it does not run. Python `averaged_perceptron`, JavaScript
  `averagedPerceptron`.
- `rank::Collection::rank(query, documents, k1, b, frac_bits, top)` (RANK-BM25): the documents ranked by their BM25
  scores, the `top` of highest score as `(index, score)`, highest first, a tie to the lower index. The documents are
  any iterator, each scored and let go, and only the `top` are held. Python `Collection.rank` takes a list, with
  `top=None` for all. JavaScript `Collection.rank` reads each document only as it scores it, so ranking 1,000
  documents does not grow the module's memory.
- The memory run ([§9.6 of the design](FASTWSP-SPEC-LLD.md#96-the-memory-run)) has two cases more, in Rust, Python and
  JavaScript:
  - `rank`, the `bm25` case's 1,000 documents ranked in one call with the top ten kept. It takes 632 bytes in Rust
    and no pages in JavaScript, held to 1 KiB and one page.
  - `averaged`, the averaged perceptron over the `learning` case's points. It takes 0.28 MB in Rust and 36 pages in
    JavaScript, held to 318 KiB and 40 pages.

## 0.6.16

### Added

- The memory run ([§9.6 of the design](FASTWSP-SPEC-LLD.md#96-the-memory-run)) has a case more, in Rust, Python and
  JavaScript: `vectors`, 2,000 sentences as documents, each sentence's words stemmed by Porter's rules, the stems hashed
  into 4,096 signed slots, the counts read as int8 vectors with `from_sparse`, each vector's cosine to the first with
  `cosines`, and the vectors' digest. It takes 8.42 MB in Rust, of which it holds 7.89, the codes, their scales and the
  cosines, and 134 pages in JavaScript, held to 9,488 KiB and 148 pages.

## 0.6.15

### Added

- `vec::Int8Vectors::cosines(i, other, frac_bits)` (VEC-INT8): the cosine of vector `i` with each of `other`'s
  vectors, in order, each as `cosine` gives it, and `None` for a vector of zeros in `other`. One call ranks a set by
  its cosine to one vector: in the live example, 6,000 vectors of 4,096 dimensions in one call where it took 6,000.
  Python `Int8Vectors.cosines` gives ints and `None`; JavaScript `Int8Vectors.cosines` decimal texts and `null`.

## 0.6.14

### Fixed

- `Int8Vectors::digest` and `Block::digest` hash their bytes as they write them, a block of 4 KiB at a time, where
  they wrote the bytes out whole and hashed that copy. A digest of the bulk values now holds nothing beside them: in
  JavaScript, the digest of 6,000 int8 vectors of 4,096 dimensions grew the module's memory by 23.5 MB and now leaves
  it as it was. Every digest is the same.

## 0.6.13

### Added

- `vec::Int8Vectors::from_sparse(dim, rows)` (VEC-INT8): vectors given sparsely, one list a vector of `(index, value)`
  pairs, the hashing trick's counts as `lex::hashed_counts` gives them. They are the vectors `from_i64` gives for the
  same values written out, with the same codes, scales and bytes, and only the pairs cross from Python and JavaScript:
  6,000 documents hashed into 4,096 slots no longer cross as 196 MB of 64-bit numbers ([§6.24 of the
  design](FASTWSP-SPEC-LLD.md#624-vectors-as-int8-codes-vec-int8)). Python `Int8Vectors.from_sparse`; JavaScript
  `Int8Vectors.fromSparse`.
- `examples/live` has a fourth run, text to vectors: a corpus split and stemmed by the splitter and Porter's rules read
  as values, hashed into int8 vectors that go to OPFS and back, then ranked by their cosine and by BM25 over the
  corpus's vocabulary, classified by naive Bayes, and learned by the perceptron, each step with its time and the
  module's memory. Its server serves the text values of `tests/`.

### Fixed

- SHA-256, under every `digest()`, copied the whole message to pad it, and the copy grew by doubling: a digest held up
  to four times its bytes while it hashed. It now reads whole blocks in place and pads only the tail, so a digest holds
  nothing beside its bytes, and every digest is the same. In JavaScript, the digest of 6,000 int8 vectors of 4,096
  dimensions grew the module's memory by 23.5 MB where it grew it by 94, and the live example's text run at that size
  peaks at 74.8 MB where it peaked at 212.

## 0.6.12

### Added

- The memory run ([§9.6 of the design](FASTWSP-SPEC-LLD.md#96-the-memory-run)) has four cases more, in Rust, Python
  and JavaScript:
  - `lex`: a text of 2,000 sentences split into its pieces and words, each word stemmed by Porter's rules, and the stems
    hashed into 2^16 slots, held to 2,558 KiB in Rust and 47 pages in JavaScript;
  - `two-way`: a two-way fold of 2,000 rows of 100 columns and its analysis, held to 7 KiB in Rust and one page;
  - `permutation`: 999 arrangements drawn of 1,000 units in ten blocks, a statistic at each, and their p-value, held to
    44 KiB in Rust and two pages;
  - `learning`: the perceptron and Winnow for five passes over 1,000 points of 64 values, held to 264 KiB in Rust and
    41 pages, most of them the points as they cross into the module.

## 0.6.11

### Added

- `measure::stat::two_way` and `TwoWayFold` (STAT-TWO-WAY-ANOVA): the analysis of variance into more than two
  portions of Fisher (1925), §42, for a table of one value a cell, rows by columns, such as seeds by arms: each sum of
  squares, its degrees of freedom and mean square, and each ratio to the remainder's, exact. The fold takes a row at a
  time, keeps one sum a column, and is the same in any order and split. It gives Fisher's Table 45 from his Table 44
  exactly.
- `measure::stat::Permutations` and `PValue` (STAT-PERMUTATION-TEST): a permutation test within blocks. It deals
  every arrangement but the identity in order where there are no more than the draws asked for, and otherwise draws
  them from a seed, each dealt on its own; the caller computes its statistic at each and is never called, and
  `p_value` gives (b + 1)/(m + 1), the p-value of Phipson & Smyth (2010), exact where every arrangement was dealt and
  never 0 ([§6.29 of the
  design](FASTWSP-SPEC-LLD.md#629-how-a-score-depends-on-what-was-varied-stat-two-way-anova-stat-permutation-test)).
- Python `fastwsp.measure.stat.two_way`, `TwoWay`, `TwoWayFold`, `Permutations` and `PValue`; JavaScript
  `measure.stat.twoWay`, `TwoWay`, `TwoWayFold`, `Permutations` and `PValue`.

## 0.6.10

### Added

- `search::repair::perceptron` (REPAIR-PERCEPTRON): the perceptron of Collins (2002), his Figure 2, with one row and
  one bias a class, from any one-layer linear network: each mistake adds the point to its class's row and takes it
  from the chosen one's, and a pass with no mistake ends the run. So it repairs a network, such as the one naive Bayes
  compiles, and gives a `repair::Learned`: the network it ends on, the edit from the start, and every mistake as a
  `repair::Mistake`.
- `search::repair::winnow` (REPAIR-WINNOW): WINNOW1 and WINNOW2 of Littlestone (1988), `repair::Winnow::Eliminate`
  and `Demote`, on inputs and classes of 0 and 1, the weights exact, a sum equal to θ choosing 0, given as a
  two-output network that `decide` reads as Winnow chooses ([§6.28 of the
  design](FASTWSP-SPEC-LLD.md#628-learning-one-mistake-at-a-time-repair-perceptron-repair-winnow)).
- Python `fastwsp.search.repair.perceptron`, `winnow` and `Learned`; JavaScript `search.repair.perceptron`, `winnow`
  and `Learned`.

## 0.6.9

### Added

- `make::data::NaiveBayesFold` (DATA-NAIVE-BAYES): multinomial naive Bayes after McCallum & Nigam (1998), their
  equations 4 and 6 with labelled documents, counted as a fold: documents per class and each term's occurrences per
  class, added to and merged in any order; a token outside the vocabulary is counted aside. `scores(document,
  frac_bits)` is each class's `log θ_c + Σ N_t log θ_{t|c}` in base 2 by `log2_fixed`, the same on every platform
  and within `2(1 + n)` units below the real sum for a document of `n` tokens, so a lead of that much decides the
  real posterior. `network(frac_bits)` compiles the same scores into a one-layer network, so `decide` chooses by them and
  `decide_or_abstain`, in exact mode at the margin `2n + 1`, answers only the real posterior's largest class ([§6.27 of
  the design](FASTWSP-SPEC-LLD.md#627-naive-bayes-counted-then-compiled-data-naive-bayes)).
- Python `fastwsp.make.data.NaiveBayesFold`; JavaScript `make.data.NaiveBayesFold`.
- The memory run has a case `bayes`: the same 1,000 documents in four classes counted, each scored for every class,
  and the fold compiled into its network, held to 407 KiB in Rust and four pages in JavaScript.

## 0.6.8

### Added

- `measure::rank::Collection` (RANK-BM25): BM25 after Robertson & Zaragoza (2009), their equation 3.15 with the
  weight of equation 3.3, summed over a query's terms. The collection is a fold of its counts (documents, summed
  length, and the documents holding each term), added to and merged in any order. `bm25(query, document, k1, b,
  frac_bits)` takes the logarithm in base 2 by `log2_fixed` and floors each term's weight at `2^f`, so a score is the
  same on every platform and lies within 3 units a query term below the real one: a lead of that much orders the
  real scores ([§6.26 of the design](FASTWSP-SPEC-LLD.md#626-documents-ranked-by-bm25-rank-bm25)).
- Python `fastwsp.measure.rank.Collection`; JavaScript `measure.rank.Collection`, which reads its arrays in place.
- The memory run has a case `bm25`: a collection of 1,000 documents of 100 tokens, each scored for a query of five
  terms, held to 51 KiB in Rust and a page in JavaScript.

## 0.6.7

### Added

- `ground::lex::block_scores` (LEX-TEXTTILING): TextTiling's block comparison after Hearst (1997), one score a gap
  between token-sequences, the cosine of the term counts of the blocks on each side as `⌊cos·2^f⌋`, exactly. Tokens
  are term indices, or none for a token that counts towards its sequence's size only (a stop word); which words are
  stop words and how a word becomes a term is the caller's. Linear in the tokens.
- `ground::lex::tile`, `Tiling` and `Cutoff` (LEX-TEXTTILING-DEPTH): TextTiling's depth stage on any exact gap scores
  (block scores, or a cosine of sentence vectors): smoothing, each gap's depth, and the boundaries. A boundary is a
  gap the scores climb from on both sides (on its one side at the first or last gap) whose depth exceeds the mean
  less the standard deviation (or half of it), decided by comparing squares, or a fixed exact depth (`Cutoff::Above`,
  for scores still arriving). They are taken deepest first, at least a given number of gaps apart ([§6.25 of the
  design](FASTWSP-SPEC-LLD.md#625-text-tiled-by-its-vocabulary-lex-texttiling-lex-texttiling-depth)).
- Python `fastwsp.ground.lex.block_scores`, `tile` and `Tiling`, the cutoff `"liberal"`, `"conservative"` or an int
  or `Fraction`; JavaScript `ground.lex.blockScores`, `tile` and `Tiling`, the cutoff a name or an exact value.
- The memory run has a case `tiling`, TextTiling over 100,000 tokens, held to 0.59 MB in Rust and 1.06 MB in
  JavaScript.

## 0.6.6

### Added

- `ground::vec::Int8Vectors` (VEC-INT8): vectors of one dimension as int8 codes, each vector with one dyadic scale,
  the least `m·2^e` (`m` of 24 bits) whose 127 times holds the vector's peak, each value coded to nearest, ties to even;
  read from doubles or whole numbers exactly. Between two vectors: the dot product of the codes, their cosine by
  `cos_fixed`, and the similarity `s_i·s_j·(q_i · q_j)` with its bound `s_i·s_j·(2‖q_i‖₁ + 2‖q_j‖₁ + d)/4`, both exact,
  so the dot product of the vectors read lies within the bound of the similarity. Bytes, digest and `read`, in one
  canonical form ([§6.24 of the design](FASTWSP-SPEC-LLD.md#624-vectors-as-int8-codes-vec-int8)).
- Python `fastwsp.ground.vec.Int8Vectors`, with numpy reading the codes in place; JavaScript `ground.vec.Int8Vectors`,
  reading a `Float64Array`, a `Float32Array`, a `BigInt64Array` or an array.

## 0.6.5

### Added

- `ground::num::log2_fixed` (NUM-LOG2-FIXED): the binary logarithm of a positive exact number in fixed point, by
  integers alone, the same bits on every platform: never above the floor of `log2(x)·2^f` and at most one unit below
  it, and exact at a power of two; up to 48 binary places
  ([§6.23 of the design](FASTWSP-SPEC-LLD.md#623-a-logarithm-and-a-cosine-by-integers-alone-num-log2-fixed-num-cos-fixed)).
- `ground::num::cos_fixed` (NUM-COS-FIXED): the cosine of two vectors in fixed point from their dot product and squared
  norms, exactly the floor of `|cos|·2^f` with the dot product's sign, by the integer square root; up to 62 binary
  places. A zero vector, and three numbers no two vectors give, are refused, and a product past 128 bits is `Overflow`.
- Python `fastwsp.ground.num.log2_fixed` and `cos_fixed` give an `int`; JavaScript `ground.num.log2Fixed` and
  `cosFixed` give its decimal text.

## 0.6.4

### Added

- `ground::lex`: sentences, words and counts, by rules over lists the caller hands in. fastwsp holds no vocabulary,
  word list or language: each list is a value read from a closed text form, refused whole with every wrong line named,
  and named by the SHA-256 digest of its bytes
  ([§6.22 of the design](FASTWSP-SPEC-LLD.md#622-words-as-data-that-flows-through-lex-split-lex-porter-lex-hashing)).
- `lex::Splitter` and `lex::Pieces` (LEX-SPLIT): a text cut into paragraphs of sentences, and into words, by fixed
  rules over the terminators, closers, openers, abbreviations, initials, list markers, apostrophes and joiners a
  splitter lists. A list item is a sentence of its own, and its marker never ends a sentence.
- `lex::SuffixRules` and `lex::TermMap` (LEX-PORTER): suffix rules written in Porter's notation, over an alphabet the
  rules name, read and run by the crate; `stem` and `measure`. Porter's English rules of 1980 are one such value,
  carried by the tests. A term map is any normaliser's output, handed in; the terms it does not hold are counted.
- `lex::hashed_counts`, `lex::fnv1a64` and `lex::Vocabulary` (LEX-HASHING): the hashing trick, each token's sign
  added to its slot, both from one 64-bit FNV-1a hash, the same one SEED-STREAMS keys its streams with; or counts
  over a vocabulary handed in, with the tokens it does not hold counted.
- Python `fastwsp.ground.lex` and JavaScript `ground.lex` carry every name, with the same bytes and digests.

## 0.6.3

### Added

- `ground::block::Block` (BLOCK-VALUE): many exact numbers in one array, a shape and a whole numerator for each place
  over one denominator, `i32` or `i64`, always in its canonical form, so equal values give equal bytes and digests.
  It is made `from_i32`, `from_i64` or `from_rationals`, and written and read back as bytes
  ([§6.21 of the design](FASTWSP-SPEC-LLD.md#621-blocks-many-exact-numbers-at-once-block-value)).
- `add_block` on `AgreementFold` and `ObservedFold` (`addBlock` in JavaScript): the points as two blocks, the inputs
  and the classes, the same as `add_all` of them.
- In Python, `Block.from_i32` and `from_i64` take any buffer of that integer type, such as a numpy array, copied once,
  and numpy reads a block in place through `__array_interface__`. In JavaScript, `Block.fromI32` and `fromI64` take an
  `Int32Array` or a `BigInt64Array`, copied once, and `asI32()` and `asI64()` copy the numerators out.
- The memory run's case `stream-block`: D5's stream added as blocks. In Python the process's peak grows by 0.58 to
  0.83 MB over seven runs, where the same points as lists grow it by 1.12 to 1.52 MB, and in JavaScript the module's
  memory does not grow, where lists grow it by 0.25 MB.

## 0.6.2

### Changed

- A network the rule compiler builds holds every weight after its first layer, each −1, 0 or 1, as one byte naming it,
  where it held a whole exact number of 32 bytes. Its priority layer has a place for every pair of rules, so this is
  most of what an observed table (`make::data::from_points`) and an observed fold's result cost. The networks are the
  same: their weights, text, digests and every result. In the memory run
  ([§9.6 of the design](FASTWSP-SPEC-LLD.md#96-the-memory-run)) a fold's result over D5's 512 inputs takes 0.71 MB in
  Rust and 0.69 MB in JavaScript, down from 9.27 MB and 17.56 MB, and an observed table of 1,000 inputs 1.92 MB and
  2.06 MB, down from 37.06 MB and 68.50 MB. In JavaScript an observed table of 4,096 inputs takes 21 MB, down from about
  1 GB. Memory still grows with the square of the distinct inputs, at a byte a pair.
- In Rust, `Layer::w_all` makes the whole `W` the first time it is asked for, for a layer held as bytes, and keeps it
  with the layer; `Layer::w`, `Network::entries`, `get`, `weights` and the forward pass read the bytes, and so do
  `layers()` in Python and JavaScript.

## 0.6.1

### Added

- [examples/live](examples/live/README.md): a page that runs fastwsp in a browser Worker and draws, as it runs, its time, the
  module's memory and what it writes to the browser's private file system (OPFS): forward passes, a fold streaming its
  state to OPFS and read back, and observed tables of growing size, each in a Worker of its own. It uses the npm
  package as built, and needs no dependency.
- The memory run ([§9.6 of the design](FASTWSP-SPEC-LLD.md#96-the-memory-run)) measures a fixed set of cases in Rust,
  Python and JavaScript, with every check: Rust counts the bytes the core allocates, JavaScript the growth of the
  module's memory, Python the process's peak. Rust's and JavaScript's figures are held to limits in
  `tests/memory-budget.txt`. The timing run and the memory run in JavaScript are set beside the last npm release.

## 0.5.2

### Changed

- `canonical` (`law::sym`, SYM-CANONICAL) refuses a network with a hidden unit that has no place of its own, with
  `OutsideDomain` naming the unit, for relu, tanh and linear layers: a unit whose incoming row is zero, and two units
  of one layer whose rows are equal once normalized. 0.5.0 gave such a network and a symmetric copy of it different
  forms. A network that `split_unit` (`make::grow`) gives has two such units; `merge_duplicates` (`know::shrink`)
  merges them, and the merged network has the canonical form of the network it was split from. The general reader
  (`know::read`) takes the same steps without the refusals, then shrinks, as before.
- The registry: fifty-two capabilities take the score that a second, independent scoring settled ([§4.5 of the
  design](FASTWSP-SPEC-LLD.md#45-the-second-scoring)). The mean is 86.7, from 88.8, and the bands are Law 61, Proof 22,
  Bound 9, Trial 5 and Frontier 6. SYM-CANONICAL's cost is linear and its scope a subclass.

### Added

- [FASTWSP-DETERMINISM-SECOND-SCORING.csv](https://github.com/FastWSP/fastwsp/blob/v0.5.2/FASTWSP-DETERMINISM-SECOND-SCORING.csv): the second scoring as data. For
  each capability it holds the first and the second scores, the second scorer's reason for each component, and how each
  disagreement was settled.

### Fixed

- The Rust documentation of `search::arm` links to `reference`; the link was ambiguous and rendered as plain text.

### Tooling

- `cargo doc` runs with warnings denied, in the gate and in the check workflow.
- A version may be a release candidate, `X.Y.Z-rc.N`. crates.io and PyPI take it as a prerelease, npm takes it under
  the dist-tag `next`, and its GitHub Release is a prerelease.
- From 1.0.0 on, the regression suite lets only a major release remove a name.
- This changelog. `tools/bump.py` turns its Unreleased section into the version it sets, and the release workflow
  refuses a version that has no entry here.
