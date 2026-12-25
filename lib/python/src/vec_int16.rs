//! The binding of the int16 codes of `fastwsp::ground::vec`: vectors as int16 codes, each with
//! one dyadic scale.

use super::{fraction, refused, Count, Signed};
use fastwsp::ground::vec;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};

const INT16: &str = "int16 vectors";

/// Vectors of one dimension as int16 codes, each with one dyadic scale (VEC-INT16): the scale of
/// a vector is `m·2^e`, `m` a 24-bit whole number, the least with `32767·m·2^e` at least the
/// vector's largest magnitude, and each value is coded as itself over the scale, rounded to
/// nearest, ties to even. `Int16Vectors.from_f64(dim, values)` reads floats exactly, as a buffer
/// of doubles or a list; `from_i64(dim, values)` reads whole numbers exactly, as a buffer of
/// `int64` or a list of ints. numpy reads the codes in place, read-only, through
/// `__array_interface__`. `bytes()`, `digest()` and `Int16Vectors.read(data)` write it, name it
/// and read it back.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.vec", name = "Int16Vectors")]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct PyInt16Vectors(pub(crate) vec::Int16Vectors);

/// The class of a value of int16 vectors, for a binding that returns one.
pub(crate) fn int16_vectors_of(v: vec::Int16Vectors) -> PyInt16Vectors {
    PyInt16Vectors(v)
}

#[pymethods]
impl PyInt16Vectors {
    /// The vectors `values` holds, `dim` floats each, row-major, each read exactly. Refused with
    /// `OutsideDomain`: `dim` 0, a number of values that is not a multiple of `dim`, and a value
    /// that is not finite.
    #[staticmethod]
    fn from_f64(dim: Count<usize>, values: &Bound<'_, PyAny>) -> PyResult<Self> {
        let values: Vec<f64> = match pyo3::buffer::PyBuffer::<f64>::get(values) {
            Ok(buffer) => buffer.to_vec(values.py())?,
            Err(_) => values.extract()?,
        };
        vec::Int16Vectors::from_f64(dim.0, &values)
            .map(int16_vectors_of)
            .map_err(refused)
    }

    /// The vectors `values` holds, `dim` whole numbers each, row-major, read exactly. Refused
    /// with `OutsideDomain` as `from_f64` is, and with `Overflow` for a number outside `int64`.
    #[staticmethod]
    fn from_i64(dim: Count<usize>, values: &Bound<'_, PyAny>) -> PyResult<Self> {
        let values: Vec<i64> = match pyo3::buffer::PyBuffer::<i64>::get(values) {
            Ok(buffer) => buffer.to_vec(values.py())?,
            Err(_) => {
                let items: Vec<Signed> = values.extract()?;
                items
                    .into_iter()
                    .map(|n| {
                        i64::try_from(n.0)
                            .map_err(|_| refused(fastwsp::Error::Overflow { operation: INT16 }))
                    })
                    .collect::<PyResult<_>>()?
            }
        };
        vec::Int16Vectors::from_i64(dim.0, &values)
            .map(int16_vectors_of)
            .map_err(refused)
    }

    /// The vectors `rows` holds sparsely, one list a vector of `(index, value)` pairs, the
    /// indices increasing and below `dim` and every value not listed 0, as `hashed_counts` gives
    /// them. They are the vectors `from_i64` gives for the same values written out. Refused with
    /// `OutsideDomain`: `dim` 0, an index that is negative, at or past `dim`, or not past the
    /// one before it in its row; and with `Overflow` for a value outside `int64` or codes past
    /// what memory can hold.
    #[staticmethod]
    fn from_sparse(dim: Count<usize>, rows: Vec<Vec<(Signed, Signed)>>) -> PyResult<Self> {
        let rows = rows
            .into_iter()
            .enumerate()
            .map(|(r, row)| {
                row.into_iter()
                    .map(|(i, v)| {
                        let index = u64::try_from(i.0).map_err(|_| {
                            let reason = if i.0 < 0 {
                                format!("row {r}: index {} is no index: an index is a whole number from 0", i.0)
                            } else {
                                format!("row {r}: index {} is not below the dimension {}", i.0, dim.0)
                            };
                            refused(fastwsp::Error::OutsideDomain {
                                operation: INT16,
                                reason,
                            })
                        })?;
                        let value = i64::try_from(v.0)
                            .map_err(|_| refused(fastwsp::Error::Overflow { operation: INT16 }))?;
                        Ok((index, value))
                    })
                    .collect::<PyResult<Vec<_>>>()
            })
            .collect::<PyResult<Vec<_>>>()?;
        vec::Int16Vectors::from_sparse(dim.0, &rows)
            .map(int16_vectors_of)
            .map_err(refused)
    }

