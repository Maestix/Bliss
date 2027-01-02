//! The filters belong to one dynamic WFP session. Closing it also rolls
//! back a partially installed policy if any layer rejected its filter.
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WindowsFilteringPlatform::*;
use windows::Win32::System::Rpc::RPC_C_AUTHN_WINNT;
use windows::core::{PCWSTR, PWSTR};

#[derive(Default)]
pub struct Block(HANDLE);

impl Drop for Block {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // SAFETY: this session is owned solely by this guard.
            unsafe { FwpmEngineClose0(self.0) };
        }
    }
}

struct AppId(*mut FWP_BYTE_BLOB);

impl Drop for AppId {
    fn drop(&mut self) {
        // SAFETY: allocated by FwpmGetAppIdFromFileName0.
        unsafe { FwpmFreeMemory0(&mut self.0.cast()) };
    }
}

fn check(code: u32) -> Result<(), String> {
    match code {
        0 => Ok(()),
        5 => Err("Запустите Bliss от имени администратора".into()),
        _ => Err(format!("Ошибка фильтра Windows (0x{code:08X})")),
    }
}

impl Block {
    pub fn install(engine: &Path) -> Result<Self, String> {
        Self::install_policy(engine, None)
    }

    // Limit new outbound DNS connections to the Bliss adapter. Bliss
    // itself still needs to reach a work VPN's private DNS by that VPN.
    pub fn dns(luid: u64) -> Result<Self, String> {
        Self::install_policy(
            &std::env::current_exe().map_err(|e| e.to_string())?,
            Some(luid),
        )
    }

    fn install_policy(engine: &Path, mut dns_luid: Option<u64>) -> Result<Self, String> {
        let path = std::path::absolute(engine).map_err(|e| e.to_string())?;
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut guard = Self::default();
        let session = FWPM_SESSION0 {
            flags: FWPM_SESSION_FLAG_DYNAMIC,
            txnWaitTimeoutInMSec: 1500,
            ..Default::default()
        };
        let mut id = std::ptr::null_mut();
        // SAFETY: the nul-terminated path and session outlive these calls.
        unsafe {
            check(FwpmEngineOpen0(
                PCWSTR::null(),
                RPC_C_AUTHN_WINNT,
                None,
                Some(&session),
                &mut guard.0,
            ))?;
            check(FwpmGetAppIdFromFileName0(PCWSTR(path.as_ptr()), &mut id))?;
        }
        let id = AppId(id);
        // Local SOCKS must still work. Only the engine may reach the
        // network to re-establish the tunnel and carry the recovery probe.
        let mut conditions = vec![
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_ALE_APP_ID,
                matchType: FWP_MATCH_NOT_EQUAL,
                conditionValue: FWP_CONDITION_VALUE0 {
                    r#type: FWP_BYTE_BLOB_TYPE,
                    Anonymous: FWP_CONDITION_VALUE0_0 { byteBlob: id.0 },
                },
            },
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_FLAGS,
                matchType: FWP_MATCH_FLAGS_NONE_SET,
                conditionValue: FWP_CONDITION_VALUE0 {
                    r#type: FWP_UINT32,
                    Anonymous: FWP_CONDITION_VALUE0_0 {
                        uint32: FWP_CONDITION_FLAG_IS_LOOPBACK,
                    },
                },
            },
        ];
        let title = if let Some(luid) = dns_luid.as_mut() {
            conditions.push(FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_REMOTE_PORT,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: FWP_CONDITION_VALUE0 {
                    r#type: FWP_UINT16,
                    Anonymous: FWP_CONDITION_VALUE0_0 { uint16: 53 },
                },
            });
            conditions.push(FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_LOCAL_INTERFACE,
                matchType: FWP_MATCH_NOT_EQUAL,
                conditionValue: FWP_CONDITION_VALUE0 {
                    r#type: FWP_UINT64,
                    Anonymous: FWP_CONDITION_VALUE0_0 { uint64: luid },
                },
            });
            "Bliss DNS"
        } else {
            "Bliss Kill Switch"
        };
        let mut name: Vec<u16> = title.encode_utf16().chain([0]).collect();
        let display = FWPM_DISPLAY_DATA0 {
            name: PWSTR(name.as_mut_ptr()),
            ..Default::default()
        };
        let sublayer = FWPM_SUBLAYER0 {
            subLayerKey: windows::core::GUID::new().map_err(|e| e.to_string())?,
            displayData: display,
            weight: u16::MAX,
            ..Default::default()
        };
        // SAFETY: WFP copies the display name, conditions and blob during
        // each add. All are alive through commit, as is the session handle.
        unsafe {
            check(FwpmTransactionBegin0(guard.0, 0))?;
            check(FwpmSubLayerAdd0(guard.0, &sublayer, None))?;
            for layer in [
                FWPM_LAYER_ALE_AUTH_CONNECT_V4,
                FWPM_LAYER_ALE_AUTH_CONNECT_V6,
                FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4,
                FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6,
            ] {
                if dns_luid.is_some()
                    && (layer == FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4
                        || layer == FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6)
                {
                    continue;
                }
                let filter = FWPM_FILTER0 {
                    displayData: display,
                    layerKey: layer,
                    subLayerKey: sublayer.subLayerKey,
                    numFilterConditions: conditions.len() as u32,
                    filterCondition: conditions.as_mut_ptr(),
                    action: FWPM_ACTION0 {
                        r#type: FWP_ACTION_BLOCK,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                check(FwpmFilterAdd0(guard.0, &filter, None, None))?;
            }
            check(FwpmTransactionCommit0(guard.0))?;
        }
        Ok(guard)
    }
}
