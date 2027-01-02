//! Seven-pass deterministic Strategy AST normalizer emitting RFC 8949 Deterministic CBOR
//! (`ciborium` with explicit bytewise map-key sort) and domain-separated BLAKE3
//! `canonical_ast_hash` (`"truefill:registry:ast:v1"`, `tf-p3-f3-t2`).

use std::cmp::Ordering;

use ciborium::Value as CborValue;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Domain-separation prefix for canonical AST BLAKE3 hashing.
pub const REGISTRY_AST_DOMAIN: &[u8] = b"truefill:registry:ast:v1";
/// Domain-separation prefix for parameter-stripped AST skeleton hashing.
pub const REGISTRY_AST_SKELETON_DOMAIN: &[u8] = b"truefill:registry:ast-skel:v1";
/// Hard AST node count ceiling preventing pathological expression trees (`256`).
pub const MAX_AST_NODES: usize = 256;
/// Default parameter quantization grid step (`1e-4`).
pub const DEFAULT_GRID_STEP: f64 = 1e-4;

/// Errors returned when rejecting invalid, oversized, or degenerate ASTs prior to trial claim.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CanonicalizeError {
    /// AST exceeded `MAX_AST_NODES` (`256`).
    #[error("AST node count {0} exceeds max_ast_nodes ({MAX_AST_NODES})")]
    TooManyNodes(usize),
    /// Non-finite floating-point literal (`NaN` or `±Inf`).
    #[error("non-finite numeric parameter in AST")]
    NonFiniteParam,
    /// Invalid quantization grid step (`<= 0` or non-finite).
    #[error("invalid quantization grid_step")]
    InvalidGridStep,
    /// Degenerate tautology (`A OR NOT A`) or contradiction (`A AND NOT A`) rejected so `global_n` never inflates.
    #[error("degenerate logical expression rejected: {0}")]
    DegenerateLogic(&'static str),
    /// Empty associative expression (`AND([])` / `OR([])` / `ADD([])` / `MUL([])`).
    #[error("empty associative expression")]
    EmptyComposite,
    /// CBOR serialization error.
    #[error("canonical CBOR encoding error: {0}")]
    CborEncode(String),
}

/// Comparison operator inside [`RegistryAst::Cmp`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CmpOp {
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `==`
    Eq,
    /// `!=`
    Ne,
}

impl CmpOp {
    const fn tag(self) -> &'static str {
        match self {
            Self::Lt => "lt",
            Self::Le => "le",
            Self::Gt => "gt",
            Self::Ge => "ge",
            Self::Eq => "eq",
            Self::Ne => "ne",
        }
    }
}

/// Strategy expression AST normalized across 7 passes before search registry fingerprinting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RegistryAst {
    /// Associative & commutative logical conjunction (`AND`).
    And(Vec<RegistryAst>),
    /// Associative & commutative logical disjunction (`OR`).
    Or(Vec<RegistryAst>),
    /// Logical negation (`NOT`).
    Not(Box<RegistryAst>),
    /// Associative & commutative arithmetic addition (`ADD`).
    Add(Vec<RegistryAst>),
    /// Associative & commutative arithmetic multiplication (`MUL`).
    Mul(Vec<RegistryAst>),
    /// Binary comparison (`lhs op rhs`).
    Cmp {
        /// Comparison operator.
        op: CmpOp,
        /// Left operand.
        lhs: Box<RegistryAst>,
        /// Right operand.
        rhs: Box<RegistryAst>,
    },
    /// Named causal indicator node (e.g. `EMA(20)`, `RSI(14)`).
    Indicator {
        /// Canonical indicator name (case-normalized).
        name: String,
        /// Lookback bar window (`>= 1`).
        window: u32,
        /// Auxiliary floating-point parameter (quantized on grid).
        param: f64,
    },
    /// Quantized numeric constant.
    ConstF64(f64),
    /// Boolean literal.
    BoolLit(bool),
    /// Non-semantic metadata annotation stripped in Pass 7 (`StripMetadataAndCanonicalCbor`).
    Meta {
        /// Arbitrary tag/comment ignored by canonical identity.
        tag: String,
        /// Wrapped semantic node.
        inner: Box<RegistryAst>,
    },
}

/// Output of the 7-pass deterministic AST normalizer.
#[derive(Clone, Debug, PartialEq)]
pub struct CanonicalizedAst {
    /// Normalized AST after all 7 passes.
    pub normalized: RegistryAst,
    /// RFC 8949 deterministic CBOR bytes.
    pub canonical_cbor: Vec<u8>,
    /// Domain-separated BLAKE3 digest (`"truefill:registry:ast:v1"`).
    pub canonical_ast_hash: [u8; 32],
    /// Parameter-stripped structural skeleton hash (`"truefill:registry:ast-skel:v1"`).
    pub ast_skeleton_hash: [u8; 32],
    /// Normalized node count (`<= 256`).
    pub node_count: usize,
}

