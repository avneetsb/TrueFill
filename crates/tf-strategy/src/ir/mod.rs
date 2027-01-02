//! Typed dimensional `StrategyIr` EBNF AST, unit-inference checker, direct Search Registry CBOR
//! canonicalizer bridge, and zero-allocation `[VmOp; 64]` stack-VM evaluator (`tf-p3-f4-t3`).

/// Formal `StrategyIr` AST types & feature dimension catalog.
pub mod ast;
/// Direct bridge to `tf_ledger::registry::canonicalize::canonicalize_ast`.
pub mod canonicalize;
/// Zero-allocation `[VmOp; 64]` stack-VM compiler and evaluator (`< 15 µs`).
pub mod eval;
/// Formal `DimType` unit-inference checker (`0` false accepts).
pub mod typecheck;
