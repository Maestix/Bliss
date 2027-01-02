//! Portable DNS preferences. URLs may contain private account identifiers.
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Doh {
    pub enabled: bool,
    pub provider: String,
    pub proxy: bool,
    pub fallback: bool,
    pub log: bool,
    pub custom: String,
    pub ip: String,
    pub blocked: String,
    pub local_domains: String,
    pub local_url: String,
    pub local_ip: String,
    pub vpn: bool,
}
impl Default for Doh {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: "cloudflare".into(),
            proxy: true,
            fallback: false,
            log: false,
            custom: String::new(),
            ip: String::new(),
            blocked: String::new(),
            local_domains: String::new(),
            local_url: String::new(),
            local_ip: String::new(),
            vpn: true,
        }
    }
}
impl Doh {
    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}
impl std::fmt::Debug for Doh {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Doh")
            .field("enabled", &self.enabled)
            .field("proxy", &self.proxy)
            .finish_non_exhaustive()
    }
}
