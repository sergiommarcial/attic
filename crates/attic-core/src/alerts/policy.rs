//! When a notification is due, and what it says.

use crate::kernel::{Config, human};

const DAY: i64 = 86_400;

/// Whether a notification is due: the total that could be freed reaches
/// the threshold, has grown by at least the threshold since the last one
/// (`last` = its total and time), and the daily cap allows it.
pub fn should_notify(total: u64, last: Option<(u64, i64)>, now: i64, cfg: &Config) -> bool {
    if cfg.notify_max_per_day == 0 || total < cfg.notify_threshold {
        return false;
    }
    match last {
        None => true,
        Some((last_total, at)) => {
            now - at >= DAY / i64::from(cfg.notify_max_per_day)
                && total >= last_total.saturating_add(cfg.notify_threshold)
        }
    }
}

/// The notification's body.
pub fn message(total: u64) -> String {
    format!(
        "About {} could be freed. Run attic to review.",
        human(total)
    )
}

/// The baseline to lower to when a cleanup brought `total` below the one of
/// the last notification (`last` = its total and time), so the next
/// notification is measured from what is left.
pub fn lowered_baseline(total: u64, last: Option<(u64, i64)>) -> Option<u64> {
    last.filter(|&(last_total, _)| total < last_total)
        .map(|_| total)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1_000_000_000;
    const DAY: i64 = 86_400;

    #[test]
    fn first_notification_at_threshold() {
        let cfg = Config::default();
        assert!(!should_notify(4_900_000_000, None, 0, &cfg));
        assert!(should_notify(5 * GB, None, 0, &cfg));
    }

    #[test]
    fn needs_growth_since_last() {
        let cfg = Config::default();
        let last = Some((10 * GB, 0));
        assert!(!should_notify(14 * GB, last, 2 * DAY, &cfg));
        assert!(should_notify(15 * GB, last, 2 * DAY, &cfg));
    }

    #[test]
    fn at_most_once_a_day() {
        let cfg = Config::default();
        let last = Some((5 * GB, 1_000));
        assert!(!should_notify(50 * GB, last, 1_000 + DAY - 1, &cfg));
        assert!(should_notify(50 * GB, last, 1_000 + DAY, &cfg));
        let twice = Config {
            notify_max_per_day: 2,
            ..Config::default()
        };
        assert!(should_notify(50 * GB, last, 1_000 + DAY / 2, &twice));
    }

    #[test]
    fn zero_per_day_never() {
        let cfg = Config {
            notify_max_per_day: 0,
            ..Config::default()
        };
        assert!(!should_notify(500 * GB, None, 0, &cfg));
    }

    #[test]
    fn message_text() {
        assert_eq!(
            message(18_200_000_000),
            "About 18 GB could be freed. Run attic to review."
        );
    }

    #[test]
    fn a_lower_total_lowers_the_baseline() {
        assert_eq!(lowered_baseline(2 * GB, Some((5 * GB, 100))), Some(2 * GB));
    }

    #[test]
    fn an_equal_or_higher_total_keeps_the_baseline() {
        assert_eq!(lowered_baseline(5 * GB, Some((5 * GB, 100))), None);
        assert_eq!(lowered_baseline(9 * GB, Some((5 * GB, 100))), None);
    }

    #[test]
    fn with_no_notification_yet_there_is_no_baseline() {
        assert_eq!(lowered_baseline(2 * GB, None), None);
    }
}