/// Explicit RFC 8949 §4.2.1 bytewise deterministic CBOR key/value comparator.
#[must_use]
pub fn cmp_value_rfc8949(a: &CborValue, b: &CborValue) -> Ordering {
    let ba = encode_cbor_bytes(a);
    let bb = encode_cbor_bytes(b);
    ba.len().cmp(&bb.len()).then_with(|| ba.cmp(&bb))
}

fn encode_cbor_bytes(v: &CborValue) -> Vec<u8> {
    let mut out = Vec::new();
    let _ = ciborium::into_writer(v, &mut out);
    out
}

fn canonicalize_cbor_value(v: CborValue) -> CborValue {
    match v {
        CborValue::Array(items) => {
            CborValue::Array(items.into_iter().map(canonicalize_cbor_value).collect())
        }
        CborValue::Map(entries) => {
            let mut normalized: Vec<(CborValue, CborValue)> = entries
                .into_iter()
                .map(|(k, val)| (canonicalize_cbor_value(k), canonicalize_cbor_value(val)))
                .collect();
            normalized.sort_by(|(ka, _), (kb, _)| cmp_value_rfc8949(ka, kb));
            CborValue::Map(normalized)
        }
        CborValue::Float(f) => {
            let clean = if f == 0.0 { 0.0_f64 } else { f };
            CborValue::Float(clean)
        }
        other => other,
    }
}

/// Encode any `Serialize` value into strict RFC 8949 Deterministic CBOR bytes (canonical map key order).
pub fn encode_rfc8949_cbor<T: Serialize>(value: &T) -> Result<Vec<u8>, CanonicalizeError> {
    let raw =
        CborValue::serialized(value).map_err(|e| CanonicalizeError::CborEncode(e.to_string()))?;
    let canon = canonicalize_cbor_value(raw);
    let mut out = Vec::new();
    ciborium::into_writer(&canon, &mut out)
        .map_err(|e| CanonicalizeError::CborEncode(e.to_string()))?;
    Ok(out)
}

fn count_nodes(ast: &RegistryAst) -> usize {
    match ast {
        RegistryAst::And(v) | RegistryAst::Or(v) | RegistryAst::Add(v) | RegistryAst::Mul(v) => {
            1 + v.iter().map(count_nodes).sum::<usize>()
        }
        RegistryAst::Not(inner) => 1 + count_nodes(inner),
        RegistryAst::Cmp { lhs, rhs, .. } => 1 + count_nodes(lhs) + count_nodes(rhs),
        RegistryAst::Meta { inner, .. } => 1 + count_nodes(inner),
        RegistryAst::Indicator { .. } | RegistryAst::ConstF64(_) | RegistryAst::BoolLit(_) => 1,
    }
}

fn strip_metadata(ast: RegistryAst) -> RegistryAst {
    match ast {
        RegistryAst::Meta { inner, .. } => strip_metadata(*inner),
        RegistryAst::And(v) => RegistryAst::And(v.into_iter().map(strip_metadata).collect()),
        RegistryAst::Or(v) => RegistryAst::Or(v.into_iter().map(strip_metadata).collect()),
        RegistryAst::Add(v) => RegistryAst::Add(v.into_iter().map(strip_metadata).collect()),
        RegistryAst::Mul(v) => RegistryAst::Mul(v.into_iter().map(strip_metadata).collect()),
        RegistryAst::Not(inner) => RegistryAst::Not(Box::new(strip_metadata(*inner))),
        RegistryAst::Cmp { op, lhs, rhs } => RegistryAst::Cmp {
            op,
            lhs: Box::new(strip_metadata(*lhs)),
            rhs: Box::new(strip_metadata(*rhs)),
        },
        other => other,
    }
}

