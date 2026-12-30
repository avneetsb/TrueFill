//! Safe macOS QoS thread pinning (`tf-p3-f1-t4`) protecting P-core latency-critical lanes
//! (`0x21` UserInteractive) from E-core background research sweeps (`0x11` Utility).

use crate::AppleSysError;

/// Role code `1` -> macOS `QOS_CLASS_USER_INTERACTIVE` (`0x21`, P-core live trading/watchdog).
pub const QOS_ROLE_USER_INTERACTIVE: u8 = 1;
/// Role code `2` -> macOS `QOS_CLASS_USER_INITIATED` (`0x19`, interactive UI/API queries).
pub const QOS_ROLE_USER_INITIATED: u8 = 2;
/// Role code `3` -> macOS `QOS_CLASS_UTILITY` (`0x11`, E-core C11 Lane 3 research sweeps).
pub const QOS_ROLE_UTILITY: u8 = 3;

/// Exact macOS `qos_class_t` numeric value for `QOS_CLASS_USER_INTERACTIVE`.
pub const MACOS_QOS_CLASS_USER_INTERACTIVE: u32 = 0x21;
/// Exact macOS `qos_class_t` numeric value for `QOS_CLASS_USER_INITIATED`.
pub const MACOS_QOS_CLASS_USER_INITIATED: u32 = 0x19;
/// Exact macOS `qos_class_t` numeric value for `QOS_CLASS_UTILITY`.
pub const MACOS_QOS_CLASS_UTILITY: u32 = 0x11;

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
unsafe extern "C" {
    fn pthread_set_qos_class_self_np(
        qos_class: u32,
        relative_priority: core::ffi::c_int,
    ) -> core::ffi::c_int;
}

/// Map primitive role code (`1..=3`) to exact macOS `qos_class_t` constant.
pub const fn map_role_to_macos_qos(role_code: u8) -> Result<u32, AppleSysError> {
    match role_code {
        QOS_ROLE_USER_INTERACTIVE => Ok(MACOS_QOS_CLASS_USER_INTERACTIVE),
        QOS_ROLE_USER_INITIATED => Ok(MACOS_QOS_CLASS_USER_INITIATED),
        QOS_ROLE_UTILITY => Ok(MACOS_QOS_CLASS_UTILITY),
        _ => Err(AppleSysError::InvalidQosRole(role_code)),
    }
}

/// Pin the calling OS thread to the requested Apple Silicon QoS class (`1=0x21`, `2=0x19`, `3=0x11`).
/// Compiles as a validated safe `Ok(())` no-op on Linux CI.
pub fn pin_current_thread_qos(role_code: u8) -> Result<(), AppleSysError> {
    let class = map_role_to_macos_qos(role_code)?;

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        // SAFETY: `pthread_set_qos_class_self_np` operates strictly on the calling OS thread with
        // scalar integer arguments (no pointers, no memory side effects).
        let rc = unsafe { pthread_set_qos_class_self_np(class, 0) };
        if rc != 0 {
            return Err(AppleSysError::QosPinFailed(rc));
        }
    }

    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    {
        let _ = class;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qos_pinning_maps_exact_classes_and_rejects_invalid_role() {
        assert_eq!(map_role_to_macos_qos(1), Ok(0x21));
        assert_eq!(map_role_to_macos_qos(2), Ok(0x19));
        assert_eq!(map_role_to_macos_qos(3), Ok(0x11));
        assert_eq!(
            map_role_to_macos_qos(99),
            Err(AppleSysError::InvalidQosRole(99))
        );

        pin_current_thread_qos(QOS_ROLE_USER_INTERACTIVE).expect("pin interactive");
        pin_current_thread_qos(QOS_ROLE_USER_INITIATED).expect("pin initiated");
        pin_current_thread_qos(QOS_ROLE_UTILITY).expect("pin utility");
        assert!(pin_current_thread_qos(0).is_err());
    }
}
