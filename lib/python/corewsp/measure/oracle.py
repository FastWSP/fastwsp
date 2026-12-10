"""corewsp.measure.oracle: budget; free gates; evaluate, keeps, report; fresh batches with replacement; two modes, exact re-score.

Implemented: ORACLE-BUDGET, as Budget; ORACLE-FREE-GATES, as Aim.evaluate; ORACLE-HOST, as Host, Aim and Run; ORACLE-BATCH, as Batch; ORACLE-RESCORE, as rescore_exact.
"""

from corewsp._corewsp import oracle_Aim as Aim
from corewsp._corewsp import oracle_Batch as Batch
from corewsp._corewsp import oracle_Budget as Budget
from corewsp._corewsp import oracle_Host as Host
from corewsp._corewsp import oracle_Run as Run
from corewsp._corewsp import oracle_rescore_exact as rescore_exact

__all__ = ["Aim", "Batch", "Budget", "Host", "Run", "rescore_exact"]
