//! Zero-allocation broker WebSocket binary adapters (`Dhan=1`, `Zerodha=2`, `Fyers=3`).

pub mod dhan;
#[cfg(feature = "broker-fyers")]
pub mod fyers;
pub mod zerodha;
