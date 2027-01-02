//! Port 53 policy for a single Windows TUN. Remember each successful
//! operation separately, so retrying one never opens a gap in the other.
use std::time::{Duration, Instant};

const RETRY: Duration = Duration::from_secs(5);

pub(super) struct DnsGuard<F> {
    pub(super) luid: u64,
    filter: Option<F>,
    adapter: Option<bool>,
    requested: bool,
    retry: Option<Instant>,
    error: Option<String>,
}

impl<F> DnsGuard<F> {
    pub(super) fn new(luid: u64) -> Self {
        Self {
            luid,
            filter: None,
            adapter: Some(false),
            requested: false,
            retry: None,
            error: None,
        }
    }

    /// Called from the engine heartbeat and immediately after a settings change.
    pub(super) fn update(
        &mut self,
        enabled: bool,
        now: Instant,
        install: impl FnOnce(u64) -> Result<F, String>,
        set_adapter: impl FnOnce(bool) -> Result<(), String>,
    ) -> Option<&str> {
        if enabled == self.requested && self.retry.is_none_or(|at| now < at) {
            return self.error.as_deref();
        }
        self.requested = enabled;
        let mut errors = Vec::new();
        if enabled && self.filter.is_none() {
            match install(self.luid) {
                Ok(filter) => self.filter = Some(filter),
                Err(why) => errors.push(why),
            }
        }
        if self.adapter != Some(enabled) {
            self.adapter = match set_adapter(enabled) {
                Ok(()) => Some(enabled),
                Err(why) => {
                    // A failed OS call may have applied part of the change.
                    errors.push(why);
                    None
                }
            };
        }
        if !enabled {
            self.filter = None;
        }
        self.retry = (!errors.is_empty()).then(|| now + RETRY);
        self.error = (!errors.is_empty()).then(|| errors.join(" · "));
        self.error.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wfp_retries_without_resetting_the_adapter() {
        let mut guard = DnsGuard::new(42);
        let now = Instant::now();
        assert_eq!(
            guard.update(
                true,
                now,
                |_| Err("WFP".into()),
                |on| {
                    assert!(on);
                    Ok(())
                }
            ),
            Some("WFP")
        );
        assert_eq!(
            guard.update(true, now, |_| unreachable!(), |_| unreachable!()),
            Some("WFP")
        );
        assert_eq!(
            guard.update(true, now + RETRY, Ok, |_| unreachable!()),
            None
        );
        assert_eq!(guard.filter, Some(42));
        assert_eq!(
            guard.update(
                true,
                now + RETRY * 2,
                |_| unreachable!(),
                |_| unreachable!()
            ),
            None
        );
    }

    #[test]
    fn adapter_retries_keep_the_filter_and_honor_disable_immediately() {
        let mut guard = DnsGuard::new(7);
        let now = Instant::now();
        assert!(
            guard
                .update(true, now, Ok, |_| Err("adapter".into()))
                .is_some()
        );
        assert_eq!(guard.filter, Some(7));
        assert!(
            guard
                .update(
                    true,
                    now + RETRY,
                    |_| unreachable!(),
                    |_| Err("again".into())
                )
                .is_some()
        );
        assert_eq!(guard.filter, Some(7));
        assert!(
            guard
                .update(
                    false,
                    now + RETRY,
                    |_| unreachable!(),
                    |on| {
                        assert!(!on);
                        Err("reset".into())
                    }
                )
                .is_some()
        );
        assert!(guard.filter.is_none());
        assert_eq!(
            guard.update(
                false,
                now + RETRY * 2,
                |_| unreachable!(),
                |on| {
                    assert!(!on);
                    Ok(())
                }
            ),
            None
        );
        assert_eq!(guard.adapter, Some(false));
    }
}
