use std::time::Duration;

use tokio::time::{Instant, sleep_until};

const MIN_GAP: Duration = Duration::from_secs(3);

/// Held under the host mutex from admission through the last response byte.
/// Never reserve future slots: a stalled task must not cause a burst on wakeup.
#[derive(Default)]
pub struct Limiter {
    last: Option<Instant>,
    delay: Duration,
}

impl Limiter {
    pub fn respect(&mut self, delay: Duration) {
        // Keep the most conservative observed delay across ports and schemes.
        self.delay = self.delay.max(delay);
    }

    /// Leave a long cooldown for a later tick instead of stalling every venue.
    pub async fn admit(&mut self) -> bool {
        if let Some(last) = self.last {
            let next = last + self.delay.max(MIN_GAP);
            if next.saturating_duration_since(Instant::now()) > Duration::from_secs(60) {
                return false;
            }
            sleep_until(next).await;
        }
        // Count even a failed or cancelled send.
        self.mark_now();
        true
    }

    pub fn mark_now(&mut self) {
        self.last = Some(Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn spaces_requests_and_applies_new_delay_to_previous_send() {
        let mut limiter = Limiter::default();
        let start = Instant::now();
        assert!(limiter.admit().await);
        assert_eq!(start.elapsed(), Duration::ZERO);
        limiter.respect(Duration::from_millis(500));
        assert!(limiter.admit().await);
        assert_eq!(start.elapsed(), MIN_GAP);
        limiter.respect(Duration::from_millis(7300));
        assert!(limiter.admit().await);
        assert_eq!(start.elapsed(), MIN_GAP + Duration::from_millis(7300));
        limiter.respect(Duration::from_secs(300));
        assert!(!limiter.admit().await);
        tokio::time::advance(Duration::from_secs(300)).await;
        assert!(limiter.admit().await);
    }
}
