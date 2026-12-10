# Attributions

corewsp builds on other people's work. This file credits all of it: every source that
[NOTEBOOK.COREWSP.v0.2.ipynb](NOTEBOOK.COREWSP.v0.2.ipynb) names, the code corewsp is built with, and the work that started it.
Entries are grouped by kind and use one format in each group. Section numbers (§) refer to the notebook.

**How credit is given in this repository.**
- Work is credited where it is used: in the notebook, the [design](SPEC.COREWSP-LLD-1.md), the README and code comments.
  Each credit names the author, the repository or the publication, and the link sits on descriptive text.
- Exact wording, even a short distinctive phrase, is put in quotation marks.
- When an article summarises a study, both are credited.
- Datasets and environments that the notebook names only because a cited study used them are listed below with their
  origin, as far as it is known. corewsp loads none of them.

If something of yours is used here and not credited, or credited wrongly, please open an issue.

## Code & Repositories

- [weight-space-programming](https://github.com/Snowflake-Labs/weight-space-programming) by Snowflake Labs
  (Apache-2.0). The code of Josh Reini's replication of the car-policy repair, listed under Articles below. corewsp's
  text grammar for networks and edits (§10.2) is adapted from its edit language, with exact fractions added. No code
  is copied.
- [PyO3](https://github.com/PyO3/pyo3) by the PyO3 project (Apache-2.0 or MIT). Rust bindings for the Python
  interpreter. `lib/python` uses them to carry calls from Python into the crate.
- [maturin](https://github.com/PyO3/maturin) by the PyO3 project (Apache-2.0 or MIT). It builds `lib/python` into the
  wheels and the source distribution published to PyPI.
- [The Python standard library](https://docs.python.org/3/library/fractions.html) by the Python Software Foundation
  (PSF License). corewsp's Python package hands exact numbers over as `fractions.Fraction`, and the notebook states
  its exact expected values with it.

## Research Papers

- Ahmed, N. S. (2026). [Can an LLM Actually Reason and Program about Neural Network's Weights or is it just
  memorization on steroids? Exploring "Weight-Space Programming"](https://arxiv.org/abs/2611.08070). arXiv:2611.08070.
  BRAC University. The critical study of reading weights. The notebook takes from it how a familiar dataset misleads
  a reader of weights (§4.1), relabelled outputs as a test (§2.4, §4.2), a published noise margin (§8.5) and the
  effect of rounding the weights a model is shown (§9.4).
- Gross, D. (2026). [Weight-Space Programming of Policies and Their Verification via Model
  Checking](https://arxiv.org/abs/2611.11604). arXiv:2611.11604. The notebook takes from it its matrix convention,
  one row per unit and `W h + b`; the building blocks of written networks (§3, §3.1); the checks a candidate must pass
  and the most common error, a wrong shape (§7.2, §7.3); and the practice of three seeds per experiment (§14.2).
- Lindholz, M., Ruppel, R., Milnik, A., Halskov, S., Eminovic, S., Hamm, C. A., Schmidt, R., Knupfer, A., Hutter, J.,
  Müller, J. P., Dominguez Aleixo, C., Nawabi, J., Vogel-Claussen, J., & Penzkofer, T. (2026).
  [Weight-Space Programming for Medical Imaging: Do We Still Need Training Data?](https://arxiv.org/abs/2611.12066)
  arXiv:2611.12066. The notebook checks its convolutional network's parameter count (§1.2, §1.5) and takes from it
  what written networks look like, sparse and with few distinct values, and the size of one reply (§9.3, §9.4).
- Varam, D., Aminosharieh Najafi, T., & Atienza, D. (2026). [Mixed Signals: Weight-Space Programming for EEG and
  ECG](https://arxiv.org/abs/2611.13758). arXiv:2611.13758. EPFL. The repair problem of the notebook follows it: the
  four planted faults, the placebo edit and the success thresholds fixed in advance (§5, §14.3). The notebook also
  checks its noise margin (§8.5) and cites its finding that a healthy network was not improved (§3.7, §14.4).
- Chen, T., Goodfellow, I., & Shlens, J. (2015). [Net2Net: Accelerating Learning via Knowledge
  Transfer](https://arxiv.org/abs/1511.05641). arXiv:1511.05641, recorded on arXiv as an ICLR 2016 submission. The
  idea behind growing a network without changing its function (§6).

## Articles & Inspiration

- Takehi, R., Teoh, J., Zhang, A., & Khattab, O. (2026, November 2). [Sparks of Weight-Space Programming: LLMs can
  natively read & write neural network weights](https://rikiyat.github.io/blog/weight-space-programming/). Blog post,
  MIT CSAIL. The work that named weight-space programming. In their words it "is not a method", but "the name of an
  emerging concept". The notebook takes from it the three verbs read, fix and write (§1.3) and written networks as
  programs turned into layers (§3), and checks the sizes of the networks it published (§1.5).
- Reini, J. (2026, updated November 12). [Flakes of Weight-Space Programming: fixing a neural network by having an
  LLM edit its weights on Snowflake](https://www.snowflake.com/en/developers/blog/editing-neural-network-weights-with-an-llm/).
  Snowflake for Developers. A replication of Takehi et al.'s car-policy repair, with its code (above). The notebook
  checks its per-layer counts and edit shares (§1.5) and adapts its edit language (§10.2).
- Farnschläder, T. (2026, November 3). [Weight-Space Programming: How LLMs Read and Edit Neural Network
  Weights](https://www.datacamp.com/blog/weight-space-programming). DataCamp. An overview of the research of Takehi
  et al. The notebook takes one figure from it, the input tokens of a game policy's prompt (§9.4), and credits both.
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
