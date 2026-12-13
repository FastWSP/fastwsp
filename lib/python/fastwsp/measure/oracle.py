"""fastwsp.measure.oracle: budget; free gates; evaluate, keeps, report; fresh batches with replacement; two modes, exact re-score.

Implemented: ORACLE-BUDGET, as Budget; ORACLE-FREE-GATES, as Aim.evaluate; ORACLE-HOST, as Host, Aim, Run and Ticket; ORACLE-BATCH, as Batch; ORACLE-RESCORE, as rescore_exact; ORACLE-RUN-BYTES, as Run.bytes and Run.read.
"""

from fastwsp._fastwsp import oracle_Aim as Aim
from fastwsp._fastwsp import oracle_Batch as Batch
from fastwsp._fastwsp import oracle_Budget as Budget
from fastwsp._fastwsp import oracle_Host as Host
from fastwsp._fastwsp import oracle_Run as Run
from fastwsp._fastwsp import oracle_rescore_exact as rescore_exact
from fastwsp._fastwsp import oracle_Ticket as Ticket

__all__ = ["Aim", "Batch", "Budget", "Host", "Run", "Ticket", "rescore_exact"]
