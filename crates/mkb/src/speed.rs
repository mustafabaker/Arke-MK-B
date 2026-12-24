//! MK-B: pure thresholds for the built-in folder speed test.

/// How fast a folder listing was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpeedVerdict {
    /// Fast for this folder size.
    Fast,
    /// Noticeable delay.
    Moderate,
    /// Slow for this folder size.
    Slow,
}

/// Rates the listing of `count` entries that took `millis` milliseconds.
/// Scales with folder size so a small folder isn't judged by the same absolute time as a huge one.
pub fn speed_verdict(count: usize, millis: u128) -> SpeedVerdict {
    if count == 0 {
        return SpeedVerdict::Fast;
    }
    let per_entry_ms = (millis.max(1) as f64) / (count as f64);
    if per_entry_ms <= 0.02 {
        SpeedVerdict::Fast
    } else if per_entry_ms <= 0.1 {
        SpeedVerdict::Moderate
    } else {
        SpeedVerdict::Slow
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verdict_scales_with_folder_size() {
        assert_eq!(speed_verdict(0, 50), SpeedVerdict::Fast);
        assert_eq!(speed_verdict(100_000, 100), SpeedVerdict::Fast);
        assert_eq!(speed_verdict(100_000, 5_000), SpeedVerdict::Moderate);
        assert_eq!(speed_verdict(100_000, 30_000), SpeedVerdict::Slow);
        assert_eq!(speed_verdict(1_000, 100), SpeedVerdict::Moderate);
    }
}
