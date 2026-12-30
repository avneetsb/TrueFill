//! Smart execution primitives (`tf-p2-f1-t3`):
//! `PlaceSmartOrder`, freeze-qty `SplitOrder`, ATM/ITM/OTM `OptionsOrder`,
//! `HedgeFirstBasket` integer-floor scaler, and server-side OCO/Bracket/Trailing-SL synthetics.

/// Tier-1 long hedge-first basket scaler & short-first `CloseAll`.
pub mod basket;
/// Exact integer ATM/ITM/OTM option strike resolver.
pub mod options;
/// Target-position `PlaceSmartOrder` planner with CNC holdings & lot-size checks.
pub mod smart;
/// Freeze-quantity deterministic order slicer with pace timers.
pub mod split;
/// Server-side gap-safe OCO / Bracket / Trailing-SL synthetic manager.
pub mod synthetic;