/// Pass 1: Flatten nested associative `AND`/`OR`/`ADD`/`MUL`.
fn pass1_flatten_associative(ast: RegistryAst) -> Result<RegistryAst, CanonicalizeError> {
    match ast {
        RegistryAst::And(items) => {
            let mut flat = Vec::new();
            for item in items {
                match pass1_flatten_associative(item)? {
                    RegistryAst::And(nested) => flat.extend(nested),
                    other => flat.push(other),
                }
            }
            if flat.is_empty() {
                return Err(CanonicalizeError::EmptyComposite);
            }
            if flat.len() == 1 {
                Ok(flat.swap_remove(0))
            } else {
                Ok(RegistryAst::And(flat))
            }
        }
        RegistryAst::Or(items) => {
            let mut flat = Vec::new();
            for item in items {
                match pass1_flatten_associative(item)? {
                    RegistryAst::Or(nested) => flat.extend(nested),
                    other => flat.push(other),
                }
            }
            if flat.is_empty() {
                return Err(CanonicalizeError::EmptyComposite);
            }
            if flat.len() == 1 {
                Ok(flat.swap_remove(0))
            } else {
                Ok(RegistryAst::Or(flat))
            }
        }
        RegistryAst::Add(items) => {
            let mut flat = Vec::new();
            for item in items {
                match pass1_flatten_associative(item)? {
                    RegistryAst::Add(nested) => flat.extend(nested),
                    other => flat.push(other),
                }
            }
            if flat.is_empty() {
                return Err(CanonicalizeError::EmptyComposite);
            }
            if flat.len() == 1 {
                Ok(flat.swap_remove(0))
            } else {
                Ok(RegistryAst::Add(flat))
            }
        }
        RegistryAst::Mul(items) => {
            let mut flat = Vec::new();
            for item in items {
                match pass1_flatten_associative(item)? {
                    RegistryAst::Mul(nested) => flat.extend(nested),
                    other => flat.push(other),
                }
            }
            if flat.is_empty() {
                return Err(CanonicalizeError::EmptyComposite);
            }
            if flat.len() == 1 {
                Ok(flat.swap_remove(0))
            } else {
                Ok(RegistryAst::Mul(flat))
            }
        }
        RegistryAst::Not(inner) => Ok(RegistryAst::Not(Box::new(pass1_flatten_associative(
            *inner,
        )?))),
        RegistryAst::Cmp { op, lhs, rhs } => Ok(RegistryAst::Cmp {
            op,
            lhs: Box::new(pass1_flatten_associative(*lhs)?),
            rhs: Box::new(pass1_flatten_associative(*rhs)?),
        }),
        RegistryAst::Meta { tag, inner } => Ok(RegistryAst::Meta {
            tag,
            inner: Box::new(pass1_flatten_associative(*inner)?),
        }),
        other => Ok(other),
    }
}

/// Pass 2: Eliminate double negations (`!!A -> A`) & dead boolean constants, rejecting
/// tautologies (`A OR NOT A`) and contradictions (`A AND NOT A`).
fn pass2_eliminate_double_neg_and_dead_const(
    ast: RegistryAst,
) -> Result<RegistryAst, CanonicalizeError> {
    match ast {
        RegistryAst::Not(inner) => match pass2_eliminate_double_neg_and_dead_const(*inner)? {
            RegistryAst::Not(double_inner) => Ok(*double_inner),
            RegistryAst::BoolLit(b) => Ok(RegistryAst::BoolLit(!b)),
            other => Ok(RegistryAst::Not(Box::new(other))),
        },
        RegistryAst::And(items) => {
            let mut kept = Vec::new();
            for item in items {
                match pass2_eliminate_double_neg_and_dead_const(item)? {
                    RegistryAst::BoolLit(false) => {
                        return Err(CanonicalizeError::DegenerateLogic(
                            "contradiction: AND contains false",
                        ));
                    }
                    RegistryAst::BoolLit(true) => {}
                    other => kept.push(other),
                }
            }
            if kept.is_empty() {
                return Err(CanonicalizeError::DegenerateLogic(
                    "tautology: AND reduced to true",
                ));
            }
            check_complementary_pair(&kept, "contradiction: A AND NOT A")?;
            if kept.len() == 1 {
                Ok(kept.swap_remove(0))
            } else {
                Ok(RegistryAst::And(kept))
            }
        }
        RegistryAst::Or(items) => {
            let mut kept = Vec::new();
            for item in items {
                match pass2_eliminate_double_neg_and_dead_const(item)? {
                    RegistryAst::BoolLit(true) => {
                        return Err(CanonicalizeError::DegenerateLogic(
                            "tautology: OR contains true",
                        ));
                    }
                    RegistryAst::BoolLit(false) => {}
                    other => kept.push(other),
                }
            }
            if kept.is_empty() {
                return Err(CanonicalizeError::DegenerateLogic(
                    "contradiction: OR reduced to false",
                ));
            }
            check_complementary_pair(&kept, "tautology: A OR NOT A")?;
            if kept.len() == 1 {
                Ok(kept.swap_remove(0))
            } else {
                Ok(RegistryAst::Or(kept))
            }
        }
        RegistryAst::Add(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(pass2_eliminate_double_neg_and_dead_const(item)?);
            }
            Ok(RegistryAst::Add(out))
        }
        RegistryAst::Mul(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(pass2_eliminate_double_neg_and_dead_const(item)?);
            }
            Ok(RegistryAst::Mul(out))
        }
        RegistryAst::Cmp { op, lhs, rhs } => Ok(RegistryAst::Cmp {
            op,
            lhs: Box::new(pass2_eliminate_double_neg_and_dead_const(*lhs)?),
            rhs: Box::new(pass2_eliminate_double_neg_and_dead_const(*rhs)?),
        }),
        RegistryAst::Meta { tag, inner } => Ok(RegistryAst::Meta {
            tag,
            inner: Box::new(pass2_eliminate_double_neg_and_dead_const(*inner)?),
        }),
        other => Ok(other),
    }
}

