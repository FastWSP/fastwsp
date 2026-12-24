"""fastwsp.measure.sample: a sample quantile by a rule named by its number; exact limits for a share of an endless pool, each enclosed between two fractions.

Implemented: SAMPLE-QUANTILE, as quantile, Quantile and check_quantile; SAMPLE-PROPORTION, as proportion, Proportion,
proportion_at_least and check_proportion.
"""

from fastwsp._fastwsp import sample_Proportion as Proportion
from fastwsp._fastwsp import sample_Quantile as Quantile
from fastwsp._fastwsp import sample_check_proportion as check_proportion
from fastwsp._fastwsp import sample_check_quantile as check_quantile
from fastwsp._fastwsp import sample_proportion as proportion
from fastwsp._fastwsp import sample_proportion_at_least as proportion_at_least
from fastwsp._fastwsp import sample_quantile as quantile

__all__ = ["Proportion", "Quantile", "check_proportion", "check_quantile", "proportion", "proportion_at_least",
           "quantile"]
