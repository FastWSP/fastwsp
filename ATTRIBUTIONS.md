# Attributions

fastwsp builds on other people's work. This file credits all of it: every source that
[FASTWSP-NOTEBOOK.ipynb](FASTWSP-NOTEBOOK.ipynb) names, the methods its capabilities rest on, the code fastwsp
is built with, and the work that started it. Entries are grouped by kind and use one format in each group. Section
numbers (§) refer to the notebook; codes such as `GROW-NET2WIDER` are capabilities of the
[index](CAPABILITIES.csv).

**How credit is given in this repository.**
- Work is credited where it is used: in the notebook, the [design](FASTWSP-SPEC-LLD.md), the README and code comments.
  Each credit names the author, the repository or the publication, and the link sits on descriptive text.
- Exact wording, even a short distinctive phrase, is put in quotation marks.
- When an article summarises a study, both are credited.
- A capability of the index that rests on work that can be named carries a credit: the authors and year of that work,
  each of whom is listed here. One with no origin that can be named carries none. A capability's code is named after its method; after its authors only where the field itself names the method
  after them (`BUILD-MCCULLOCH-PITTS`); and plainly where no origin can be named. A test confirms that every name in a
  credit appears in this file.
- A capability that computes a published method also names the method, and says whether fastwsp computes it as
  published or with a departure, which it names ([§7.4 of the design](FASTWSP-SPEC-LLD.md#74-published-methods)).
- Datasets and environments that the notebook names only because a cited study used them are listed below with their
  origin, as far as it is known. fastwsp loads none of them.

If something of yours is used here and not credited, or credited wrongly, please open an issue.

## Code & Repositories

- [weight-space-programming](https://github.com/Snowflake-Labs/weight-space-programming) by Snowflake Labs
  (Apache-2.0). The code of Josh Reini's replication of the car-policy repair, listed under Articles below. fastwsp's
  text grammar for networks and edits (§10.2) is adapted from its edit language, with exact fractions added. No code
  is copied.
- [PyO3](https://github.com/PyO3/pyo3) by the PyO3 project (Apache-2.0 or MIT). Rust bindings for the Python
  interpreter. `lib/python` uses them to carry calls from Python into the crate.
- [maturin](https://github.com/PyO3/maturin) by the PyO3 project (Apache-2.0 or MIT). It builds `lib/python` into the
  wheels and the source distribution published to PyPI.
- [The Python standard library](https://docs.python.org/3/library/fractions.html) by the Python Software Foundation
  (PSF License). fastwsp's Python package hands exact numbers over as `fractions.Fraction`, and the notebook states
  its exact expected values with it.

## Research Papers

- Ahmed, N. S. (2026). [Can an LLM Actually Reason and Program about Neural Network's Weights or is it just
  memorization on steroids? Exploring "Weight-Space Programming"](https://arxiv.org/abs/2611.08070). arXiv:2611.08070.
  BRAC University. The critical study of reading weights. The notebook takes from it how a familiar dataset misleads
  a reader of weights (§4.1), relabelled outputs as a test (§2.4, §4.2), a published noise margin (§8.5) and the
  effect of rounding the weights a model is shown (§9.4). Credited in `DATA-TWINS`, `BOUND-SAFE-DECISION` and
  `SOCKET-READER`.
- Gross, D. (2026). [Weight-Space Programming of Policies and Their Verification via Model
  Checking](https://arxiv.org/abs/2611.11604). arXiv:2611.11604. The notebook takes from it its matrix convention,
  one row per unit and `W h + b`; the building blocks of written networks (§3, §3.1); the checks a candidate must pass
  and the most common error, a wrong shape (§7.2, §7.3); and the practice of three seeds per experiment (§14.2).
  Credited in `GATE-VALIDITY`, `GATE-SPOT-CHECK`, `BUILD-STEP`, `ORACLE-FREE-GATES` and `PROTOCOL-RUN`.
- Lindholz, M., Ruppel, R., Milnik, A., Halskov, S., Eminovic, S., Hamm, C. A., Schmidt, R., Knupfer, A., Hutter, J.,
  Müller, J. P., Dominguez Aleixo, C., Nawabi, J., Vogel-Claussen, J., & Penzkofer, T. (2026).
  [Weight-Space Programming for Medical Imaging: Do We Still Need Training Data?](https://arxiv.org/abs/2611.12066)
  arXiv:2611.12066. The notebook checks its convolutional network's parameter count (§1.2, §1.5) and takes from it
  what written networks look like, sparse and with few distinct values (§9.3), and the size of one reply (§9.1).
  Credited in `COUNT-SIGNATURE`.
- Varam, D., Aminosharieh Najafi, T., & Atienza, D. (2026). [Mixed Signals: Weight-Space Programming for EEG and
  ECG](https://arxiv.org/abs/2611.13758). arXiv:2611.13758. EPFL. The repair problem of the notebook follows it: the
  four planted faults, the placebo edit and the success thresholds fixed in advance (§5, §14.3). The notebook also
  checks its noise margin (§8.5) and cites its finding that a healthy network was not improved (§3.7, §14.4).
  Credited in `FAULT-VARAM`, which is named after it, and in `ARM-PLACEBO`, `ORACLE-BATCH`, `STAT-PREREGISTERED` and
  `SOCKET-HEALTHY`.
- Chen, T., Goodfellow, I., & Shlens, J. (2015). [Net2Net: Accelerating Learning via Knowledge
  Transfer](https://arxiv.org/abs/1511.05641). arXiv:1511.05641, recorded on arXiv as an ICLR 2016 submission. The
  idea behind growing a network without changing its function (§6). Net2WiderNet replicates a unit and divides its
  outgoing weights among the copies; Net2DeeperNet inserts an identity layer, which the paper states is possible when
  φ(Iφ(v)) = φ(v), as for ReLU. Credited in `GROW-NET2WIDER` and `GROW-NET2DEEPER`, named after its two methods, and
  in `SHRINK-MERGE` and `SHRINK-IDENTITY`, which run them backwards. The silent unit (`GROW-SILENT-UNIT`) and growth
  in depth with tanh (`GROW-DEEPER-TANH`) are not from the paper.

### The methods the capabilities rest on

In order of publication. The notebook cites each one in the section that uses it, and lists them under Sources.

- Huntington, E. V. (1928). The apportionment of representatives in Congress. Transactions of the American
  Mathematical Society, 30, 85–110. The method of equal proportions: a state holding `x` seats bids for the next by
  its population over `√(x(x + 1))`, the bids compared "by the process of squaring and taking reciprocals, without
  extracting square roots"; and, in his summary table, the condition under which one state rather than another
  takes a seat under each of five methods, smallest divisors, the harmonic mean, equal proportions, major fractions
  and greatest divisors. He names J. A. Hill's report of 1911 for the first use of the geometric mean, in a method
  he says differs from his; that report has not been read here. Credited in `PICK-APPORTION`, extended: his
  tables of seats under the five methods, his four ties of equal proportions and his tie of major fractions are
  worked cases of the crate; where he gives a tie to the larger population, the crate gives it whole, as the set
  of fair answers.
- Young, R. C. (1931). [The algebra of many-valued quantities](https://doi.org/10.1007/BF01457934). Mathematische
  Annalen, 104, 260–290. An early arithmetic of intervals. Credited in `NUM-INTERVAL`.
- McCulloch, W. S., & Pitts, W. (1943). [A logical calculus of the ideas immanent in nervous
  activity](https://doi.org/10.1007/BF02478259). Bulletin of Mathematical Biophysics, 5(4), 115–133. Threshold units
  for conjunction, disjunction and conjoined negation. `BUILD-MCCULLOCH-PITTS` is named after them; its stand-alone
  NOT, with a negative weight and a bias, is the later relative form of their absolute inhibition.
- Mann, H. B., & Whitney, D. R. (1947). On a Test of Whether One of Two Random Variables is Stochastically Larger
  than the Other. The Annals of Mathematical Statistics, 50–60. The statistic U: with the x's and the y's "arranged
  in order", "Let U count the number of times a y precedes an x", the arrangement being "unique with probability 1"
  because both variables are continuous, so that a tie is not treated (§3, p. 51); U = mn + m(m + 1)/2 − T, T
  Wilcoxon's sum of the ranks of the y's (p. 51); the mean of U, nm/2, and its variance, nm(n + m + 1)/12, when the
  two variables have one distribution (eqs. 2 and 5, pp. 51 and 55); and Table I, "Probability of Obtaining a U not
  Larger than that Tabulated", for samples of up to eight each (pp. 52–54). Credited in `SCORE-PAIRS-IN-ORDER`,
  extended: U is the count of pairs in order with the x's the high side, a tied pair counts one half, and the share
  of pairs in order is U over mn where nothing is tied; every count is exact, and no distribution, table or test is
  given. Their example of p. 60, U = 1 for "x1x2x3x4x5y1x6y2y3y4y5y6", the equations (2) and (5), and Table I where
  the two samples are of one size, from 3 to 8, are among its tests. They say that the test "was first proposed by
  Wilcoxon", whose paper in the Biometrics Bulletin of 1945 "gave only a few points of the distribution of his
  statistic" (pp. 50–51), and that it "had already been proposed by K. K. Mathen" in Sankhyā, 1946 (p. 60); neither
  has been read here.
- Shannon, C. E. (1948). [A Mathematical Theory of
  Communication](https://doi.org/10.1002/j.1538-7305.1948.tb01338.x). Bell System Technical Journal, 27(3), 379–423.
  Entropy, H = −K Σ pᵢ log pᵢ, the one measure meeting his three requirements (§6, Theorem 2), in bits when the base
  is 2 (§1, a word he credits to J. W. Tukey); the conditional entropy, never above the entropy (§6, properties 5 and
  6). Credited in `STAT-INFORMATION-GAIN`.
- Dantzig, G. B. (1951). Maximization of a linear function of variables subject to linear inequalities. Chapter XXI
  of Koopmans (ed.), Activity Analysis of Production and Allocation, Cowles Commission Monograph 13, John Wiley &
  Sons, 339–347. The simplex method. Credited in `LP-SIMPLEX`, extended: solved on the dual in exact rationals, every
  answer, optimal, unbounded or infeasible, given with its certificate.
- Anderson, R. L. (1953). [Recent advances in finding best operating
  conditions](https://doi.org/10.1080/01621459.1953.10501200). Journal of the American Statistical Association,
  48(264), 789–798. Credited in `ARM-RANDOM-SEARCH`.
- Scott, W. A. (1955). [Reliability of content analysis: The case of nominal scale
  coding](https://doi.org/10.1086/266577). Public Opinion Quarterly, 19(3), 321–325. The index pi: two coders'
  agreement beyond chance, the agreement expected by chance taken from one distribution of the categories for both
  coders, their labels pooled. Credited in `STAT-SCOTT-PI`, extended: the index alone, exact, with no standard error
  or test. Not yet checked against the published paper: credited from Artstein & Poesio's account of it (2008,
  §2.4), which quotes it (pp. 322–323).
- Kuhn, H. W. (1955). [The Hungarian method for the assignment problem](https://doi.org/10.1002/nav.3800020109).
  Naval Research Logistics Quarterly, 2(1-2), 83–97. The problem is "the quest for an assignment of persons to jobs
  so that the sum of the n scores so obtained is as large as possible", met by a method drawn from "ideas latent in
  the work of two Hungarian mathematicians". That much is its abstract, which is what has been read; the paper itself
  has not yet been read here, so the method as built is derived in the design and proved by its prices, and none of
  the paper's own examples is a test. Credited in `ASSIGN-COST`, extended: the least total where the abstract asks for
  the largest; forbidden pairs; of several cheapest the least in order; whether it is the only one, proved either way.
- Chow, C. K. (1957). [An optimum character recognition system using decision
  functions](https://doi.org/10.1109/TEC.1957.5222035). IRE Transactions on Electronic Computers, EC-6(4), 247–254.
  The decision to reject, and a test that rejects when the second-highest output comes within a set fraction of the
  highest (p. 248). Credited in `NET-REJECT-OPTION`, in `STAT-SELECTIVE-LEAN`, whose lean is the highest output
  such a test turns down, and in `PICK-DECIDE`, whose decision may likewise say nothing.
- Munkres, James (1957). [Algorithms for the Assignment and Transportation Problems](https://doi.org/10.1137/0105003).
  Journal of the Society for Industrial and Applied Mathematics, 5(1), 32–38. Its opening, which is what has been
  read, states the problem ("An optimal assignment is one which makes the sum of the men's ratings for their assigned
  jobs a maximum") and that of the n! assignments "several may be optimal". The paper itself has not yet been read
  here. Credited in `ASSIGN-COST`, extended as above.
- Brooks, S. H. (1958). [A discussion of random methods for seeking maxima](https://doi.org/10.1287/opre.6.2.244).
  Operations Research, 6(2), 244–251. Random search with a stated number of trials. Credited in `ARM-RANDOM-SEARCH`.
- Sunaga, T. (1958). Theory of an interval algebra and its application to numerical analysis. RAAG Memoirs, 2,
  29–46; [reprinted in the Japan Journal of Industrial and Applied Mathematics, 26 (2009)](https://doi.org/10.1007/BF03186528).
  Credited in `NUM-INTERVAL`.
- Cohen, J. (1960). [A coefficient of agreement for nominal
  scales](https://doi.org/10.1177/001316446002000104). Educational and Psychological Measurement, 20(1), 37–46. The
  coefficient kappa: two coders' agreement beyond chance, the agreement expected by chance taken from each coder's own
  distribution of the categories. Credited in `STAT-COHEN-KAPPA`, extended: the coefficient alone, exact, with no
  standard error or test. Not yet checked against the published paper: credited from Artstein & Poesio's account of
  it (2008, §2.4).
- Land, A. H., & Doig, A. G. (1960). [An automatic method of solving discrete programming
  problems](https://www.jstor.org/stable/1910129). Econometrica, 28(3), 497–520. Credited in `BOUND-BRANCH-AND-BOUND`.
  [Cook (2012)](https://emis.univie.ac.at/journals/DMJDMV/vol-ismp/38_cook-bill.html), "Markowitz and Manne +
  Eastman + Land and Doig = Branch and Bound", Documenta Mathematica, Extra Volume: Optimization Stories, 227–238,
  shares the credit for branch and bound among Markowitz and Manne, Eastman, and Land and Doig.
- Fredkin, E. (1960). [Trie Memory](https://doi.org/10.1145/367390.367400). Communications of the ACM, 3(9),
  490–499. Words stored in registers, one for each beginning of a stored word, words that begin alike sharing them,
  each register with a cell for every character of the alphabet and one for the space that ends a word (p. 490); a
  word is read by following the path its characters designate from the portal register, and "If we find ourselves in
  due course back in register 1, we know that the word is a member of the stored set" (p. 491); writing begins by
  reading, and a character found is not written again (p. 491). Its Fig. 1 (p. 490) stores DAB, BAD, BADE, BE, BED,
  BEAD, CAB, CAD and A in seventeen registers, the portal register among them, which the crate's tests hold as a table
  of seventeen nodes. Credited in `SCAN-TRIE`, extended: the table is made once from all its names and is static,
  where trie memory is written and deleted one word at a time (pp. 491–493); a node holds only the children it has,
  in byte order, where a register holds a cell for every character; a name is marked at the node where it ends,
  where the end-of-word cell of its last register points back to the portal register (pp. 490–491); the names are
  numbered in byte order; and the table has canonical bytes and a digest. The paper says that "Many essential
  features of trie memory were mentioned by de la Briandais [1]" (p. 490), its reference 1 being "File searching
  using variable length keys", Proceedings, Western Joint Computer Conference, 1959, pp. 295–298 (p. 499), and that
  its own development was "described in memorandum form in January 1959 [2]", an informal memorandum of Bolt Beranek
  and Newman; neither has been read here. Its first page carries the editor's note "'Trie' is apparently derived
  from reTRIEval."
- Dantzig, G. B. (1963). [Linear Programming and Extensions](http://www.rand.org/pubs/reports/R366.html). RAND
  Corporation, R-366-PR. The simplex method in two phases (§5-2), and a program and its dual, either of which may be
  infeasible, and both (§6-3). Credited in `LP-SIMPLEX`.
  Its §6-4 gives the theorems of the alternative in homogeneous form: an inequality that holds wherever a system of
  inequalities holds is a non-negative combination of them (Theorem 6, p. 137), and a subset of a system is met
  strictly or else multipliers use one of that subset (Theorem 8, p. 139).
  Credited in `LP-STRICT` as the earliest record of either that has been read, extended: rows with right sides, each
  marked strict or not, decided by one linear program in exact rationals, the answer a point with its gap or
  multipliers that combine the rows to `0 ≤ a negative number` or to `0 < 0`, checked against the rows alone. The
  book attributes the first to Farkas (its reference "Farkas, 1902-1") and the second to Motzkin ("Motzkin's
  Transposition Theorem [1936-1]"); neither has yet been read here.
  Its §4-1 (pp. 71–72): a system of linear equations has no solution where a combination of its equations reads
  `0x1 + 0x2 + . . . + 0xn = d` with `d ≠ 0`, and elimination applied to such a system comes in due course to that
  equation. Credited in `WIDE-BAREISS` as the earliest record of that solver that has been read, extended: the
  elimination is free of fractions, each step dividing exactly by the pivot before, so every whole number held is a
  minor of the matrix, the algorithm that a history, Corless, Norman, Recio, Turkel and Watt, *Symbolic Mathematical
  Computation 1965–1975: The emergence of a discipline* (arXiv:2501.16457, read in part), says is widely known as
  Bareiss's, naming his report of 1966 and paper of 1968, which have not yet been read here; the rank, the two
  factors of the pivot rows and the reduced rows are a value checked against the matrix alone, the null space is
  read from it, and the determinant is the product of the diagonal of the upper factor, with the sign of the order of
  the pivot rows. Its worked numbers are tests: the inconsistent pair of p. 71 and the system (10) of p. 72, whose
  particular solution with `x3 = 0` is `(3, 1, 0)`. The book credits the process of elimination to Gauss (its
  reference "Gauss, 1826-1", p. 75), which has not yet been read here.
- Galler, B. A., & Fisher, M. J. (1964). [An Improved Equivalence
  Algorithm](https://doi.org/10.1145/364099.364331). Communications of the ACM, 7(5), 301–303. "Each equivalence class
  will be represented by a tree", each node "linked to the node just above it in the tree", the table "constructed in
  a single pass over the groups"; two trees combined by linking one root to the other, and a pair whose two roots are
  already the same recognised as redundant (pp. 302–303). Their example, the statement (2) of p. 301 with its groups
  of p. 302, gives two classes, which the crate's tests hold. Credited in `GRAPH-COMPONENTS`, extended: the smaller
  tree hung under the larger, where they link "the higher-numbered root (i.e. the root appearing later in the table)"
  to the lower-numbered; and the pairs that joined two trees kept, so that the witness's trees are made of edges of
  the graph, where theirs link a root to a root. The second author's name is printed "Fisher" on the paper and in its
  index record.
- Brzozowski, J. A. (1964). [Derivatives of Regular
  Expressions](https://doi.org/10.1145/321239.321249). Journal of the ACM, 11(4), 481–494. Regular expressions "which
  can have any number of logical connectives" (p. 481), `f(P, Q)` being one "where f is any Boolean function of P and
  Q" (Definition 2.1, p. 482); the derivative of a set of sequences `R` by a sequence `s`, `D_s R = {t | st ∈ R}`
  (Definition 3.1, p. 482); `δ(R)`, which is λ where `R` contains the empty sequence λ and φ where it does not
  (Definition 3.2, p. 482), with (3.1) to (3.3) for union, intersection and complement (p. 483); the derivative by
  one symbol, `D_a a = λ`, `D_a b = φ` for any other `b`, `D_a(P*) = (D_a P)P*`, `D_a(PQ) = (D_a P)Q + δ(P)D_a Q`
  and `D_a(f(P, Q)) = f(D_a P, D_a Q)` (Theorem 3.1, p. 483); a sequence `s` in `R` exactly when λ is in `D_s R`
  (Theorem 4.2, p. 483); and the state diagram, one internal state for each characteristic derivative, the
  derivatives found with the sequences in order of increasing length (§4, p. 484; §5, p. 486), two derivatives taken
  as one where they are similar, by `R + R = R`, `P + Q = Q + P` and `(P + Q) + R = P + (Q + R)` (Definition 5.2,
  pp. 487–488), of which there are finitely many (Theorem 5.2, p. 488), with the identities (5.1) to (5.3) (p. 488).
  Its worked examples are held by the crate's tests, its alphabet {0, 1} with every symbol from 2 a third letter and
  `I` every sequence: the two states of `(0 + 1)*1`, beside a third for the symbols from 2 (p. 486, Fig. 1(a));
  `D_1 R = R` for `R = (0 + 1)*(01)` (p. 488); the six states of `(I00I) & (I01)′`, in the order the paper introduces
  them, the output 1 only for `q_00` and `q_0011`, and `q_λ` and `q_01`, which it finds indistinguishable, kept apart
  as its similarity keeps them (pp. 488–489, Fig. 3); `R = (I111I)&(I01+11*)′`, "the set of all sequences having
  three consecutives 1's but not those ending in 01 or consisting of 1's only" (p. 482), against that description on
  every sequence of up to ten symbols; and `d_φ = 1, d_λ = 2 and d_a = 3` (p. 493). Credited in
  `PATTERN-DERIVATIVE`, extended: a symbol is any 32-bit number and a class a set of ranges, where the paper's
  symbols are the k values of one input (p. 481); a product, a union and an intersection take any number of parts,
  and with the complement they give every Boolean function, as "the connectives + and ′ form a complete set of
  connectives" (p. 483); a pattern is kept in one normal form with canonical bytes, which holds its similarity, its
  identities (5.1) to (5.3) and its `I + X = I` and `I & X = X` (p. 488), and, as it shows of similarity on p. 489,
  does not give the fewest states; the table has a column for each letter, a stretch of symbols that no class of the
  pattern tells apart; and the automaton is built under a stated budget of states and refused past it, so that it
  ends by that budget, not by Theorem 5.2. The crate adds whether each state can still accept, where a text can no
  longer be completed, the longest match at a position, leftmost-longest spans under a budget of steps, and a second
  matcher that fills tables from the operators' definitions, takes no derivative, must agree and checks every span.
  The paper says that the notion of a derivative of a set "(under different names) was introduced previously [10, 14,
  15], but was not applied to regular expressions" (p. 482), its references being Rabin and Scott (1959), Raney (1958)
  and Elgot and Rutledge (1961) (p. 494); none of them has been read here.
- Edmonds, Jack (1965). Maximum Matching and a Polyhedron With 0,1-Vertices. Journal of Research of the National
  Bureau of Standards, B. Mathematics and Mathematical Physics, 69B(1 and 2), 125–130. A matching in a graph is "a
  subset of edges in G such that no two meet the same node in G" (p. 125). Where each edge carries a weight, the
  linear program over the matchings has a dual: a price at every node and at every set of an odd number of nodes,
  none below 0, the prices of an edge's two nodes and of the odd sets that hold both together at least its weight
  ((5) to (7), p. 126); "W ≤ U for all admissible vectors" (p. 126), and a matching has the largest weight-sum "if
  and only if that weight-sum equals U for some" admissible prices (pp. 126–127). The optimum assignment problem is
  its "bipartite" case, for which "the algorithm becomes a variant of the Hungarian method" (p. 125). Credited in
  `ASSIGN-MATCHING` as the source that McConnell, Mehlhorn, Näher & Schweitzer (2011) name for the certificate of a
  largest matching, read on these pages, extended: a two-sided relation with every weight one, where prices of whole
  numbers with no odd set are a cover of the nodes and U is its size, so that W ≤ U is the bound a cover gives, a
  reading that is the library's; the cover returned is the one that holds every left node a smallest cover can hold,
  and a checker reads the relation and the answer alone. The case where all the positive weights are one, the paper
  says, "is treated in detail in [2] and [6]" (p. 125); neither has been read here.
- Moore, R. E. (1966). Interval Analysis. Prentice-Hall. Interval arithmetic, with outward rounding, for computing on
  a machine. Credited in `NUM-INTERVAL` and `BOUND-INTERVAL`.
- Lovins, J. B. (1968). [Development of a stemming
  algorithm](https://aclanthology.org/www.mt-archive.info/MT-1968-Lovins.pdf). Mechanical Translation and
  Computational Linguistics, 11(1–2), 22–31. The first stemmer for English published as an algorithm: a list of
  endings, each removed under a condition, the longest that applies first. Credited in `LEX-PORTER`.
- Minsky, M., & Papert, S. (1969). Perceptrons: An Introduction to Computational Geometry. MIT Press. XOR, which no
  single threshold unit computes. Credited in `BUILD-MCCULLOCH-PITTS`.
- Chow, C. K. (1970). [On optimum recognition error and reject tradeoff](https://doi.org/10.1109/TIT.1970.1054406).
  IEEE Transactions on Information Theory, IT-16(1), 41–46. The error, reject and acceptance rates, with correct
  recognition equal to one less error and reject (eqs. 7–8), and the trade-off between error and reject. Credited in
  `STAT-SELECTIVE` and `STAT-SELECTIVE-LEAN`.
- Tomizawa, N. (1971). [On some techniques useful for solution of transportation network problems](https://doi.org/10.1002/net.3230010206).
  Networks, 1(2), 173–194. Known here by its abstract: the stages that raise the potentials are changed "in such a
  way that negative-cost arcs are removed so that the Dijkstra's algorithm may be applied", as an improvement over
  "the existing algorithms of the 'primal-dual' type", which the abstract names by their numbers only, [3] and [5],
  and which have not been read; and the method "requires at most n3 additions and comparisons when applied to an
  n-by-n assignment problem". The paper itself has not yet been read here. Credited in `ASSIGN-COST` as one of the
  two earliest records of shortest paths over costs that prices keep from going negative that have been read.
- Edmonds, Jack, & Karp, Richard M. (1972). [Theoretical Improvements in Algorithmic Efficiency for Network Flow Problems](https://doi.org/10.1145/321694.321699).
  Journal of the ACM, 19(2), 248–264. Known here by its abstract: an algorithm for the minimum-cost flow problem "in
  which all shortest-path computations are performed on networks with all weights nonnegative". The paper itself has
  not yet been read here. Credited in `ASSIGN-COST`, as the entry above.
- Tarjan, R. (1972). [Depth-First Search and Linear Graph Algorithms](https://doi.org/10.1137/0201010). SIAM Journal
  on Computing, 1(2), 146–160. The strongly connected components of a directed graph found by one depth-first search
  (§4, pp. 155–158): "LOWLINK (v) is the smallest vertex which is in the same component as v and is reachable by
  traversing zero or more tree arcs followed by at most one frond or cross-link" (p. 156), a vertex is the root of a
  component if and only if its LOWLINK is itself (Lemma 12, p. 156), and "the points which have been reached during
  the search but which have not yet been placed in a component are stored on a stack" (p. 157), from which the
  procedure STRONGCONNECT takes each component whole at its root (p. 157), in "O(V, E) space and time" (Theorem 13,
  p. 157), correctly "on any directed graph" (Theorem 14, p. 158). Its Figure 3 (p. 158), a graph of eight vertices
  and twelve edges with its LOWLINK values, the roots of its components and its three components, is a test.
  Credited in `GRAPH-STRONG`, extended: the search runs with a stack of its own in place of recursion, nodes and edges
  taken in increasing order; the components are numbered in the reverse of the order the search completes them, so
  that every edge between two goes from a lower number to a higher; each is given with a tree out of its least node
  and a tree into it, by shortest paths inside it, and a cycle is named where the graph has one; and a checker reads
  the rows and the result alone. For earlier methods for the same problem it names Purdom and Munro by reference
  number, and sets its own apart from theirs (p. 155); neither has yet been read here. The same paper is cited below
  for the structure of the index.
- Majithia, J. C., & Levan, D. (1973). [A note on base-2 logarithm
  computations](https://doi.org/10.1109/PROC.1973.9318). Proceedings of the IEEE, 61(10), 1519–1520. Compares
  techniques then proposed for the binary logarithm with an iterative method of a fixed number of iterations.
  Credited in `NUM-LOG2-FIXED`, extended: each iteration squares a 62-bit fixed-point value and is truncated, so the
  result is never above the floor and at most one unit below it.
- Hopcroft, John E., & Karp, Richard M. (1973). [An n^{5/2} Algorithm for Maximum Matchings in Bipartite Graphs](https://doi.org/10.1137/0202019).
  SIAM Journal on Computing, 2(4), 225–231. "The present paper shows how to construct a maximum matching in a
  bipartite graph with n vertices and m edges in a number of computation steps proportional to (m + n)√n." That is
  its abstract, whole, which is what has been read; the paper itself has not yet been read here, so the method as
  built is derived in the design, its bound is not claimed, and none of the paper's own examples is a test. Credited
  in `ASSIGN-MATCHING`, extended: the answer carries a cover of its size and a checker.
- Wagner, R. A., & Fischer, M. J. (1974). [The String-to-String Correction
  Problem](https://doi.org/10.1145/321796.321811). Journal of the ACM, 21(1), 168–173. The edit distance from one
  string to another: the least cost of a sequence of changes, deletions and insertions of single characters, under
  "an arbitrary cost function which assigns to each edit operation a → b a nonnegative real number" (its §2, p. 169);
  traces, which keep what an edit sequence does and leave out the order (its §3, pp. 169–170), the distance being the
  least cost of a trace (Theorem 1, p. 171); the table D(i, j) as the least of three cases (Theorem 2, p. 171) from
  its first row and column (Theorem 3, p. 171), filled by Algorithm X in time O(|A| × |B|) (pp. 171–172); and
  Algorithm Y, which reads a least trace back from the table, trying a deletion first, then an insertion, and
  otherwise printing the pair (p. 172), in time O(|A| + |B|) (p. 173). Its §5 (p. 173) gives the longest common
  subsequence from the same table: an insertion or a deletion costs 1, and a change 0 between equal characters and 2
  between unequal ones, so a least trace costs |A| + |B| − 2ρ(A, B), ρ(A, B) being the length of the longest common
  subsequence, and the subsequence itself is read from such a trace, which Algorithm Y gives. Its one worked example
  is a trace drawn on p. 169 and split in two on p. 171; it prints no table of numbers. The crate's tests hold that
  trace, its split and the costs of the two parts, and Algorithms X and Y and the costs of its §5 written out as
  printed. Credited in `ALIGN-EDIT`, extended: every edit costs 1; tokens are compared whole; the distance is
  computed in two rows; and of several least scripts the one read back from the end of the table with a kept token
  before a substitution before a deletion before an insertion is given, where Algorithm Y tries a deletion first, so
  that one `a` against two is `insert 1, keep 1` here and `keep 1, insert 1` by Algorithm Y. Credited in
  `ALIGN-DIFF`, extended: the relation of its §5 is the paper's, and the crate adds a script of deletions and
  insertions only, read back in the same order with no substitution, and the common length computed directly. The
  operations are three of the four that Morgan (1970), Spelling correction in systems programs, Communications of the
  ACM, 13(2), 90–94, considers (p. 168); that paper has not been read here.
- Aho, A. V., & Corasick, M. J. (1975). [Efficient string matching: an aid to bibliographic
  search](https://doi.org/10.1145/360825.360855). Communications of the ACM, 18(6), 333–340. A pattern matching
  machine for a finite set of keywords, its behaviour "dictated by three functions: a goto function g, a failure
  function f, and an output function output" (p. 334), which reads a text once and gives every place a keyword ends,
  overlapping ones included (Algorithm 1, p. 334). The goto function is the tree of the keywords with a loop on the
  start state (Algorithm 2, p. 336); the failure and output functions are completed breadth first (Algorithm 3,
  p. 336), f(s) being the state of the longest proper suffix that is a prefix of some keyword (Lemma 1, p. 337) and
  output(s) the keywords that are suffixes of the string of s (Lemma 2, p. 337). Algorithm 1 makes fewer than 2n state
  transitions on a text of length n (Theorem 2, p. 337); with linked lists the output sets are merged in constant time
  (Theorem 4, p. 338); and Algorithm 4 makes a next-move function with no failure transitions (p. 339). Fig. 1 gives
  the three functions for he, she, his and hers and Fig. 2 the states on "ushers" (p. 334), and Fig. 3 the next-move
  function (p. 339); the crate's tests hold all three. Credited in `SCAN-AHO-CORASICK`, extended: Algorithm 1 is run
  with the failure function, and Algorithm 4 is not made; each output set is held as Theorem 4's linked list, a link
  from each node to the nearest proper suffix that is a name. The crate adds a boundary rule from a class of bytes
  handed in, an occurrence standing where neither neighbour is in the class, applied to the hits, with each output link
  under a class going to the nearest name that stands; the state carried across chunks; the budget of hits; and the
  checker, which reads the hits against the text and counts against a plain search. Its §7 (p. 339) tells of a search
  program in which a keyword may be required to be preceded or followed by a punctuation character, by a class of
  punctuation characters written into the keyword syntax. Algorithm 1 is "patterned after the Knuth-Morris-Pratt
  algorithm" and "can be viewed as an extension of the 'trie' search" of Knuth's Fundamental Algorithms (p. 335);
  neither has been read here.
- Bland, R. G. (1977). [New finite pivoting rules for the simplex method](https://doi.org/10.1287/moor.2.2.103).
  Mathematics of Operations Research, 2(2), 103–107. Rule I: the entering variable is the first whose reduced cost is
  negative, and among the rows tied for leaving, the one whose basic variable has the least index; under it the
  simplex method cannot cycle. Credited in `LP-SIMPLEX`.
- DeMillo, R. A., Lipton, R. J., & Sayward, F. G. (1978). [Hints on test data selection: Help for the practicing
  programmer](https://doi.org/10.1109/c-m.1978.218136). Computer, 11(4), 34–41. Program mutation: test data is
  judged by whether it tells a program apart from mutants that "differ from P only in the occurrence of simple
  errors"; a mutant it does not tell apart is live, because the data is not sensitive enough to its error or because
  the mutant is equivalent to the program (p. 36). The paper presents the system as its authors' groups' and
  points for it to Budd, DeMillo, Lipton & Sayward (1978), which has not yet been read here. Credited in
  `LEDGER-EXPOSURE`, extended: the two routes and the arguments where they differ are given, not made by mutation,
  and nothing is run; the calls are counted against each such argument, and a set that meets none is blind there.
- van Rijsbergen, C. J. (1979). [Information Retrieval](http://www.dcs.gla.ac.uk/Keith/Chapter.7/Ch.7.html) (2nd
  ed.). London: Butterworths. Chapter 7, Evaluation. Recall is "the proportion of relevant material actually
  retrieved in answer to a search request" and precision "the proportion of retrieved material that is actually
  relevant" (pp. 112–113). The effectiveness measure is E = 1 − 1/(α(1/P) + (1 − α)(1/R)), its weight α set by how
  much more a user values recall than precision, and at α = 1/2 it is |A Δ B| / (|A| + |B|), "a normalised symmetric
  difference between sets A and B", the relevant and the retrieved, which "corresponds to a user who attaches equal
  importance to precision and recall" (p. 134). Credited in `SCORE-CONFUSION`, extended: F1 is one less E at equal
  weight, taken from the three counts of a class, exact, and none where its denominator is 0; no weight other than
  equal is given. Van Rijsbergen gives recall and precision as two of six quantities Cleverdon listed in 1966, a list
  which has not yet been read here.
- Balinski, M. L., & Young, H. P. (1980). The Webster method of apportionment. Proceedings of the National Academy of
  Sciences of the USA, 77(1), 1–4. A divisor method as the method whose rank is `p/d(a)` for a divisor criterion
  `d`, fair where the largest rank of a seat sought is no more than the smallest of a seat held, with the convention
  that `p > q` implies `p/0 > q/0`; and five such methods by their divisors, `a` for John Quincy Adams,
  `2a(a + 1)/(2a + 1)` for James Dean, `√(a(a + 1))` for the "equal proportions" method of E. V. Huntington,
  `a + 1/2` for Daniel Webster and `a + 1` for Thomas Jefferson, credited "in terms of earliest discovery"; the
  texts they cite for Adams and Dean have not been read here. Credited in `PICK-APPORTION`, extended: the seats are
  given and every fair answer is kept, a tie given whole, with a checker; their populations are all above 0, and a
  claim of 0 is the crate's, at 0 under every divisor.
- Porter, M. F. (1980). [An algorithm for suffix stripping](https://doi.org/10.1108/eb046814). Program, 14(3),
  130–137. Suffix rules in steps, each written `(condition) S1 -> S2` over the measure m of the stem, the longest
  matching suffix tried in each step. Credited in `LEX-PORTER`, extended: the rules, their alphabet and the shortest
  word stemmed are a value the caller hands in, in Porter's notation, and his English rules are one such value.
- Misra, J., & Gries, D. (1982). [Finding repeated elements](https://doi.org/10.1016/0167-6423(82)90012-0). Science
  of Computer Programming, 2(2), 143–152. The k-reduced bag of algorithm (3): k distinct elements are deleted
  together whenever there are k, so that at most k − 1 remain. Theorem 1 shows that a value occurring more than N ÷ k
  times in a bag of N items is still among them. Credited in `TABLE-KEEP`, whose k commonest are their algorithm
  with k + 1 for their k, and in `TALLY-HEAVY`, the same summary over the tokens of a text.
- Rumelhart, D. E., Hinton, G. E., & Williams, R. J. (1986). Learning internal representations by error propagation.
  In D. E. Rumelhart & J. L. McClelland (Eds.), Parallel Distributed Processing, Vol. 1 (pp. 318–362). MIT Press.
  Reports the staircase solution for parity (pp. 334–335), as one found by learning. Credited in `BUILD-PARITY`.
- Quinlan, J. R. (1986). [Induction of decision trees](https://doi.org/10.1007/BF00116251). Machine Learning, 1(1),
  81–106. ID3's choice of an attribute by the information it gains, gain(A) = I(p, n) − E(A), for two classes (§4),
  its worked example on Table 1 (gains 0.246, 0.029, 0.151 and 0.048 bits), and the split information IV(A) (§7).
  Credited in `STAT-INFORMATION-GAIN`, extended: any number of classes, the gain held exactly as a sum of k·log₂k
  terms, so two gains compare exactly and a tie is given whole.
- Guigues, J. L., & Duquenne, V. (1986). [Familles minimales d'implications informatives résultant d'un tableau de
  données binaires](http://www.numdam.org/item?id=MSH_1986__95__5_0). Mathématiques et sciences humaines, 95, 5–18;
  read in the copy Numdam digitised. From a table of subjects and traits, which it calls a "contexte" "après
  Wille(1982)" (p. 5), it seeks the minimal subfamilies of the implications of the table, those "résumant le contexte
  sans perte d'information" (p. 6, summing up the table without loss of information), and finds that "toutes ces
  sous-familles ont même cardinal et sont indexées par un sous-ensemble de noeuds que nous appelons les noeuds
  minimaux" (p. 6: all these subfamilies have the same number of members and are indexed by a subset of nodes, which
  it calls the minimal nodes). Its theorem (p. 16): every minimal subfamily that entails the whole family "est de la
  forme" A → A'' for A in "un système de représentants des classes d'équivalences des noeuds minimaux", and "Le
  cardinal" of such a family "est égal au cardinal de No", the set of minimal nodes. Its worked table of six subjects
  and five traits, with its ten concepts (p. 8, Fig. 1), and its six minimal nodes, e, ad, bc, bd, cd and bcde, with
  "6 implications informatives" (p. 16) are a test of `CONCEPT-IMPLICATIONS`, whose premises on that table are those
  six nodes. Credited in `CONCEPT-IMPLICATIONS` for the minimal family and its size, extended: each premise is the
  pseudo-closed set itself, as Borchmann (2012) defines it, and each rule gives only what its premise does not already
  hold; the work is cut by a stated budget and a stated count of rules; and a checker proves from the table and the
  whole listing of its closed sets that the list is the canonical base. Its pp. 12 to 14 define the minimal nodes, by a
  pre-saturation (4), a saturation (10), a node of non-redundancy (12) and a minimal node (14); taken with every
  implication of the table they are exactly the pseudo-closed sets on its own table and on every table of up to four
  objects and four attributes, which the tests check, and each node lies in its own class (p. 14), so on those tables
  the base is its minimal family with the nodes as the representatives. That its minimal nodes are the pseudo-closed
  sets of every table is not claimed here: the pages read do not prove it. For programs that find such families it
  names Duquenne (1984) and Ganter (1984, "Two basic algorithms in concept analysis", THD Preprint 831, Darmstadt);
  neither has been read here.
- Rivest, R. L. (1987). [Learning decision lists](https://doi.org/10.1007/BF00058680). Machine Learning, 2(3),
  229–246. The decision list, the form of a rule list and of a reading. Credited in `BUILD-DECISION-LIST` and
  `READ-DECISION-LIST`, named after the method.
- Church, K. W., & Hanks, P. (1990). [Word Association Norms, Mutual Information, and
  Lexicography](https://aclanthology.org/J90-1003/). Computational Linguistics, 16(1), 22–29. The association ratio,
  a measure of how strongly one word is tied to another, estimated from a corpus by three counts (§4): f(x) and f(y),
  the observations of each word, and f(x, y), "the number of times that x is followed by y in a window of w words",
  each normalised by N, the size of the corpus. The pair is ordered, x before y, and the window is set to five words
  (p. 24). Its sentence of twelve words (p. 24), where f(prohibited) = 1 and f(prohibited, from) = 2, shows that a
  pair's count may pass a word's. Credited in `TALLY-PAIRS`, extended: the three counts alone, as exact whole
  numbers, with no ratio and no estimate; a reach of w − 1 places for their window of w words; a cut that no pair
  crosses; and the counts as a fold that merges, so that a text cut anywhere and merged gives the counts of the
  whole. Credited in `TALLY-ASSOCIATION`, extended: their association ratio, log₂ of P(x, y) / (P(x) P(y)), each
  probability a count over the size of the corpus and the joint count that of x followed by y in a window of w words
  (§4), with their adjustment for the window, f(x, y) divided by w − 1 (p. 24); here the ratio is held as its counts,
  the order of two associations, by the ratio over the reach, and a threshold in whole bits on the ratio are decided
  exactly, and the logarithm is given as two fractions with the value between them. The paper takes its measure from
  the mutual information of Fano (1961), which has not been read here.
- Hecht-Nielsen, R. (1990). On the algebraic structure of feedforward network weight spaces. In Advanced Neural
  Computers (pp. 129–135). Elsevier. Credited in `SYM-PERMUTE`.
- LeCun, Y., Boser, B., Denker, J. S., Henderson, D., Howard, R. E., Hubbard, W., & Jackel, L. D. (1990).
  [Handwritten digit recognition with a back-propagation
  network](https://proceedings.neurips.cc/paper/1989/hash/53c3bce66e43be4f209556518c2fcb54-Abstract.html). In
  D. Touretzky (Ed.), Advances in Neural Information Processing Systems 2 (pp. 396–404). Morgan Kaufmann. Rejects
  unless the two most active outputs differ by more than a threshold, one of three conditions (p. 402). Credited in
  `NET-REJECT-OPTION`, in `STAT-SELECTIVE-LEAN`, whose lean is the most active output such a test turns down, and in
  `PICK-DECIDE`, which makes that test over any exact scores and names the options it leaves within the threshold.
- Fowler, G., Noll, L. C., & Vo, P. (1991). [The FNV hash](http://www.isthe.com/chongo/tech/comp/fnv/index.html).
  Glenn Fowler and Phong Vo sent the idea as reviewer comments to the IEEE POSIX P1003.2 committee in 1991, and
  Landon Curt Noll improved it. FNV-1a names a stream, and hashes a token to its slot and sign.
  Credited in `SEED-STREAMS` and `LEX-HASHING`.
- Goldberg, D. (1991). [What every computer scientist should know about floating-point
  arithmetic](https://docs.oracle.com/cd/E19957-01/806-3568/ncg_goldberg.html). Published "in the March, 1991 issue of
  Computing Surveys", as the note of its edited reprint says; read in that reprint, appendix D of Oracle's Numerical
  Computation Guide, "reprinted by permission". The error of a floating-point number in units in the last place: "if
  the floating-point number d.d...d × β^e is used to represent z, then it is in error by |d.d...d − (z/β^e)| β^(p−1)
  units in the last place", ulps being his shorthand for them (the section "Relative Error and Ulps"); and, of two
  schools of rounding a halfway case, the one that rounds the digits 5 to 9 up, "how rounding works on Digital
  Equipment Corporation's VAX computers" (the section "Exactly Rounded Operations"). Credited in `WIDE-ULPS`,
  extended: the error of a double is signed, the claim less the value, an exact fraction, given as it is or in units
  of the claim's own last place or of the last place of the value's binade, and checked by a checker of its own.
  Credited also in `WIDE-FLOAT` and `WIDE-ROUND` for the tie rounded away from zero, in either sign, a choice of the
  caller beside the tie to the even one, which stays the default. For his own use of round to even he gives the reason
  of Reiser and Knuth (1975), which has not been read here.
- Haber, S., & Stornetta, W. S. (1991). [How to time-stamp a digital document](https://doi.org/10.1007/BF00196791).
  Journal of Cryptology, 3(2), 99–111. Records linked by hashes. Credited in `LEDGER-HASH-CHAIN`.
- Boute, R. T. (1992). The Euclidean definition of the functions div and mod. ACM Transactions on Programming
  Languages and Systems, 14(2), 127–144. A quotient D div d and a remainder D mod d are to meet three conditions,
  "D div d ∈ ℤ", "D = d · (D div d) + D mod d" and "|D mod d| < |d|" (p. 129). He summarises four definitions that
  fix the quotient, each with "r = D − d · q": "q = ⌊D/d⌋ (F-definition)", "q = trunc (D/d) (T-definition)",
  "q = ⌈D/d⌉", and "D/d rounded to nearest integer (if D/d is equally distant to two integers, the even one is
  chosen)" (p. 131); and he proposes the Euclidean definition, from Euclid's theorem, "0 ≤ r < |d|" (pp. 132 and
  133). Credited in `WIDE-ROUND`, extended: the four are the four directions of `WIDE-FLOAT`'s `Rounding`, the tie to
  the even one the default; they are applied to a fraction p/q as the quotient of p by q, and to a decimal place as
  the whole number of v·10^d over 10^d; the Euclidean division of `WIDE-INTEGER` stays the default division; every
  value carries a budget of limbs; and a whole number, a decimal place and a quotient with its remainder are each
  checked by checkers written apart, by the order of fractions and the side of the remainder. It is the record read,
  not the origin: he gives the four as those that Common Lisp provides, citing Steele's Common LISP: The Language
  (1984), and the F-definition as Knuth's, citing the first volume of The Art of Computer Programming, second
  edition (1972) (pp. 131 and 144); neither has been read here.
- Sussmann, H. J. (1992). [Uniqueness of the weights for minimal feedforward nets with a given input-output
  map](https://doi.org/10.1016/S0893-6080(05)80037-1). Neural Networks, 5(4), 589–593. Credited in `SYM-SIGN-FLIP`.
- Chen, A. M., Lu, H., & Hecht-Nielsen, R. (1993). [On the geometry of feedforward neural network error
  surfaces](https://doi.org/10.1162/neco.1993.5.6.910). Neural Computation, 5(6), 910–927. Permutations and sign flips
  as a group, and minimal search sets. Credited in `SYM-PERMUTE`, `SYM-SIGN-FLIP` and `SYM-CANONICAL`.
- Dunning, T. (1993). [Accurate Methods for the Statistics of Surprise and
  Coincidence](https://aclanthology.org/J93-1003/). Computational Linguistics, 19(1), 61–74. Tests that assume a
  normal distribution fail on rare events, which most of a text is; a likelihood ratio does not. For two binomials,
  `k1` of `n1` and `k2` of `n2`, it is −2 log λ = 2[log L(p1, k1, n1) + log L(p2, k2, n2) − log L(p, k1, n1) −
  log L(p, k2, n2)], with L(p, k, n) = p^k (1 − p)^(n − k), p1 and p2 the two proportions and p the pooled one
  (§5.3), and he applies it to the bigrams of a text, a table of four counts read as two binomials (§6.1). Credited
  in `LEX-DUNNING`, extended: the ratio as an interval of doubles that holds the real value, the same on every
  platform; which proportion is the larger, given exactly, since the ratio is as large either way; and a threshold
  read only where the interval clears it. All 56 rows of his Table 2 come out as printed, to its two places, by rows
  and by columns.
- Harman, D. (1994). [Overview of the Second Text REtrieval Conference
  (TREC-2)](https://www-nlpir.nist.gov/projects/irlib/pubs/sp500215/sp500215_text/01_007.txt). In D. K. Harman (Ed.),
  The Second Text REtrieval Conference (TREC-2), NIST Special Publication 500-215. Its two single-value measures
  (§4.2): the non-interpolated average precision, the precision after each relevant document retrieved averaged over
  the relevant documents retrieved, and the precision after 100 documents. Credited in `RANK-PRECISION-AT-K` and
  `RANK-AVERAGE-PRECISION` as the earliest record of either that has been read; it names no earlier source for them,
  and none has been found.
- Hyndman, R. J., & Fan, Y. (1996). Sample Quantiles in Statistical Packages. The American Statistician, 50(4),
  361–365. A sample quantile as (1 − γ)·X_(j) + γ·X_(j+1) where (j − m)/n ≤ p < (j − m + 1)/n, for some m and
  0 ≤ γ ≤ 1: "The value of γ is a function of j = ⌊pn + m⌋ and g = pn + m − j" (p. 361); Definitions 1 to 3 with
  their γ (p. 362), and Definitions 4 to 9 with their m (pp. 363–364, Table 3); the six properties of Table 1
  (p. 361), among them P6, the sample median at p = 1/2, and the definitions that keep each (Tables 2 and 3).
  Credited in `SAMPLE-QUANTILE`, extended: exact fractions with no tolerance; an index below 1 taken as the first
  value and one above n as the last, an end rule that is the library's own, since the paper states the form only
  where (j − m)/n ≤ p < (j − m + 1)/n; no default rule; and the two order statistics, their places and the weight
  returned with the value and checked by counting.
- Broder, A. Z., Glassman, S. C., Manasse, M. S., & Zweig, G. (1997). [Syntactic Clustering of the
  Web](https://doi.org/10.1016/S0169-7552(97)00031-7). Computer Networks and ISDN Systems, 29(8–13), 1157–1166. A
  document as its w-shingling, "the set of all unique shingles of size w contained in D", a shingle being "a
  contiguous subsequence contained in D"; the resemblance of two documents, the size of the intersection of their
  shinglings over the size of their union, and the containment of one in the other, the size of the intersection over
  the size of the first's shingling (section "Defining similarity of documents"). Read as the paper's page in the
  proceedings of the conference it was given at. Credited in `ALIGN-RESEMBLANCE` as the earliest record of the two
  measures that has been read, extended: the windows are counted exactly from the whole of both sequences by comparing
  whole tokens, with no sketch, no fingerprint and no sample; the tokens are the caller's; a ratio over no window is
  refused. It names no source for the two measures: it relates its approach to Heintze's sampling, "though there are
  many differences in detail and in the precise definition of the measures used", and puts the analysis in "a separate
  paper, in preparation". Broder's "On the resemblance and containment of documents", of the same year, is known here
  only by its index records and their abstract, which names the two measures and states no formula, so which of the
  two came first is not said. Its example, the 4-shingling of (a, rose, is, a, rose, is, a, rose), is a test. A later
  account, Schleimer, Wilkerson and Aiken's "Winnowing: local algorithms for document fingerprinting" (2003), read in
  full, says that "Broder [5] classifies these two different approaches to fingerprinting as being able to detect only
  resemblance between documents or also being able to detect containment between documents" (its third page), its [5]
  being Broder's paper of that title, and states no formula for either; nothing of its own method is built, and it is
  not credited.
- Hearst, M. A. (1997). [TextTiling: Segmenting Text into Multi-paragraph Subtopic
  Passages](https://aclanthology.org/J97-1003/). Computational Linguistics, 23(1), 33–64. Block comparison of
  token-sequences by the cosine of term counts, depth scores of the valleys by climbing to the peaks on each side,
  average smoothing, and the cutoffs s̄ − σ and s̄ − σ/2. Credited in `LEX-TEXTTILING` and `LEX-TEXTTILING-DEPTH`, each
  extended: the cosine is exact in fixed point, and the cutoff is decided by comparing squares or given as a fixed
  depth, on any exact gap scores.
- Page, L., Brin, S., Motwani, R., & Winograd, T. (1998). The PageRank Citation Ranking: Bringing Order to the Web.
  Manuscript in progress. The draft read here is dated 29 January 1998 and prints no authors; they are named as Brin &
  Page (1998) cite it, their reference [7]. The rank of a page as where a walk goes that follows a link or turns to a
  source of rank E (Definition 1), computed by iterating from E (§2.6), and E a single page for a personalised
  PageRank (§6). Credited in `GRAPH-PROPAGATE`, extended: a fixed number of steps in integers at 2^62, every floor
  counted, so each value is enclosed exactly. Credited in `RANK-PAGERANK`, extended: an edge's share is its weight over
  its row's total, a row of no weight passes nothing on, and the order of the top k is proved or given as groups.
- Brin, S., & Page, L. (1998). [The anatomy of a large-scale hypertextual Web search
  engine](https://doi.org/10.1016/S0169-7552(98)00110-X). Computer Networks and ISDN Systems, 30(1–7), 107–117.
  PageRank with the damping factor d ("We usually set d to 0.85", §2.1.1), and the variation that adds it to a single
  page or a group of pages, for personalisation (§2.1.2). Credited in `RANK-PAGERANK`.
- Knuth, D. E. (1998). The Art of Computer Programming, Volume 2: Seminumerical Algorithms, third edition.
  Addison-Wesley. Algorithm D of §4.3.1, the division of one number of several digits by another, whose step D3
  lowers each estimated digit of the quotient against the divisor's second digit before the product is subtracted.
  Credited in `WIDE-INTEGER` for that step, which Brent & Zimmermann (2010), the book read for the rest of the
  division, leave as their Exercise 1.20; they cite this volume for the bound on the add-back. Extended: each
  lowering is counted, and the digit size is a parameter, so the step is run on every dividend and divisor of a few
  digits in a small base. The book has not yet been read here, so this credit is not yet checked against it.
- Hoffman, P., & Yergeau, F. (2000). [UTF-16, an encoding of ISO 10646](https://www.rfc-editor.org/rfc/rfc2781).
  RFC 2781. A character number below 0x10000 is one 16-bit unit, and one from 0x10000 to 0x10FFFF is two (§2.1).
  Credited in `SPAN-UNITS`, together with the entry for RFC 3629 below. It is the record read, not the origin of the
  encoding: it says "UTF-16 is described in the Unicode Standard, version 3.0" and "The definitive reference is Annex Q
  of ISO/IEC 10646-1", and neither has been read here.
- Järvelin, K., & Kekäläinen, J. (2000). [IR evaluation methods for retrieving highly relevant
  documents](https://doi.org/10.1145/345508.345545). Proceedings of the 23rd Annual International ACM SIGIR
  Conference, 41–48, read in its reprint in ACM SIGIR Forum 51(2), 2017, which keeps the original pages. Cumulated
  gain and discounted cumulated gain, with a logarithm of base b, and their worked example. Credited in `RANK-DCG`,
  whose discount at a base above 2 is their 2002 paper's.
- Brown, L. D., Cai, T. T., & DasGupta, A. (2001). Interval Estimation for a Binomial Proportion. Statistical
  Science, 16(2), 101–133. The Clopper–Pearson interval, "the inversion of the equal-tail binomial test": its ends
  are "the solutions in p to the equations" P_p(X ≥ x) = α/2 and P_p(X ≤ x) = α/2, and it "guarantees that the
  actual coverage probability is always equal to or above the nominal confidence level" (§4.2.1, p. 113). Credited
  in `SAMPLE-PROPORTION` as the earliest record of these limits that has been read, extended: each limit is enclosed
  between two neighbours of a grid by comparisons of whole numbers and never rounded, a stated share is decided
  against the lower limit exactly, and an enclosure is checked by the other side of the sum. It is a later account
  and not the origin: it names Clopper, C. J., & Pearson, E. S. (1934), The use of confidence or fiducial limits
  illustrated in the case of the binomial, Biometrika, 26, 404–413, as the source, which has not yet been read here.
- Pevzner, L., & Hearst, M. A. (2002). [A Critique and Improvement of an Evaluation Metric for Text
  Segmentation](https://aclanthology.org/J02-1002/). Computational Linguistics, 28(1), 19–36. Pk as it is computed:
  a probe of k units moved along the text, a penalty where the hypothesis and the reference disagree on whether its two
  ends lie in one segment, and the count over the probes (2002, §1.2); and their WindowDiff, a penalty where the two
  differ in the number of boundaries the probe covers (2002, §3). Credited in `STAT-WINDOWDIFF`, extended: exact, with k
  the caller's. Credited in `STAT-PK` as the earliest record of Pk as computed here that has been read. They attribute
  Pk to Beeferman, Berger & Lafferty (1999), Statistical Models for Text Segmentation, Machine Learning, 34, 177–210,
  which has not yet been read here, and the metric to the same authors' [1997
  paper](https://aclanthology.org/W97-0304/), Text Segmentation Using Exponential Models, Proceedings of EMNLP 1997,
  35–46, which has been read: it defines P_μ, a probability of agreement over a distribution of distances, of which Pk
  is the error at the one distance k.
- Haveliwala, T. H. (2002). [Topic-Sensitive PageRank](https://doi.org/10.1145/511446.511513). Proceedings of the
  11th International Conference on World Wide Web, 517–526. Personalised PageRank in the form computed here, its
  equation 5, with α = 1 − d and the personalisation vector p = v. Credited in `GRAPH-PROPAGATE` and `RANK-PAGERANK`.
- Järvelin, K., & Kekäläinen, J. (2002). [Cumulated gain-based evaluation of IR
  techniques](https://doi.org/10.1145/582415.582418). ACM Transactions on Information Systems, 20(4), 422–446. DCG with
  the ranks below the base undiscounted (§2.2), the ideal vector, the recall base sorted by gain (eq. 4), and the
  normalized vectors, each over the ideal's component by component (§2.3, eq. 5). Credited in `RANK-DCG` and
  `RANK-NDCG`, extended: the cumulated gains exact, and the discounted ones enclosed in intervals of doubles.
- Yergeau, F. (2003). [UTF-8, a transformation format of ISO 10646](https://www.rfc-editor.org/rfc/rfc3629).
  RFC 3629, STD 63. A character number is one to four bytes, and the first byte says how many (§3, the table of
  the definition). Credited in `SPAN-UNITS`, extended: nothing is encoded or decoded; an offset is converted among
  bytes, scalar values and UTF-16 units from the first byte of each character alone, the counts kept at a sparse
  set of marks, and an offset inside a character is refused with the two boundaries beside it. The examples of
  its §7 and of RFC 2781's §5 are tests. This is the record read, not the origin: it says that "UTF-8 was devised in
  September 1992 by Ken Thompson, guided by design criteria specified by Rob Pike", and that "UTF-8 is defined by
  the Unicode Standard"; neither their text nor the Standard has been read here.
- NIST (2007). [Common Evaluation Measures](https://trec.nist.gov/pubs/trec16/appendices/measures.pdf). An appendix of
  The Sixteenth Text REtrieval Conference (TREC 2007), on the measures trec_eval reports. The file names no author and
  carries no date; the year rests on the address it is published at. Average precision over all the relevant
  documents, one never retrieved counting precision 0, with its worked example (93/112 exactly), and precision at
  document cut-offs. Credited in `RANK-AVERAGE-PRECISION`, for the form over all the relevant documents, and in
  `RANK-PRECISION-AT-K`.
- Artstein, R., & Poesio, M. (2008). [Inter-coder agreement for computational
  linguistics](https://doi.org/10.1162/coli.07-034-R2). Computational Linguistics, 34(4), 555–596. The account of
  Cohen's kappa and Scott's pi that their two credits rest on (§2.4), and its worked example (§2.7, Tables 4 and 5),
  which the crate, Python and JavaScript give exactly: kappa 121/151 and pi 2393/2993. Credited in `STAT-COHEN-KAPPA`
  and `STAT-SCOTT-PI`. Its §2.5.1 (pp. 562–564) gives the agreement of more than two coders it calls multi-π: the
  share of agreeing pairs of judgements, item by item, against the chance of one distribution for all coders.
  Credited in `STAT-FLEISS` as the earliest record of it that has been read, extended: the coefficient alone, exact,
  a fold over the count of each category, with a checker; every item judged by the same number of coders. The account
  names Fleiss (1971) as the source ("A generalization of Scott's π is proposed in Fleiss (1971)"); that paper has
  not yet been read here.
- Robertson, S., & Zaragoza, H. (2009). [The Probabilistic Relevance Framework: BM25 and
  Beyond](https://doi.org/10.1561/1500000019). Foundations and Trends in Information Retrieval, 3(4), 333–389. BM25:
  the weight with no relevance information (eq. 3.3) and the saturated, length-normalised term frequency (eq. 3.12–3.15),
  summed over the query's terms. Credited in `RANK-BM25`, extended: the logarithm is in base 2 and each term's weight
  floored at 2^f, so a score lies within 3 units a query term below the real one; the collection is a fold.
  Credited in `RANK-MATCH`, extended: each term's part of the score is floored at 0, so that a term found in half the
  collection or more adds nothing, where eq. 3.3 as printed turns below zero; the best match is given as one tie group
  or as nothing, with a lead proved for the real scores, the sum each term carried, and a checker. The floor is taken
  from no source read here; the proof and the checker are the crate's own.
- McCallum, A., & Nigam, K. (1998). [A Comparison of Event Models for Naive Bayes Text
  Classification](https://www.cs.tufts.edu/~nr/cs257/archive/andrew-mccallum/event-models.pdf). AAAI-98 Workshop on
  Learning for Text Categorization, 41–48. The multinomial event model: the class prior (eq. 4), the word estimate
  with the Laplacean prior (eq. 6), and the class of the largest posterior (eq. 7). Credited in `DATA-NAIVE-BAYES`,
  extended: labelled documents only, the logarithm in base 2 in fixed point, so a lead of 2(1 + n) decides the real
  posterior, and the model compiled into a one-layer network; the counts are a fold.
- Collins, M. (2002). [Discriminative Training Methods for Hidden Markov Models: Theory and Experiments with
  Perceptron Algorithms](https://aclanthology.org/W02-1001/). Proceedings of EMNLP 2002, 1–8. The perceptron of its
  Figure 2, the mistake bound of its Theorem 1 and the averaged parameters of its section 2.5. Credited in
  `REPAIR-PERCEPTRON`, extended: one feature block a class with a bias, a tie to the lowest class, and any one-layer
  network as the start, so the mistakes are an edit; the averaged parameters are an exact mean.
- Littlestone, N. (1988). [Learning Quickly When Irrelevant Attributes Abound: A New Linear-threshold
  Algorithm](https://doi.org/10.1007/BF00116827). Machine Learning, 2, 285–318. WINNOW1 and WINNOW2 and their mistake
  bounds (Theorems 7 and 9). Credited in `REPAIR-WINNOW`, extended: a sum equal to θ chooses 0, the weights are exact,
  and the learner is given as a two-output network.
- Fisher, R. A. (1925). [Statistical Methods for Research
  Workers](http://psychclassics.yorku.ca/Fisher/Methods/chap7.htm). Oliver and Boyd. §42, the analysis of variance
  into more than two portions, and its Example 40, Shaw's frequency of rain at Richmond by hour and month (Tables 44
  and 45). Credited in `STAT-TWO-WAY-ANOVA`, extended: every sum of squares and ratio exact, with no `z` and no
  significance level; the table is a fold. His Table 44 is a test value in `tests/stat-fisher-1925-table-44.txt`.
- Phipson, B., & Smyth, G. K. (2010). [Permutation P-values Should Never Be Zero: Calculating Exact P-values When
  Permutations Are Randomly Drawn](https://doi.org/10.2202/1544-6115.1585). Statistical Applications in Genetics and
  Molecular Biology, 9(1), Article 39 ([arXiv:1603.05766](https://arxiv.org/abs/1603.05766)). The p-value
  (b + 1)/(m + 1), exact over every permutation and valid when they are drawn with replacement. Credited in
  `STAT-PERMUTATION-TEST`, extended: arrangements within blocks, each drawn one dealt from a seed on its own. Also
  credited in `STAT-PERMUTATION-BLOCK`, extended: the statistic a weighted sum declared as data and computed at every
  arrangement, the answer a value with its key that a checker rebuilds; two groups of five give the paper's 252 (its
  p. 9). The paper says the idea "was first described by Fisher (1935)"; that book has not yet been read here.
- Rüger, S. M., & Ossen, A. (1997). [The metric structure of weight space](https://doi.org/10.1023/A:1009657318698).
  Neural Processing Letters, 5(2). Representatives in a fundamental domain. Credited in `SYM-CANONICAL`.
- Wang, S., & Sun, X. (2005). [Generalization of hinging hyperplanes](https://doi.org/10.1109/TIT.2005.859246). IEEE
  Transactions on Information Theory, 51(12), 4425–4431. Every continuous piecewise-linear function as nested maxima.
  Credited in `BUILD-PIECEWISE`.
- Smith, J. E., & Winkler, R. L. (2006). [The optimizer's curse: Skepticism and postdecision surprise in decision
  analysis](https://doi.org/10.1287/mnsc.1050.0451). Management Science, 52(3), 311–322. The best-looking of several
  equally good options looks better than it is. Credited in `STAT-OPTIMIZERS-CURSE`, named after the effect.
- Kiss, T., & Strunk, J. (2006). [Unsupervised Multilingual Sentence Boundary
  Detection](https://aclanthology.org/J06-4003/). Computational Linguistics, 32(4), 485–525. Punkt. Its first stage
  decides which word types are abbreviations from a text's own counts: a log-likelihood ratio of "a full stop follows
  the type as often as it follows any token" against "it follows it with probability 0.99" (§2.1, eq. 3 to 5),
  scaled by e^(−length), by the internal full stops plus 1, and by length^(−c) for the c tokens without a full stop
  (§3, eq. 8 to 11), an abbreviation where the product is at least 0.3 (eq. 12); and a list delivered is added to the
  one learnt (§6.4.4). Credited in `LEX-PUNKT`, extended: the counts and the probabilities exact, the ratio and the
  score enclosed, the same on every platform, and a type whose enclosure holds the threshold given as undecided. The
  paper takes corpora already cut into tokens, so the rule that cuts a text into them is the crate's own reading. Two
  rows of their Table 2 differ from their equations, which the crate follows: `1990s` prints 0.26 where its counts
  give 0.03, and `mo`, printed 0.30 and set above the table's line, comes to 0.2989, below it. The two hypotheses
  compared are theirs; the likelihood ratio they revise is Dunning's (1993), credited above. Their second stage
  decides each full stop from the token after it (§4): an orthographic heuristic over how a type is written in the
  text (§4.1.1, Table 3, Figure 3); a collocation heuristic and a list of frequent sentence starters, both by
  Dunning's ratio unrevised for a pair of words, from the counts C(w1), C(w2), C(w1, w2) and N, with a condition of
  their own added (§2.2, eq. 7), that the second word must follow the first more often than it follows any token, and
  with the thresholds 7.88 and 30 (§4.1.2, §4.1.3); and the rules that apply the three to abbreviations, ellipses,
  possible initials and possible ordinal numbers (§4.2, §4.3, Figure 1). Credited in `LEX-PUNKT-TOKEN`, extended: the
  counts exact, each tie taken only where its enclosed ratio clears the threshold and counted where it does not, and
  every mark given with the heuristic that set it. What the paper leaves open is the crate's reading: a pair is
  counted wherever its two types meet, a token after a question mark is in doubt, and an ellipsis standing alone is
  tagged. `LEX-DUNNING` credits them beside Dunning for the pair: `pair_likelihood` takes those four counts, and the
  condition is its ordering, decided by whole numbers. Their Table 1 comes out as printed to four places but for one
  digit: with the 847,207 tokens their Table 7 gives the corpus, `erstens` is 82.1378 where 82.1377 is printed, and
  with the 847,206 of their text the other three rows differ.
- Weinberger, K., Dasgupta, A., Langford, J., Smola, A., & Attenberg, J. (2009). [Feature hashing for large scale
  multitask learning](https://doi.org/10.1145/1553374.1553516). ICML 2009, 1113–1120. Each feature is added, with a
  sign from a second hash, to the slot one hash gives. Credited in `LEX-HASHING`, extended: one 64-bit FNV-1a hash
  gives both the slot and the sign.
- Owens, S., Reppy, J., & Turon, A. (2009). [Regular-expression derivatives
  re-examined](https://doi.org/10.1017/S0956796808007090). Journal of Functional Programming, 19(2), 173–190.
  Derivatives as "an old, but elegant, technique for compiling regular expressions to deterministic finite-state
  machines", which "easily supports extending the regular-expression operators with boolean operations, such as
  intersection and complement"; the authors say "we show how to extend it to handle large character sets (e.g.,
  Unicode)", and that "the derivatives approach leads to smaller state machines than the traditional algorithm given
  by McNaughton and Yamada". That much is its abstract, read on the publisher's page, which offers the paper as a PDF
  only; the paper itself has not been read here, so its construction for large character sets is not claimed to be
  the one built, and none of its measurements is a test. Credited in `PATTERN-DERIVATIVE` as a record, extended: the
  letters, the stretches of symbols that no class of the pattern tells apart, are derived in the design and checked
  by the tests.
- El-Yaniv, R., & Wiener, Y. (2010). [On the foundations of noise-free selective
  classification](https://jmlr.org/papers/v11/el-yaniv10a.html). Journal of Machine Learning Research, 11, 1605–1641.
  Coverage, and the risk of a classifier that may reject, counted over the answers it gives (Definitions 1 and 2).
  Credited in `STAT-SELECTIVE`, and in `STAT-SELECTIVE-LEAN`, whose lean is the classifier f of the pair (f, g) that
  those definitions count.
- Brent, R. P., & Zimmermann, P. (2010). Modern Computer Arithmetic. Version 0.5.9 of 7 October 2010, the electronic
  version, cited by its printed pages. Chapter 1, whole numbers of several words in a fixed base, the sign held apart:
  the sum with a carry from word to word and the difference with a borrow (Algorithm 1.1, IntegerAddition, pp. 2–3);
  the product one word of the multiplier at a time (Algorithm 1.2, BasecaseMultiply, p. 4), which they call
  "schoolbook multiplication" (p. 5); the division with remainder by a normalised divisor, each word of the quotient
  estimated from the dividend's top two words and the divisor's top one, the product subtracted and the divisor added
  back while the result is negative (Algorithm 1.6, BasecaseDivRem, p. 15); Euclid's algorithm for the greatest common
  divisor (Algorithm 1.16, EuclidGcd, p. 30); and text read and written in another base (Algorithms 1.23 and 1.24,
  IntegerInput and IntegerOutput, p. 38); the floor of a square root by "an all-integer version of Newton's method"
  (p. 26), which ends at the root from any start not below it, "any value u ≥ ⌊m^(1/2)⌋ works" (Algorithm 1.13,
  SqrtInt, p. 27, its proof that of Theorem 1.7, pp. 27–28); and in chapter 3 the double format's integer significand
  in [2^52, 2^53) with "emin = −1074, emax = 971" (p. 82), its two zeros and two infinities (p. 82), its subnormal
  numbers down to 2^−1074 (p. 83), its encoding in a sign bit, a biased exponent of 11 bits and 52 stored bits of the
  significand (p. 83), its unit in the last place, ulp(x) = β^e for "an integer significand β^(n−1) ≤ m < β^n"
  (§3.1, p. 80), the order of its encoding, "Adding 1 to this 64-bit integer yields the next double-precision number
  to x, away from zero" (§3.1.5, p. 84), the four rounding modes the IEEE 754 standard defines, "towards zero, +∞, −∞ and to nearest
  (with ties broken to even)", each of which, "If the sign of the result is known", "might be converted to either
  rounding to nearest, rounding towards zero, or rounding away from zero" (p. 87), the mode it calls "rounding away
  from zero", in which "a positive number is rounded towards +∞, and a negative number towards −∞" (p. 87), the bound
  of its Theorem 3.2 on the rounding to nearest u of x, "|u − x| ≤ ½ ulp(u)" (p. 87), a result rounded first "as if the
  exponent range was unbounded" and, outside the range, given as "±0 or ±∞ accordingly" (p. 88), and the round and
  sticky bits of each mode (Table 3.1, p. 89). Chapter 4, the exponential: argument reduction by the doubling formula
  exp(2x) = exp(x)² (§4.3, pp. 132–133, and §4.3.1, p. 134), applied k times; the Taylor series summed forward by the
  recurrence t_j = x t_{j−1}/j until the terms are small enough, with its remainder (equation (4.21), p. 137); exp(x)
  = 1/exp(−x) "to avoid cancellation" below zero (§4.3.2, p. 135); and about k guard bits for k squarings (§4.3.3, p.
  135, and Exercise 4.7, p. 171). And in chapter 3, the method it calls "Ziv's algorithm" (§3.1.8, p. 86): approximate
  with an error bound at a higher precision, and raise the precision while the bounds hold a rounding boundary, with
  an "exact result" test first (§3.1.10, p. 91). Credited in `WIDE-INTEGER`, `WIDE-RATIONAL` and `WIDE-FLOAT`,
  extended: the digit size is a parameter of the one division kernel, so its rare steps are run on every dividend and
  divisor of a few digits in a small base; the divisor is scaled by a multiplier where the book multiplies by a power
  of two; each estimate is first lowered against the divisor's second digit, the closer estimate the book leaves as
  its Exercise 1.20 (p. 42), credited under Knuth (1998); that lowering and the add-back are each counted; every value
  carries a budget of limbs and a result past it is refused; division is Euclidean; a fraction, which the chapter does
  not treat, is divided once by the greatest common divisor of its two parts after every operation, so it is always in
  lowest terms; and a quotient and a fraction are each checked by multiplication alone. The square root in
  `WIDE-INTEGER`, extended: it starts from two to the power of half the bit length, rounded up, where the book starts
  from the number itself, gives its remainder with it, takes the root of zero as zero, and is checked by one product
  and one sum. The nearest float in `WIDE-RATIONAL`, extended: it is found by one division of whole numbers; below the
  normal range it rounds to the subnormal numbers, where the book's three steps of p. 88 give ±0; a fraction whose
  nearest float would pass the largest finite one is refused where the book says the standard gives an infinity; and a
  claimed float is checked against the midpoints to its two neighbours. The directions of rounding in `WIDE-FLOAT`,
  extended: each of the four modes is a choice of the caller, and the magnitude is rounded to nearest, towards zero or
  away from zero by the value's sign, by the round and sticky bits of Table 3.1 read from one division of whole
  numbers; the subnormal numbers are kept where the three steps give ±0; a zero result has the sign of the value,
  which the pages read do not state; past the largest finite double the caller chooses the edge, a refusal, the
  directions read on the doubles with the two infinities added, or the largest double with the value's sign, where
  step 3 returns "±0 or ±∞ accordingly" without saying which a directed mode gives; a double is read as its exact
  fraction from its bits; and a claim is checked by its bits or by its value, at its own scale. The mode away from
  zero in `WIDE-FLOAT` and `WIDE-ROUND`, extended: it is a fifth choice of the caller, beside a sixth, the tie rounded
  away from zero, credited under Goldberg (1991), each also applied to whole numbers, decimal places and quotients.
  The steps and the errors in `WIDE-ULPS`, extended: the count runs over the doubles with the two infinities one
  place past the largest and the two zeros one place or, at the caller's choice, two, a NaN refused; the value's unit
  is that of its binade, with the exponent unbounded above and floored at the subnormals' 2^−1074 below; and each is
  checked by a checker of its own. The exponential in
  `NUM-EXP-FIXED`, extended: every step is a whole number rounded down for the lower end and up for the upper; the
  remainder is bounded by two units of a geometric tail; the guard is fixed beforehand from the argument; the two ends
  are at most two units apart at the places asked; and a comparison with a fraction is refined until it is decided or,
  past a stated budget of evaluations, refused or, at the caller's choice, left undecided with the last enclosure,
  with a checker that evaluates again. The one exact case, exp(0) = 1, is decided first; exp of any other fraction is
  not a fraction, so the refinement ends given places enough, where the book's stop rests on an exact result being
  found. Its worked numbers are among the tests: the division of 766 970 544 842 443 844 by 862 664 913 (p. 16), two
  products (pp. 3 and 4), the first steps of Euclid's algorithm on 427 419 669 081 and 321 110 693 270 (p. 30), the
  root of 123 456 789, 11 111 with the remainder 2 468, with the steps of SqrtInt from it and from 12 000 (p. 26), and
  the first ten terms x^k/k! for x = −10 (p. 134). It is the record read, not the origin: it sets the product, the
  division and Euclid's algorithm under the headings "Naive multiplication", "Naive division" and "Naive GCD", and
  calls the division of its §1.4.1 "a classical division algorithm" (p. 23); for the bound on the add-back it cites
  Theorem 4.3.1.B of Knuth, D. E. (1998), The Art of Computer Programming, third edition, volume 2, Seminumerical
  Algorithms, Addison-Wesley, and it calls the same book "a good reference" for the Euclidean algorithm (p. 45).
  Knuth's book has not yet been read here. SqrtInt, it says, "is described in" Cohen, H. (1993), A Course in
  Computational Algebraic Number Theory (p. 45); for floating-point arithmetic it names the IEEE 754 standard "the
  main reference" (p. 121), so the rounding rules are credited to the book as it states them, not to the standard; for
  the conversion of floats it names Steele and White, Gay and Clinger (p. 123); for chapter 4 it names Brent's
  "Unrestricted algorithms for elementary and special functions" (1980) and his MP package (1978, ACM Transactions on
  Mathematical Software 4, 71–81) as its sources (§4.12, p. 179), and it calls argument reduction "a classical method"
  (p. 132); and it gives no reference for Ziv's algorithm. None of these has been read here.
- McConnell, R. M., Mehlhorn, K., Näher, S., & Schweitzer, P. (2011). [Certifying
  algorithms](https://doi.org/10.1016/j.cosrev.2010.09.009). Computer Science Review, 5(2), 119–161; read in its
  preprint of August 30, 2010. A certifying algorithm "produces, with each output, a certificate or witness
  (easy-to-verify proof) that the particular output has not been compromised by a bug" (abstract). The witness of the
  connected components of an undirected graph: for each vertex the number of its component and a number within it,
  every vertex of a component but one having a lower-numbered neighbour, checked edge by edge (§2.2, Tutorial Example
  2, pp. 9–10 of the preprint), which cites no source for it. Credited in `GRAPH-COMPONENTS`, extended: each component
  named by its least node, and each vertex given a parent edge and a depth in place of a number within its component.
  Its Lemma 6 (§8.1.1, p. 37 of the preprint): for a bipartite graph, a matching M and a node cover C, "Then
  |M| ≤ |C|. If |M| = |C|, M is a maximum cardinality matching in G." It gives the lemma as "a special case of the
  discussion in Section 2.5", where it credits Edmonds with "the first efficient algorithm for maximum cardinality
  matchings" and bounds a matching in any graph by an odd-set cover after his paper of 1965 (Theorem 1, pp. 12–13),
  which has been read for what it states (above). Credited also in `ASSIGN-MATCHING`, extended: the cover returned
  is the one that holds every left node a smallest cover can hold, and a checker reads the relation and the answer
  alone. Its one example of a pairing with a cover is a drawing (Figure 9, p. 38), not read as a test.
  It holds that "there are certifying algorithms for the problems that are usually treated in an introductory algorithms
  course, such as connected and strong connectedness" (§1, p. 6 of the preprint), and names in passing "the topological
  sort as a certificate that a graph is a directed acyclic graph" (§9.6, p. 60 of the preprint), setting out neither on
  the pages read. It is the earliest record read here that names that certificate, and not its origin: it names it as
  known and gives no source for it there. Credited also in `GRAPH-STRONG`, whose order of the parts is that
  certificate for the graph of its parts, extended: each part given with a tree out of its least node and a tree into
  it, and a cycle named where the graph has one.
  Its §9.2 (pp. 55–56 of the preprint): a system `A x = b` declared to have no solution is refuted by an `m`-vector
  `c` with `cᵀA = 0` and `cᵀb ≠ 0`, and Gaussian elimination, which gives a solution of a solvable system, gives such
  a witness for one that has none, so that it "easily turns into a certifying solver"; it names no source for either.
  Credited also in `WIDE-BAREISS`, beside Dantzig (1963), the earlier record read, for the same solver as a certifying
  algorithm with the combination as its witness; it is not the origin.
- Stafford, D. (2011, September 28). [Better Bit Mixing - Improving on MurmurHash3's 64-bit
  Finalizer](http://zimbry.blogspot.com/2011/09/better-bit-mixing-improving-on.html). Twiddling the Bits (blog). The
  Mix13 finalizer. Credited in `SEED-STREAMS`.
- Agarwal, P. K., Cormode, G., Huang, Z., Phillips, J. M., Wei, Z., & Yi, K. (2012). [Mergeable
  summaries](https://doi.org/10.1145/2213556.2213562). PODS 2012, 23–34. A summary is mergeable when two summaries
  merged are a summary of the union, within the same error and size. Theorem 1 (§2) shows that Misra and Gries's
  summaries are: add the counters, take the (k + 1)-th largest from every one, and remove the ones not left positive.
  Lemma 1 (§2) bounds each count: never above the true one, and below it by at most (n − n̂) / (k + 1), n̂ the sum of
  the counters. Credited in `TABLE-KEEP`, whose k commonest merge this way, and in `TALLY-HEAVY`, which gives every
  count with that bound.
- Borchmann, D. (2012). [A General Form of Attribute Exploration](https://arxiv.org/abs/1202.4824).
  arXiv:1202.4824, TU Dresden, 22 February 2012. Its §2 sets out a table of objects and attributes ("a formal
  context"), its two "derivation operators", and the "canonical base" of a table's implications, one rule for each
  "pseudoclosed" set, which "has minimal cardinality among all bases"; its Definition 4 the "lectic" order of sets; its
  Algorithm 5 the walk from one closed or pseudo-closed set to the next. Credited in `CONCEPT-CLOSURE` as the earliest
  record of the closed sets of a table taken in the lectic order that has been read, extended: the step to the next
  closed set is the crate's own derivation from the order's definition, a listing stops at a stated count and goes on
  from any set, and a checker reads the table and the listing alone. For that step the record names "the
  Next-Closure algorithm" of Ganter ("Two basic algorithms in concept analysis", as it cites it in the proceedings of
  ICFCA 2010, pages 312 to 340), and for the field Ganter and Wille (*Formal Concept Analysis: Mathematical
  Foundations*, Springer, 1999); neither has yet been read here. Credited in `CONCEPT-IMPLICATIONS`, beside Guigues
  and Duquenne (1986), for the definition of a pseudo-closed set the crate keeps word for word and for the walk,
  extended: each rule gives only what its premise does not already hold, the work is cut by a stated budget and a
  stated count of rules, and a checker proves from the table and the whole listing of its closed sets that the list is
  the canonical base. The record names no source for the canonical base, and does not name Guigues or Duquenne.
- Fagerland, M. W., Lydersen, S., & Laake, P. (2013). [The McNemar test for binary matched-pairs data: mid-p and
  asymptotic are better than exact conditional](https://doi.org/10.1186/1471-2288-13-91). BMC Medical Research
  Methodology, 13, 91; open access, CC BY 2.0. Given the n discordant pairs, the count of one kind is binomial
  (n, 1/2) under the null (eq. 3); the exact conditional p, twice the smaller tail, 1 when the two counts are equal
  (eq. 4); the mid-p, that less the point probability of the count seen, or 1 less half of it when the counts are
  equal (eq. 5 and 6); and their worked tables, Bentur et al.'s 1 and 7 and Cavo et al.'s 6 and 16, whose p-values
  the crate, Python and JavaScript give exactly: 9/128 and 5/128, 13757/262144 and 145499/4194304. Credited in
  `STAT-MCNEMAR` and `STAT-MCNEMAR-MID-P` as the earliest record of either that has been read, extended: each exact
  where its fraction fits 128 bits, and always enclosed. They cite McNemar, Q. (1947), Note on the sampling error of
  the difference between correlated proportions or percentages, Psychometrika, 12, 153–157, for the test's
  statistic, and credit the mid-p approach to Lancaster, H. O. (1961), Significance tests in discrete distributions,
  Journal of the American Statistical Association, 56(294), 223–234. Neither has yet been read here.
- Alkassar, E., Böhme, S., Mehlhorn, K., & Rizkallah, C. (2014). [A Framework for the Verification of Certifying
  Computations](https://arxiv.org/abs/1301.7462). Journal of Automated Reasoning, 52(3), 241–273; read in its arXiv
  text of 2013. The witness that a graph is connected: a spanning tree held as a parent edge and a number for each
  node, the number being what shows that the parent edges form a forest (§4.1). Credited in `GRAPH-COMPONENTS` as the
  earliest record of that witness that has been read, extended: one such tree for each part, rooted at the part's
  least node. This is not its origin: it cites earlier work on certifying algorithms by reference number, and which
  works those are has not been read here; the survey of McConnell, Mehlhorn, Näher & Schweitzer (2011), read, gives a
  witness of the connected components, and not this one.
- Steele, G. L., Jr., Lea, D., & Flood, C. H. (2014). [Fast Splittable Pseudorandom Number
  Generators](https://doi.org/10.1145/2660193.2660195). OOPSLA 2014. SplitMix and its golden gamma, read at a counter.
  Credited in `SEED-STREAMS`.
- Neyshabur, B., Salakhutdinov, R., & Srebro, N. (2015). [Path-SGD: Path-Normalized Optimization in Deep Neural
  Networks](https://arxiv.org/abs/1506.02617). NeurIPS 28. Credited in `SYM-RESCALE` and `NET-SCALED`.
- Dinh, L., Pascanu, R., Bengio, S., & Bengio, Y. (2017). [Sharp Minima Can Generalize For Deep
  Nets](https://proceedings.mlr.press/v70/dinh17b.html). ICML, PMLR 70, 1019–1028. Credited in `SYM-RESCALE`.
- Jacob, B., Kligys, S., Chen, B., Zhu, M., Tang, M., Howard, A., Adam, H., & Kalenichenko, D. (2018). [Quantization
  and Training of Neural Networks for Efficient Integer-Arithmetic-Only Inference](https://arxiv.org/abs/1712.05877).
  CVPR 2018, 2704–2713. Inference carried out in integer-only arithmetic, by a quantization scheme. Credited in
  `NET-SCALED`, extended: nothing is quantized, since each layer's scale is the lcm of its denominators.
- Katz, G., Barrett, C., Dill, D. L., Julian, K., & Kochenderfer, M. J. (2017). [Reluplex: An efficient SMT solver for
  verifying deep neural networks](https://doi.org/10.1007/978-3-319-63387-9_5). CAV 2017, LNCS 10426, 97–117.
  Credited in `BOUND-UNIT-STATUS`.
- Arora, R., Basu, A., Mianjy, P., & Mukherjee, A. (2018). [Understanding Deep Neural Networks with Rectified Linear
  Units](https://arxiv.org/abs/1611.01491). ICLR 2018. Credited in `BUILD-PIECEWISE`.
- Bunel, R., Turkaslan, I., Torr, P. H. S., Kohli, P., & Kumar, M. P. (2018). [A Unified View of Piecewise Linear
  Neural Network Verification](https://arxiv.org/abs/1711.00455). NeurIPS 31. Verification as branch and bound.
  Credited in `BOUND-BRANCH-AND-BOUND`.
- Gowal, S., Dvijotham, K., Stanforth, R., Bunel, R., Qin, C., Uesato, J., Arandjelovic, R., Mann, T., & Kohli, P.
  (2018). [On the Effectiveness of Interval Bound Propagation for Training Verifiably Robust
  Models](https://arxiv.org/abs/1810.12715). arXiv:1810.12715. Credited in `BOUND-INTERVAL`.
- Weng, T.-W., Zhang, H., Chen, H., Song, Z., Hsieh, C.-J., Boning, D., Dhillon, I. S., & Daniel, L. (2018).
  [Towards Fast Computation of Certified Robustness for ReLU Networks](https://proceedings.mlr.press/v80/weng18a.html).
  ICML, PMLR 80, 5276–5285. Fast-Lin. Credited in `BOUND-LINEAR-RELAXATION`.
- Wong, E., & Kolter, J. Z. (2018). [Provable Defenses against Adversarial Examples via the Convex Outer Adversarial
  Polytope](https://proceedings.mlr.press/v80/wong18a.html). ICML, PMLR 80, 5286–5295. Credited in
  `BOUND-LINEAR-RELAXATION`.
- Zhang, H., Weng, T.-W., Chen, P.-Y., Hsieh, C.-J., & Daniel, L. (2018). [Efficient Neural Network Robustness
  Certification with General Activation Functions](https://arxiv.org/abs/1811.00866). NeurIPS 31. CROWN. Credited in
  `BOUND-LINEAR-RELAXATION`.
- Singh, G., Gehr, T., Püschel, M., & Vechev, M. (2019). [An Abstract Domain for Certifying Neural
  Networks](https://doi.org/10.1145/3290354). Proceedings of the ACM on Programming Languages, 3(POPL), Article 41.
  DeepPoly, and the term back-substitution. Credited in `BOUND-LINEAR-RELAXATION`.
- Tjeng, V., Xiao, K., & Tedrake, R. (2019). [Evaluating Robustness of Neural Networks with Mixed Integer
  Programming](https://arxiv.org/abs/1711.07356). ICLR 2019. The terms stably active, stably inactive and unstable.
  Credited in `BOUND-UNIT-STATUS`.
- Opitz, J., & Burst, S. (2019). [Macro F1 and Macro F1](https://arxiv.org/abs/1911.03347). arXiv:1911.03347. Two
  formulas both called macro F1, the mean of the per-class F1 ("Averaged F1") and the F1 of the mean precision and
  the mean recall ("F1 of averages"), the second never the smaller (the theorem of their §2), and a share with a
  zero denominator set to 0. Credited in `SCORE-CONFUSION`, extended: the mean over the classes is given both over
  the classes where the share is defined and over all with none counted as 0, and only the first of the two
  formulas is given; their four printed tables are among its tests.
- Canonne, C. L., Kamath, G., & Steinke, T. (2020). [The Discrete Gaussian for Differential
  Privacy](https://arxiv.org/abs/2004.00010). arXiv:2004.00010; published at NeurIPS 2020. Its Algorithm 1 draws a
  coin of bias exp(−γ) for a rational γ from coins of rational bias alone, with no exponential computed (Proposition
  33). Credited in `SEED-CHOICE`, extended: each coin of bias γ/K is two uniform draws; the coin accepts a uniformly
  picked option or refuses it, which gives a draw in proportion to exp of each weight (or to the weight itself,
  accepted with its share of the largest); a budget, a record of the words read and a checker. They write that the
  procedure "is based on a technique of von Neumann", citing Von Neumann, J. (1951), "various techniques used in
  connection with random digits", Appl. Math Ser 12, and Forsythe, G. E. (1972), Von Neumann's comparison method for
  random sampling from the normal and other distributions, Mathematics of Computation, 26(120), 817–826. Neither has
  yet been read here. The draw of `SEED-CHOICE`, an option picked uniformly and then accepted or refused, is
  rejection sampling, which they use and describe ("reject and retry") without naming its origin; it is credited to
  them here as the earliest record of rejection sampling that has been read, and not its origin, which has not been
  read.
- U.S. Census Bureau (2021). [Historical Perspective](https://www.census.gov/topics/public-sector/congressional-apportionment/about/historical-perspective.html).
  Congressional apportionment pages, last revised 22 November 2021. The earliest record read here of three ways
  to share whole seats out by claims, and not their origin: a "Jefferson method" in which "Fractional remainders
  were not considered, no matter how large"; a "Webster method" in which a remainder "greater than one-half"
  earns another seat; and a "'Vinton' or 'Hamilton' method" that assigns each whole number and then one more
  seat at a time "to the states with the largest fractional remainders". The page names the methods after
  Jefferson, Webster, Vinton and Hamilton; their own texts have not yet been read. Credited in `PICK-APPORTION`,
  extended: the seats are given and the ratio is whatever fills them, where the page selects a ratio for the
  first two; a tie is given as the whole set of fair answers, with a checker; and the conditions that make an
  answer fair under a tie are the crate's own derivation.
- Croci, M., Fasi, M., Higham, N. J., Mary, T., & Mikaitis, M. (2022). [Stochastic rounding: implementation, error
  analysis and applications](https://doi.org/10.1098/rsos.211631). Royal Society Open Science, 9(3), 211631.
  Credited in `SEED-ROUND` as the earliest record of stochastic rounding that has been read, and not its origin: it
  "randomly maps a real number x to one of the two nearest values in a finite precision number system", each with
  probability "1 minus their relative distance to x". Extended: onto any grid of exact fractions, the chance an exact
  fraction, a pure function of a stream and a position. They name as "the earliest proposal of SR" "a one-paragraph
  abstract of a communication presented by Forsythe in 1949 at the 52nd meeting of the American Mathematical
  Society", which they list as Forsythe, G. E. (1950), Round-off errors in numerical integration on automatic
  machinery, Bull. Am. Math. Soc. 56, 55-64; that source has not been read here.
- Dettmers, T., Lewis, M., Belkada, Y., & Zettlemoyer, L. (2022). [LLM.int8(): 8-bit Matrix Multiplication for
  Transformers at Scale](https://arxiv.org/abs/2208.07339). NeurIPS 2022. Absmax quantization into [−127, 127], with a
  scale for each vector. Credited in `VEC-INT8` and `VEC-INT16`, extended: the scale is the least 24-bit dyadic
  number that holds the vector's peak, so the codes, the similarity of two vectors and its bound are exact numbers;
  in `VEC-INT16` the codes are 16 bits wide, in [−32767, 32767].
- Wikipedia contributors (2026). [Tseytin transformation](https://en.wikipedia.org/wiki/Tseytin_transformation).
  Wikipedia, The Free Encyclopedia, as read on 2026-12-24. The clause form in which each joined part of a formula takes
  a new variable and a few clauses say the two are equal, given there for a circuit's gates: for `C = A·B`,
  "(A‾∨B‾∨C)∧(A∨C‾)∧(B∨C‾)", and for `C = A+B`, "(A∨B∨C‾)∧(A‾∨C)∧(B‾∨C)". Credited in `LOGIC-FORMULA` as the earliest
  record of that form that has been read, extended: the parts are declared statements and the base rows of linear
  comparisons, `and` and `or` take any number of parts, and the clauses for `implies`, `iff`, `=` and `≠` are derived
  in the design and proved by the tests. The article is a later account and not the origin. It says the transformation
  "was discovered by the Russian scientist Grigori Tseitin" and names as its source a paper by Tseytin, G. S., which
  it dates 1966 as a seminar's text, 1968 in Russian and 1970 in English; that paper has not yet been read here, and
  its title is not given until it is read at the source or in the publisher's or an index's record.
- Wikipedia contributors. (2026). [Horn-satisfiability](https://en.wikipedia.org/wiki/Horn-satisfiability).
  Wikipedia, as edited 20 May 2026. Unit propagation over Horn clauses, where "the literal l is set to true, all the
  clauses containing l are removed", with the remark that "The resulting assignment is the minimal model of the Horn
  formula". Credited in `INFER-HORN` as the earliest record of the method that has been read; it is not the origin.
  For the linear bound it cites Dowling, W. F., & Gallier, J. H. (1984), Linear-time algorithms for testing the
  satisfiability of propositional Horn formulae, Journal of Logic Programming, 1(3), 267–284, which has not yet been
  read here. Extended: rules with a head only, over numbered atoms; every atom with the least round in which it
  follows and the least rule that gives it there; and a separate check that accepts that one result and no other.
- Encyclopedia of Mathematics (2026). [Sequential probability ratio test](https://encyclopediaofmath.org/wiki/Sequential_probability_ratio_test).
  The page as last modified on 23 December 2026; it names no author. In place of a sample size fixed ahead,
  "one chooses two positive constants A < B and sequentially computes the likelihood ratio after each
  observation", and stops at the first observation after which the ratio is at most A or at least B. Credited
  in `DATA-BAYES-PREFIX` as the earliest record of the sequential probability ratio test that has been read, and
  not its origin, extended: the stopping rule alone, on the posterior odds of multinomial naive Bayes, the
  leading class against every other, each score an enclosure, with a checker; no error probability is claimed.
  The page says the test was "introduced by A. Wald" and cites Wald, A. (1947), Sequential Analysis, Wiley;
  that book has not yet been read here.

### The methods the index's structure rests on

In order of publication. The [design](FASTWSP-SPEC-LLD.md) cites each where it is used (§5, §5.9), and the tools that
compute the structure cite them in their code.

- Aho, A. V., Garey, M. R., & Ullman, J. D. (1972). [The Transitive Reduction of a Directed
  Graph](https://doi.org/10.1137/0201008). SIAM Journal on Computing, 1(2), 131–137. For a relation without loops, the
  graph with the fewest edges and the same paths is unique (Theorem 1). `tools/cds.py` draws the tree of what the
  capabilities rest on as that reduction.
- Tarjan, R. (1972). [Depth-First Search and Linear Graph Algorithms](https://doi.org/10.1137/0201010). SIAM Journal
  on Computing, 1(2), 146–160. The strongly connected components in linear time (§4). `tools/deps.py` finds with it
  any capabilities that reach, or rest on, one another.
- Parnas, D. L. (1978). Designing Software for Ease of Extension and Contraction. Proceedings of the 3rd International
  Conference on Software Engineering, 264–277. The *uses* relation, told apart from invoking (p. 268), and the levels
  of a uses relation without loops (p. 269). A capability's `rests_on` is its uses, and the index's levels are his.

## Articles & Inspiration

- Takehi, R., Teoh, J., Zhang, A., & Khattab, O. (2026, November 2). [Sparks of Weight-Space Programming: LLMs can
  natively read & write neural network weights](https://rikiyat.github.io/blog/weight-space-programming/). Blog post,
  MIT CSAIL. The work that named weight-space programming. In their words it "is not a method", but "the name of an
  emerging concept". The notebook takes from it the three verbs read, fix and write (§1.3) and written networks as
  programs turned into layers (§3), and checks the sizes of the networks it published (§1.5). Credited in
  `EDIT-PROJECT`, `BUILD-RECIPE`, `SOCKET-PROGRAMMER`, `SOCKET-ZERO-FEEDBACK`, `SOCKET-RECIPE` and `SOCKET-HEALTHY`.
- Reini, J. (2026, updated November 12). [Flakes of Weight-Space Programming: fixing a neural network by having an
  LLM edit its weights on Snowflake](https://www.snowflake.com/en/developers/blog/editing-neural-network-weights-with-an-llm/).
  Snowflake for Developers. A replication of Takehi et al.'s car-policy repair, with its code (above). The notebook
  checks its per-layer counts and edit shares (§1.5) and adapts its edit language (§10.2). Credited in
  `TEXT-GRAMMAR`, `TEXT-LENGTH`, `EDIT-PROGRAM` and `GATE-VALIDITY`.
- Farnschläder, T. (2026, November 3). [Weight-Space Programming: How LLMs Read and Edit Neural Network
  Weights](https://www.datacamp.com/blog/weight-space-programming). DataCamp. An overview of the research of Takehi
  et al. The notebook takes one figure from it, the input tokens of a game policy's prompt (§9.1), and credits both.
  Credited in `TEXT-LENGTH`.
- Sallami, Y. (2026). SynaLinks. [The hackathon's technical subject](https://synalinks.com/agent/en/hackathon/subject)
  and [issue #390 in SynaLinks/synalinks](https://github.com/SynaLinks/synalinks/issues/390). Yoan Sallami created the
  hackathon on weight-space programming.

## Datasets and environments named in passing

The notebook names these only as what a cited study used (§4.1, §4.4). They are listed with their origin.

- MinAtar: Young, K., & Tian, T. (2019). [MinAtar: An Atari-Inspired Testbed for Thorough and Reproducible
  Reinforcement Learning Experiments](https://arxiv.org/abs/1903.03176). arXiv:1903.03176. The Breakout, Seaquest
  and Asterix games of Takehi et al.'s policies written as text.
- MedMNIST: Yang, J., Shi, R., Wei, D., Liu, Z., Zhao, L., Ke, B., Pfister, H., & Ni, B. (2023). [MedMNIST v2: A
  large-scale lightweight benchmark for 2D and 3D biomedical image classification](https://arxiv.org/abs/2110.14795).
  Scientific Data. arXiv:2110.14795. Used by Lindholz et al.
- CIFAR-10: Krizhevsky, A. (2009). Learning Multiple Layers of Features from Tiny Images. Technical report,
  University of Toronto. [The CIFAR-10 dataset page](https://www.cs.toronto.edu/~kriz/cifar.html) credits the
  dataset to Alex Krizhevsky, Vinod Nair and Geoffrey Hinton. Used by Ahmed.
- MNIST: LeCun, Y., Bottou, L., Bengio, Y., & Haffner, P. (1998). [Gradient-based learning applied to document
  recognition](https://doi.org/10.1109/5.726791). Proceedings of the IEEE, 86(11). Named in Ahmed's findings.
- KMNIST: Clanuwat, T., Bober-Irizar, M., Kitamoto, A., Lamb, A., Yamamoto, K., & Ha, D. (2018). [Deep Learning for
  Classical Japanese Literature](https://arxiv.org/abs/1812.01718). arXiv:1812.01718. Used by Ahmed.
- SAT-6: Basu, S., Ganguly, S., Mukhopadhyay, S., DiBiano, R., Karki, M., & Nemani, R. (2015). [DeepSat: A Learning
  framework for Satellite Imagery](https://arxiv.org/abs/1509.03602). ACM SIGSPATIAL 2015. arXiv:1509.03602. Used by
  Ahmed.
- Frozen Lake: [the Frozen Lake environment](https://gymnasium.farama.org/environments/toy_text/frozen_lake/) of
  Gymnasium, by the Farama Foundation. One of Gross's environments.
- Named without a separate source: Go on a 9×9 board (Takehi et al.); Cats vs Dogs and a fast-food image set
  (Ahmed); the Transporter and Stock Market decision processes (Gross); a synthetic pelvic MRI set (Lindholz et al.);
  EEG and ECG recordings (Varam et al.). The studies that used them are credited above.