fn check_complementary_pair(
    items: &[RegistryAst],
    reason: &'static str,
) -> Result<(), CanonicalizeError> {
    for item in items {
        if let RegistryAst::Not(inner) = item
            && items.iter().any(|other| other == inner.as_ref())
        {
            return Err(CanonicalizeError::DegenerateLogic(reason));
        }
    }
    Ok(())
}

/// Pass 3: Normalize comparisons (`Gt -> Lt` swapped, `Ge -> Le` swapped, `Eq`/`Ne` canonicalized).
fn pass3_normalize_comparisons(ast: RegistryAst) -> RegistryAst {
    match ast {
        RegistryAst::Cmp { op, lhs, rhs } => {
            let l = pass3_normalize_comparisons(*lhs);
            let r = pass3_normalize_comparisons(*rhs);
            match op {
                CmpOp::Gt => RegistryAst::Cmp {
                    op: CmpOp::Lt,
                    lhs: Box::new(r),
                    rhs: Box::new(l),
                },
                CmpOp::Ge => RegistryAst::Cmp {
                    op: CmpOp::Le,
                    lhs: Box::new(r),
                    rhs: Box::new(l),
                },
                CmpOp::Lt | CmpOp::Le => RegistryAst::Cmp {
                    op,
                    lhs: Box::new(l),
                    rhs: Box::new(r),
                },
                CmpOp::Eq | CmpOp::Ne => {
                    let bl = ast_to_canonical_cbor_unchecked(&l, false);
                    let br = ast_to_canonical_cbor_unchecked(&r, false);
                    if bl <= br {
                        RegistryAst::Cmp {
                            op,
                            lhs: Box::new(l),
                            rhs: Box::new(r),
                        }
                    } else {
                        RegistryAst::Cmp {
                            op,
                            lhs: Box::new(r),
                            rhs: Box::new(l),
                        }
                    }
                }
            }
        }
        RegistryAst::And(v) => {
            RegistryAst::And(v.into_iter().map(pass3_normalize_comparisons).collect())
        }
        RegistryAst::Or(v) => {
            RegistryAst::Or(v.into_iter().map(pass3_normalize_comparisons).collect())
        }
        RegistryAst::Add(v) => {
            RegistryAst::Add(v.into_iter().map(pass3_normalize_comparisons).collect())
        }
        RegistryAst::Mul(v) => {
            RegistryAst::Mul(v.into_iter().map(pass3_normalize_comparisons).collect())
        }
        RegistryAst::Not(inner) => RegistryAst::Not(Box::new(pass3_normalize_comparisons(*inner))),
        RegistryAst::Meta { tag, inner } => RegistryAst::Meta {
            tag,
            inner: Box::new(pass3_normalize_comparisons(*inner)),
        },
        other => other,
    }
}

fn quantize_f64(val: f64, grid_step: f64) -> Result<f64, CanonicalizeError> {
    if !val.is_finite() {
        return Err(CanonicalizeError::NonFiniteParam);
    }
    let snapped = (val / grid_step).round() * grid_step;
    // Normalize -0.0 -> +0.0 and eliminate IEEE representation noise around quantized step.
    if snapped == 0.0 {
        Ok(0.0_f64)
    } else {
        Ok(snapped)
    }
}

