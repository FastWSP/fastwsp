//! The binding of the claim record of `fastwsp::measure::ledger`: a claim, its certificate and
//! its checker's verdict as one chained record, and its checker.

use super::refused;
use fastwsp::measure::ledger;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

/// One check recorded (LEDGER-CLAIM): `Claim(claim, certificate, checker, verdict, reasons=())`,
/// the claim and the certificate as bytes, the verdict one of the words `holds`, `refused`,
/// `nothing` and `unevaluated`. The record holds the digests and lengths of the two byte strings,
/// the checker's name, the verdict and its reasons; `ledger.append(c.kind, c.fields())` chains
/// it. Refused with `OutsideDomain` as the core refuses an empty checker's name, too many
/// reasons or bytes, a verdict's wrong shape and an unknown word.
#[pyclass(frozen, eq, module = "fastwsp.measure.ledger", name = "Claim")]
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PyClaim(pub(crate) ledger::Claim);

#[pymethods]
impl PyClaim {
    #[new]
    #[pyo3(signature = (claim, certificate, checker, verdict, reasons = Vec::new()))]
    fn new(
        claim: &[u8],
        certificate: &[u8],
        checker: &str,
        verdict: &str,
        reasons: Vec<String>,
    ) -> PyResult<Self> {
        let verdict = ledger::Verdict::read(verdict).map_err(refused)?;
        ledger::Claim::new(claim, certificate, checker, verdict, reasons)
            .map(Self)
            .map_err(refused)
    }

    /// The SHA-256 of the claim's bytes, 64 lowercase hex digits.
    #[getter]
    fn claim(&self) -> &str {
        self.0.claim()
    }

    /// The number of the claim's bytes.
    #[getter]
    fn claim_bytes(&self) -> u64 {
        self.0.claim_bytes()
    }

    /// The SHA-256 of the certificate's bytes.
    #[getter]
    fn certificate(&self) -> &str {
        self.0.certificate()
    }

    /// The number of the certificate's bytes.
    #[getter]
    fn certificate_bytes(&self) -> u64 {
        self.0.certificate_bytes()
    }

    /// The checker's name.
    #[getter]
    fn checker(&self) -> &str {
        self.0.checker()
    }

    /// The verdict's word.
    #[getter]
    fn verdict(&self) -> &'static str {
        self.0.verdict().as_str()
    }

    /// The reasons, a tuple of str.
    #[getter]
    fn reasons<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.reasons())
    }

    /// The record's kind, `claim`.
    #[getter]
    fn kind(&self) -> String {
        self.0.record().kind
    }

    /// The record's fields after `kind`, `prev` and `streams`, as `(name, value)` pairs.
    fn fields(&self) -> Vec<(String, String)> {
        self.0.record().fields
    }

    /// The record's bytes after 64 zeros.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()` in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    fn __repr__(&self) -> String {
        format!(
            "Claim({}, verdict={}, reasons={})",
            self.0.checker(),
            self.0.verdict().as_str(),
            self.0.reasons().len()
        )
    }
}

/// The reasons `record` is not the record of this check, empty when it is; `prev` is not judged.
/// Refused as `Claim` refuses the checker's name, the reasons and the verdict's word.
#[pyfunction]
fn ledger_verify_claim(
    record: &[u8],
    claim: &[u8],
    certificate: &[u8],
    checker: &str,
    verdict: &str,
    reasons: Vec<String>,
) -> PyResult<Vec<String>> {
    let verdict = ledger::Verdict::read(verdict).map_err(refused)?;
    ledger::verify_claim(record, claim, certificate, checker, verdict, &reasons).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("ledger_Claim", py.get_type::<PyClaim>())?;
    m.add_function(wrap_pyfunction!(ledger_verify_claim, m)?)?;
    Ok(())
}
