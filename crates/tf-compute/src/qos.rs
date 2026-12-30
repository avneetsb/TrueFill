//! Safe domain QoS role pinning delegating to `tf-sys-apple` (`tf-p3-f2-t2`).

use serde::{Deserialize, Serialize};
use tf_sys_apple::{
    QOS_ROLE_USER_INITIATED, QOS_ROLE_USER_INTERACTIVE, QOS_ROLE_UTILITY, pin_current_thread_qos,
};

use crate::backend::ComputeError;

/// Domain thread QoS class protecting latency-critical trading/watchdog P-cores from background
/// research E-core sweeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ThreadQosRole {
    /// P-core highest priority (`0x21`, C09 live kernel, C01 WS aggregator, C19 watchdog).
    UserInteractive,
    /// Interactive priority (`0x19`, API gateway queries & UI analytics).
    UserInitiated,
    /// E-core background priority (`0x11`, C11 Lane 3 research / backtest sweeps).
    UtilityEcore,
}

impl ThreadQosRole {
    /// Primitive role code passed across the `tf-sys-apple` FFI boundary.
    #[must_use]
    pub const fn role_code(self) -> u8 {
        match self {
            Self::UserInteractive => QOS_ROLE_USER_INTERACTIVE,
            Self::UserInitiated => QOS_ROLE_USER_INITIATED,
            Self::UtilityEcore => QOS_ROLE_UTILITY,
        }
    }
}

/// Pin the current OS thread to `role` via `tf-sys-apple` (no-op on Linux CI).
pub fn pin_thread_qos(role: ThreadQosRole) -> Result<(), ComputeError> {
    pin_current_thread_qos(role.role_code()).map_err(|e| ComputeError::Qos(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_all_three_qos_roles() {
        pin_thread_qos(ThreadQosRole::UserInteractive).expect("interactive");
        pin_thread_qos(ThreadQosRole::UserInitiated).expect("initiated");
        pin_thread_qos(ThreadQosRole::UtilityEcore).expect("utility");
    }
}