/// Pass 4: Quantize all numeric parameters to `grid_step` and normalize `-0.0 -> +0.0`.
fn pass4_quantize_numeric_params(
    ast: RegistryAst,
    grid_step: f64,
) -> Result<RegistryAst, CanonicalizeError> {
    match ast {
        RegistryAst::ConstF64(v) => Ok(RegistryAst::ConstF64(quantize_f64(v, grid_step)?)),
        RegistryAst::Indicator {
            name,
            window,
            param,
        } => Ok(RegistryAst::Indicator {
            name: name.trim().to_ascii_lowercase(),
            window: window.max(1),
            param: quantize_f64(param, grid_step)?,
        }),
        RegistryAst::And(v) => Ok(RegistryAst::And(
            v.into_iter()
                .map(|x| pass4_quantize_numeric_params(x, grid_step))
                .collect::<Result<Vec<_>, _>>()?,
        )),
        RegistryAst::Or(v) => Ok(RegistryAst::Or(
            v.into_iter()
                .map(|x| pass4_quantize_numeric_params(x, grid_step))
                .collect::<Result<Vec<_>, _>>()?,
        )),
        RegistryAst::Add(v) => Ok(RegistryAst::Add(
            v.into_iter()
                .map(|x| pass4_quantize_numeric_params(x, grid_step))
                .collect::<Result<Vec<_>, _>>()?,
        )),
        RegistryAst::Mul(v) => Ok(RegistryAst::Mul(
            v.into_iter()
                .map(|x| pass4_quantize_numeric_params(x, grid_step))
                .collect::<Result<Vec<_>, _>>()?,
        )),
        RegistryAst::Not(inner) => Ok(RegistryAst::Not(Box::new(pass4_quantize_numeric_params(
            *inner, grid_step,
        )?))),
        RegistryAst::Cmp { op, lhs, rhs } => Ok(RegistryAst::Cmp {
            op,
            lhs: Box::new(pass4_quantize_numeric_params(*lhs, grid_step)?),
            rhs: Box::new(pass4_quantize_numeric_params(*rhs, grid_step)?),
        }),
        RegistryAst::Meta { tag, inner } => Ok(RegistryAst::Meta {
            tag,
            inner: Box::new(pass4_quantize_numeric_params(*inner, grid_step)?),
        }),
        RegistryAst::BoolLit(b) => Ok(RegistryAst::BoolLit(b)),
    }
}

/// Pass 5 & 6: Deduplicate idempotent operands (`A AND A -> A`, `A OR A -> A`) and sort all
/// commutative operands (`AND`, `OR`, `ADD`, `MUL`) lexicographically by canonical CBOR bytes.
fn pass5_6_dedup_and_sort_commutative(ast: RegistryAst) -> Result<RegistryAst, CanonicalizeError> {
    match ast {
        RegistryAst::And(items) => {
            let mut norm: Vec<(Vec<u8>, RegistryAst)> = Vec::with_capacity(items.len());
            for item in items {
                let n = pass5_6_dedup_and_sort_commutative(item)?;
                let key = ast_to_canonical_cbor_unchecked(&n, false);
                norm.push((key, n));
            }
            norm.sort_by(|(ka, _), (kb, _)| ka.cmp(kb));
            norm.dedup_by(|(ka, _), (kb, _)| ka == kb);
            let sorted: Vec<RegistryAst> = norm.into_iter().map(|(_, n)| n).collect();
            check_complementary_pair(&sorted, "contradiction: A AND NOT A")?;
            if sorted.len() == 1 {
                Ok(sorted
                    .into_iter()
                    .next()
                    .unwrap_or(RegistryAst::BoolLit(true)))
            } else {
                Ok(RegistryAst::And(sorted))
            }
        }
        RegistryAst::Or(items) => {
            let mut norm: Vec<(Vec<u8>, RegistryAst)> = Vec::with_capacity(items.len());
            for item in items {
                let n = pass5_6_dedup_and_sort_commutative(item)?;
                let key = ast_to_canonical_cbor_unchecked(&n, false);
                norm.push((key, n));
            }
            norm.sort_by(|(ka, _), (kb, _)| ka.cmp(kb));
            norm.dedup_by(|(ka, _), (kb, _)| ka == kb);
            let sorted: Vec<RegistryAst> = norm.into_iter().map(|(_, n)| n).collect();
            check_complementary_pair(&sorted, "tautology: A OR NOT A")?;
            if sorted.len() == 1 {
                Ok(sorted
                    .into_iter()
                    .next()
                    .unwrap_or(RegistryAst::BoolLit(false)))
            } else {
                Ok(RegistryAst::Or(sorted))
            }
        }
        RegistryAst::Add(items) => {
            let mut norm: Vec<(Vec<u8>, RegistryAst)> = Vec::with_capacity(items.len());
            for item in items {
                let n = pass5_6_dedup_and_sort_commutative(item)?;
                let key = ast_to_canonical_cbor_unchecked(&n, false);
                norm.push((key, n));
            }
            norm.sort_by(|(ka, _), (kb, _)| ka.cmp(kb));
            let sorted: Vec<RegistryAst> = norm.into_iter().map(|(_, n)| n).collect();
            Ok(RegistryAst::Add(sorted))
        }
        RegistryAst::Mul(items) => {
            let mut norm: Vec<(Vec<u8>, RegistryAst)> = Vec::with_capacity(items.len());
            for item in items {
                let n = pass5_6_dedup_and_sort_commutative(item)?;
                let key = ast_to_canonical_cbor_unchecked(&n, false);
                norm.push((key, n));
            }
            norm.sort_by(|(ka, _), (kb, _)| ka.cmp(kb));
            let sorted: Vec<RegistryAst> = norm.into_iter().map(|(_, n)| n).collect();
            Ok(RegistryAst::Mul(sorted))
        }
        RegistryAst::Not(inner) => Ok(RegistryAst::Not(Box::new(
            pass5_6_dedup_and_sort_commutative(*inner)?,
        ))),
        RegistryAst::Cmp { op, lhs, rhs } => {
            let l = pass5_6_dedup_and_sort_commutative(*lhs)?;
            let r = pass5_6_dedup_and_sort_commutative(*rhs)?;
            Ok(pass3_normalize_comparisons(RegistryAst::Cmp {
                op,
                lhs: Box::new(l),
                rhs: Box::new(r),
            }))
        }
        RegistryAst::Meta { tag, inner } => Ok(RegistryAst::Meta {
            tag,
            inner: Box::new(pass5_6_dedup_and_sort_commutative(*inner)?),
        }),
        other => Ok(other),
    }
}

