use pyo3::prelude::*;

#[pymodule]
fn _corewsp(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", corewsp::VERSION)?;
    Ok(())
}
