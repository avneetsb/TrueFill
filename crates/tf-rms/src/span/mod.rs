//! C03 exchange SPAN parser, calibration fallback, 16-scenario portfolio calculator, and
//! incremental hedge-close margin guard (`tf-p2-f2-t2..t4`).

/// 16-scenario SPAN + Exposure margin portfolio calculator.
pub mod calculator;
/// 2-stage stale-SPAN fallback + 3-broker basket calibration & `LiveBrokerAccountState` freshness.
pub mod calibration;
/// Incremental post-trade margin & `HedgeCloseViolatesMargin` guard.
pub mod incremental;
/// Streaming `< 20 MB` RAM `.spn.zip` XML parser.
pub mod parser;