fn ast_to_cbor_value(ast: &RegistryAst, skeleton: bool) -> CborValue {
    let entry = |k: &str, v: CborValue| (CborValue::Text(k.to_string()), v);
    let raw = match ast {
        RegistryAst::And(items) => CborValue::Map(vec![
            entry("k", CborValue::Text("and".to_string())),
            entry(
                "v",
                CborValue::Array(
                    items
                        .iter()
                        .map(|x| ast_to_cbor_value(x, skeleton))
                        .collect(),
                ),
            ),
        ]),
        RegistryAst::Or(items) => CborValue::Map(vec![
            entry("k", CborValue::Text("or".to_string())),
            entry(
                "v",
                CborValue::Array(
                    items
                        .iter()
                        .map(|x| ast_to_cbor_value(x, skeleton))
                        .collect(),
                ),
            ),
        ]),
        RegistryAst::Not(inner) => CborValue::Map(vec![
            entry("k", CborValue::Text("not".to_string())),
            entry("v", ast_to_cbor_value(inner, skeleton)),
        ]),
        RegistryAst::Add(items) => CborValue::Map(vec![
            entry("k", CborValue::Text("add".to_string())),
            entry(
                "v",
                CborValue::Array(
                    items
                        .iter()
                        .map(|x| ast_to_cbor_value(x, skeleton))
                        .collect(),
                ),
            ),
        ]),
        RegistryAst::Mul(items) => CborValue::Map(vec![
            entry("k", CborValue::Text("mul".to_string())),
            entry(
                "v",
                CborValue::Array(
                    items
                        .iter()
                        .map(|x| ast_to_cbor_value(x, skeleton))
                        .collect(),
                ),
            ),
        ]),
        RegistryAst::Cmp { op, lhs, rhs } => CborValue::Map(vec![
            entry("k", CborValue::Text("cmp".to_string())),
            entry("op", CborValue::Text(op.tag().to_string())),
            entry("l", ast_to_cbor_value(lhs, skeleton)),
            entry("r", ast_to_cbor_value(rhs, skeleton)),
        ]),
        RegistryAst::Indicator {
            name,
            window,
            param,
        } => {
            if skeleton {
                CborValue::Map(vec![
                    entry("k", CborValue::Text("ind".to_string())),
                    entry("n", CborValue::Text(name.clone())),
                ])
            } else {
                CborValue::Map(vec![
                    entry("k", CborValue::Text("ind".to_string())),
                    entry("n", CborValue::Text(name.clone())),
                    entry("p", CborValue::Float(*param)),
                    entry("w", CborValue::Integer((*window).into())),
                ])
            }
        }
        RegistryAst::ConstF64(v) => {
            if skeleton {
                CborValue::Map(vec![entry("k", CborValue::Text("lit".to_string()))])
            } else {
                CborValue::Map(vec![
                    entry("k", CborValue::Text("lit".to_string())),
                    entry("v", CborValue::Float(*v)),
                ])
            }
        }
        RegistryAst::BoolLit(b) => CborValue::Map(vec![
            entry("k", CborValue::Text("bool".to_string())),
            entry("v", CborValue::Bool(*b)),
        ]),
        RegistryAst::Meta { inner, .. } => ast_to_cbor_value(inner, skeleton),
    };
    canonicalize_cbor_value(raw)
}