    /// The cosine of vector `i`'s codes with each of `other`'s vectors, in order, each as
    /// `cosine` gives it, and `None` for a vector of zeros in `other`. Refused with
    /// `OutsideDomain`: dimensions that differ, no vector `i`, a vector `i` of zeros, and
    /// `frac_bits` past 62.
    fn cosines(
        &self,
        i: Count<usize>,
        other: &Self,
        frac_bits: Count<u32>,
    ) -> PyResult<Vec<Option<i128>>> {
        self.0.cosines(i.0, &other.0, frac_bits.0).map_err(refused)
    }

    /// The dimension of every vector.
    #[getter]
    fn dim(&self) -> usize {
        self.0.dim()
    }

    fn __len__(&self) -> usize {
        self.0.len()
    }

    /// Every code, `len · dim` of them, row-major.
    fn codes(&self) -> Vec<i16> {
        self.0.codes().to_vec()
    }

    /// The codes of vector `i`. Refused with `OutsideDomain` when there is no vector `i`.
    fn row(&self, i: Count<usize>) -> PyResult<Vec<i16>> {
        self.0.row(i.0).map(<[i16]>::to_vec).map_err(refused)
    }

    /// The scale of vector `i` as `(m, e)`, for `m·2^e`; `(0, 0)` for a vector of zeros.
    fn scale(&self, i: Count<usize>) -> PyResult<(u32, i32)> {
        self.0.scale(i.0).map_err(refused)
    }

    /// The dot product of the codes of vector `i` and of `other`'s vector `j`, exact. Refused
    /// with `OutsideDomain`: dimensions that differ, and a vector that is not there.
    fn code_dot(&self, i: Count<usize>, other: &Self, j: Count<usize>) -> PyResult<i64> {
        self.0.code_dot(i.0, &other.0, j.0).map_err(refused)
    }

    /// The cosine of the codes of vector `i` and of `other`'s vector `j` in fixed point with
    /// `frac_bits` binary places, exactly `cos_fixed` of their dot product and squared norms (the
    /// scales cancel). Refused as `code_dot` is, and for a vector of zeros.
    fn cosine(
        &self,
        i: Count<usize>,
        other: &Self,
        j: Count<usize>,
        frac_bits: Count<u32>,
    ) -> PyResult<i128> {
        self.0
            .cosine(i.0, &other.0, j.0, frac_bits.0)
            .map_err(refused)
    }

    /// The dot product of the values the codes stand for, `s_i·s_j·(q_i · q_j)`, a `Fraction`.
    /// Refused as `code_dot` is, and with `Overflow` when it is not a ratio of two 128-bit
    /// integers.
    fn similarity<'py>(
        &self,
        py: Python<'py>,
        i: Count<usize>,
        other: &Self,
        j: Count<usize>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let r = self.0.similarity(i.0, &other.0, j.0).map_err(refused)?;
        fraction(py, &r)
    }

    /// How far the similarity may lie from the dot product of the vectors that were read,
    /// `s_i·s_j·(2‖q_i‖₁ + 2‖q_j‖₁ + dim)/4`, a `Fraction`. Refused as `similarity` is.
    fn bound<'py>(
        &self,
        py: Python<'py>,
        i: Count<usize>,
        other: &Self,
        j: Count<usize>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let r = self.0.bound(i.0, &other.0, j.0).map_err(refused)?;
        fraction(py, &r)
    }

    /// numpy's array interface: the codes in place, read-only, shape `(len, dim)`, each the
    /// platform's own 16-bit signed integer.
    #[getter]
    fn __array_interface__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new(py);
        d.set_item("version", 3)?;
        d.set_item("shape", (self.0.len(), self.0.dim()))?;
        let typestr = if cfg!(target_endian = "little") {
            "<i2"
        } else {
            ">i2"
        };
        d.set_item("typestr", typestr)?;
        d.set_item("data", (self.0.codes().as_ptr().addr(), true))?;
        Ok(d)
    }

    /// The bytes: a line `int16 <len> <dim>`, padded with spaces to a multiple of 8 bytes, then
    /// each scale (`m` a `u32`, `e` an `i32`, little-endian), then the codes, two bytes each,
    /// little-endian.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The vectors whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write, a vector out of its canonical form among them.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        vec::Int16Vectors::read(data)
            .map(int16_vectors_of)
            .map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!("Int16Vectors(len={}, dim={})", self.0.len(), self.0.dim())
    }
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("vec_Int16Vectors", py.get_type::<PyInt16Vectors>())?;
    Ok(())
}
