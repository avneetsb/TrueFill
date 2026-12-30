//! Automated SSRF-hardened external exchange/broker/regulatory updaters (`14` base sources in
//! `tf-p1-f7` + `4` NSE/BSE/MCX/SEBI circular watchers in `tf-p1-f14-t5` = `18` updaters total).

pub mod bhavcopy;
pub mod circular_watchers;
pub mod reference;
pub mod regulatory;
pub mod risk_masters;

pub use crate::http_guard;