fn ast_to_canonical_cbor_unchecked(ast: &RegistryAst, skeleton: bool) -> Vec<u8> {
    let val = ast_to_cbor_value(ast, skeleton);
    encode_cbor_bytes(&val)
}

/// Execute all 7 deterministic canonicalization passes over `ast` and compute RFC 8949 CBOR +
/// domain-separated BLAKE3 `canonical_ast_hash` & `ast_skeleton_hash`.
pub fn canonicalize_ast(
    ast: RegistryAst,
    grid_step: f64,
) -> Result<CanonicalizedAst, CanonicalizeError> {
    if !grid_step.is_finite() || grid_step <= 0.0 {
        return Err(CanonicalizeError::InvalidGridStep);
    }
    let raw_nodes = count_nodes(&ast);
    if raw_nodes > MAX_AST_NODES {
        return Err(CanonicalizeError::TooManyNodes(raw_nodes));
    }

    // Strip non-semantic metadata wrappers so algebraic equivalence sees identical nodes across passes.
    let stripped = strip_metadata(ast);
    // Pass 1: FlattenAssociative
    let p1 = pass1_flatten_associative(stripped)?;
    // Pass 2: EliminateDoubleNegAndDeadConst
    let p2 = pass2_eliminate_double_neg_and_dead_const(p1)?;
    // Pass 3: NormalizeComparisons
    let p3 = pass3_normalize_comparisons(p2);
    // Pass 4: QuantizeNumericParams
    let p4 = pass4_quantize_numeric_params(p3, grid_step)?;
    // Pass 5 & 6: DeduplicateIdempotentOperands + SortCommutativeOperands
    let p6 = pass5_6_dedup_and_sort_commutative(p4)?;

    if matches!(p6, RegistryAst::BoolLit(_)) {
        return Err(CanonicalizeError::DegenerateLogic(
            "top-level boolean constant rejected",
        ));
    }
    let node_count = count_nodes(&p6);
    if node_count > MAX_AST_NODES {
        return Err(CanonicalizeError::TooManyNodes(node_count));
    }

    // Pass 7: StripMetadataAndCanonicalCbor + BLAKE3 domain-separated hashes.
    let cbor_val = ast_to_cbor_value(&p6, false);
    let mut canonical_cbor = Vec::new();
    ciborium::into_writer(&cbor_val, &mut canonical_cbor)
        .map_err(|e| CanonicalizeError::CborEncode(e.to_string()))?;

    let skel_val = ast_to_cbor_value(&p6, true);
    let mut skel_cbor = Vec::new();
    ciborium::into_writer(&skel_val, &mut skel_cbor)
        .map_err(|e| CanonicalizeError::CborEncode(e.to_string()))?;

    let mut h_ast = blake3::Hasher::new();
    h_ast.update(REGISTRY_AST_DOMAIN);
    h_ast.update(&canonical_cbor);
    let canonical_ast_hash = *h_ast.finalize().as_bytes();

    let mut h_skel = blake3::Hasher::new();
    h_skel.update(REGISTRY_AST_SKELETON_DOMAIN);
    h_skel.update(&skel_cbor);
    let ast_skeleton_hash = *h_skel.finalize().as_bytes();

    Ok(CanonicalizedAst {
        normalized: p6,
        canonical_cbor,
        canonical_ast_hash,
        ast_skeleton_hash,
        node_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn ind(name: &str, window: u32, param: f64) -> RegistryAst {
        RegistryAst::Indicator {
            name: name.to_string(),
            window,
            param,
        }
    }

    #[test]
    fn seven_pass_normalizer_equates_shuffled_ast_and_rejects_tautology_contradiction_and_oversize()
    {
        // Equivalent form A: (EMA(20) > 100.0) AND (RSI(14) < 30.0)
        let a = RegistryAst::And(vec![
            RegistryAst::Cmp {
                op: CmpOp::Gt,
                lhs: Box::new(ind("EMA", 20, -0.0)),
                rhs: Box::new(RegistryAst::ConstF64(100.00001)),
            },
            RegistryAst::Cmp {
                op: CmpOp::Lt,
                lhs: Box::new(ind("rsi", 14, 0.0)),
                rhs: Box::new(RegistryAst::ConstF64(30.0)),
            },
        ]);

        // Equivalent form B: wrapped metadata + double negation + swapped operands + duplicate operand + nested AND!
        let b = RegistryAst::Meta {
            tag: "llm-comment-v2".to_string(),
            inner: Box::new(RegistryAst::And(vec![
                RegistryAst::Not(Box::new(RegistryAst::Not(Box::new(RegistryAst::Cmp {
                    op: CmpOp::Gt,
                    lhs: Box::new(RegistryAst::ConstF64(30.0)),
                    rhs: Box::new(ind("RSI", 14, -0.0)),
                })))),
                RegistryAst::And(vec![
                    RegistryAst::Cmp {
                        op: CmpOp::Lt,
                        lhs: Box::new(RegistryAst::ConstF64(100.0)),
                        rhs: Box::new(ind("ema", 20, 0.0)),
                    },
                    RegistryAst::Cmp {
                        op: CmpOp::Lt,
                        lhs: Box::new(RegistryAst::ConstF64(100.0)),
                        rhs: Box::new(ind("EMA", 20, 0.0)),
                    },
                ]),
            ])),
        };

        let ca = canonicalize_ast(a, DEFAULT_GRID_STEP).expect("canon a");
        let cb = canonicalize_ast(b, DEFAULT_GRID_STEP).expect("canon b");
        assert_eq!(ca.canonical_ast_hash, cb.canonical_ast_hash);
        assert_eq!(ca.canonical_cbor, cb.canonical_cbor);
        assert_eq!(ca.ast_skeleton_hash, cb.ast_skeleton_hash);

        // Reject tautology A OR NOT A
        let leaf = RegistryAst::Cmp {
            op: CmpOp::Lt,
            lhs: Box::new(ind("rsi", 14, 0.0)),
            rhs: Box::new(RegistryAst::ConstF64(30.0)),
        };
        let taut = RegistryAst::Or(vec![leaf.clone(), RegistryAst::Not(Box::new(leaf.clone()))]);
        assert!(matches!(
            canonicalize_ast(taut, DEFAULT_GRID_STEP),
            Err(CanonicalizeError::DegenerateLogic(_))
        ));

        // Reject contradiction A AND NOT A
        let contra = RegistryAst::And(vec![leaf.clone(), RegistryAst::Not(Box::new(leaf))]);
        assert!(matches!(
            canonicalize_ast(contra, DEFAULT_GRID_STEP),
            Err(CanonicalizeError::DegenerateLogic(_))
        ));

        // Reject > 256 nodes
        let big = RegistryAst::And(
            (0..260)
                .map(|i| RegistryAst::Cmp {
                    op: CmpOp::Lt,
                    lhs: Box::new(ind("ema", i + 1, 0.0)),
                    rhs: Box::new(RegistryAst::ConstF64(f64::from(i))),
                })
                .collect(),
        );
        assert!(matches!(
            canonicalize_ast(big, DEFAULT_GRID_STEP),
            Err(CanonicalizeError::TooManyNodes(_))
        ));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(5_000))]
        #[test]
        fn proptest_5000_equivalent_ast_permutations_hash_identically(
            w1 in 2u32..100,
            w2 in 2u32..100,
            v1 in -500i32..500,
            v2 in -500i32..500,
            flip_order in any::<bool>(),
            wrap_double_neg in any::<bool>(),
            dup_left in any::<bool>(),
        ) {
            let f1 = f64::from(v1) * 0.25;
            let f2 = f64::from(v2) * 0.25;
            let c1 = RegistryAst::Cmp {
                op: CmpOp::Lt,
                lhs: Box::new(ind("ema", w1, 0.0)),
                rhs: Box::new(RegistryAst::ConstF64(f1)),
            };
            let c2 = RegistryAst::Cmp {
                op: CmpOp::Gt,
                lhs: Box::new(ind("rsi", w2, 0.0)),
                rhs: Box::new(RegistryAst::ConstF64(f2)),
            };
            let base = RegistryAst::And(vec![c1.clone(), c2.clone()]);

            let mut perm_c2 = RegistryAst::Cmp {
                op: CmpOp::Lt,
                lhs: Box::new(RegistryAst::ConstF64(f2)),
                rhs: Box::new(ind("RSI", w2, -0.0)),
            };
            if wrap_double_neg {
                perm_c2 = RegistryAst::Not(Box::new(RegistryAst::Not(Box::new(perm_c2))));
            }
            let mut items = if flip_order {
                vec![perm_c2, c1.clone()]
            } else {
                vec![c1.clone(), perm_c2]
            };
            if dup_left {
                items.push(RegistryAst::Meta {
                    tag: "dup".to_string(),
                    inner: Box::new(c1),
                });
            }
            let permuted = RegistryAst::And(items);

            let h1 = canonicalize_ast(base, DEFAULT_GRID_STEP).expect("base").canonical_ast_hash;
            let h2 = canonicalize_ast(permuted, DEFAULT_GRID_STEP).expect("perm").canonical_ast_hash;
            prop_assert_eq!(h1, h2);
        }
    }
}
