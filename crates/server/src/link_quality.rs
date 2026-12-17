//! How evenly the phone's poses arrive. Wi-Fi that holds packets back and then lets them go at
//! once makes the view freeze and jump, though no packet is lost and the rate looks right.
//!
//! The phone stamps each pose as it is sent. Its clock and ours share no zero, so the true delay
//! is unknown; what is known is how much later than the fastest recent pose each one came.

use std::collections::VecDeque;

const WINDOW_US: i64 = 10_000_000;
/// A pose this much later than the fastest is late: three frames of a 60 fps game.
const LATE_US: i64 = 50_000;
/// Share of late poses that raises the warning, and the lower one that clears it again, so that
/// it does not flicker at the limit.
const WARN_PERCENT: usize = 5;
const CLEAR_PERCENT: usize = 2;
/// With fewer poses than this in the window there is no verdict.
const MIN_SAMPLES: usize = 100;
/// ... and none before the poses cover this long: a few late ones in the first second are not a trend.
const MIN_SPAN_US: i64 = 5_000_000;
/// Poses are left out for this long after a stream starts or resumes, while it settles: a burst
/// there raised the warning and kept it up until the whole window had passed.
const SETTLE_US: i64 = 3_000_000;
/// No pose for this long makes the next one a new start.
const SILENCE_US: i64 = 2_000_000;
/// A jump this large is another clock (a restarted or different phone), not a delay: the control
/// connection gives up after as long.
const CLOCK_CHANGE_US: u64 = 10_000_000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkQuality {
    /// 95 of 100 poses came at most this much later than the fastest one.
    pub jitter_ms: u32,
    pub late_percent: u32,
    pub unstable: bool,
}

#[derive(Default)]
pub struct LinkMonitor {
    /// Arrival time, and arrival minus the phone's timestamp.
    samples: VecDeque<(i64, i64)>,
    /// The same for the last pose, counted in [Self::samples] or not.
    last: Option<(i64, i64)>,
    started_us: i64,
    unstable: bool,
}

impl LinkMonitor {
    /// A pose stamped `sent_us` by the phone arrived at `arrival_us` on our clock.
    pub fn note(&mut self, arrival_us: i64, sent_us: u64) {
        let transit = arrival_us.wrapping_sub(sent_us as i64);
        let new_clock = self.last.is_some_and(|(_, last)| last.abs_diff(transit) > CLOCK_CHANGE_US);
        if new_clock {
            self.samples.clear();
        }
        if new_clock || self.last.is_none_or(|(at, _)| arrival_us - at > SILENCE_US) {
            self.started_us = arrival_us;
        }
        self.last = Some((arrival_us, transit));
        if arrival_us - self.started_us < SETTLE_US {
            return;
        }
        self.samples.push_back((arrival_us, transit));
        self.drop_old(arrival_us);
    }

    /// The verdict on the last [WINDOW_US]; None with too few poses to tell.
    pub fn evaluate(&mut self, now_us: i64) -> Option<LinkQuality> {
        self.drop_old(now_us);
        let count = self.samples.len();
        // Between the poses themselves: silence after them is not evidence.
        let span_us = match (self.samples.front(), self.samples.back()) {
            (Some(&(first, _)), Some(&(last, _))) => last - first,
            _ => 0,
        };
        if count < MIN_SAMPLES || span_us < MIN_SPAN_US {
            self.unstable = false;
            return None;
        }
        let fastest = self.samples.iter().map(|&(_, transit)| transit).min()?;
        let mut extra: Vec<i64> = self.samples.iter().map(|&(_, transit)| transit - fastest).collect();
        extra.sort_unstable();
        let late = extra.iter().filter(|&&us| us > LATE_US).count();
        let limit = if self.unstable { CLEAR_PERCENT } else { WARN_PERCENT };
        self.unstable = late * 100 > count * limit;
        Some(LinkQuality {
            jitter_ms: (extra[count * 95 / 100] / 1000) as u32,
            late_percent: (late * 100 / count) as u32,
            unstable: self.unstable,
        })
    }

    fn drop_old(&mut self, now_us: i64) {
        while self.samples.front().is_some_and(|&(at, _)| now_us - at > WINDOW_US) {
            self.samples.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP_US: i64 = 8_333;
    /// The phone's clock started long before ours.
    const PHONE_AHEAD_US: i64 = 5_000_000_000;

    /// Sends `count` poses from `start_us` on; `delay_ms(i)` is how long the i-th one takes.
    fn send(link: &mut LinkMonitor, start_us: i64, count: i64, delay_ms: impl Fn(i64) -> i64) -> i64 {
        for i in 0..count {
            let sent = start_us + i * STEP_US;
            link.note(sent + delay_ms(i) * 1000, (sent + PHONE_AHEAD_US) as u64);
        }
        start_us + count * STEP_US
    }

    #[test]
    fn an_even_link_is_stable_however_slow() {
        let mut link = LinkMonitor::default();
        let now = send(&mut link, 0, 1200, |i| 80 + i % 8);
        assert_eq!(link.evaluate(now), Some(LinkQuality { jitter_ms: 7, late_percent: 0, unstable: false }));
    }

    #[test]
    fn held_back_poses_raise_the_warning_and_it_clears_late() {
        let mut link = LinkMonitor::default();
        // One pose in ten takes 100 ms more.
        let now = send(&mut link, 0, 1200, |i| if i % 10 == 0 { 105 } else { 5 });
        let bad = link.evaluate(now).unwrap();
        assert_eq!((bad.jitter_ms, bad.late_percent, bad.unstable), (100, 10, true));
        // 4 in 100 would not raise it, but does not clear it either.
        let now = send(&mut link, now + WINDOW_US, 1200, |i| if i % 25 == 0 { 105 } else { 5 });
        assert!(link.evaluate(now).unwrap().unstable);
        let now = send(&mut link, now + WINDOW_US, 1200, |_| 5);
        assert!(!link.evaluate(now).unwrap().unstable);
        let now = send(&mut link, now + WINDOW_US, 1200, |i| if i % 25 == 0 { 105 } else { 5 });
        assert!(!link.evaluate(now).unwrap().unstable);
    }

    #[test]
    fn another_clock_starts_over() {
        let mut link = LinkMonitor::default();
        let now = send(&mut link, 0, 600, |_| 5);
        // A phone that has just been restarted counts from near zero.
        for i in 0..1200 {
            link.note(now + i * STEP_US, (i * STEP_US) as u64);
        }
        let quality = link.evaluate(now + 1200 * STEP_US).unwrap();
        assert_eq!((quality.jitter_ms, quality.unstable), (0, false));
    }

    #[test]
    fn a_rough_start_is_left_out() {
        let mut link = LinkMonitor::default();
        let now = send(&mut link, 0, 1200, |i| if i < 240 { 150 } else { 5 });
        assert_eq!(link.evaluate(now), Some(LinkQuality { jitter_ms: 0, late_percent: 0, unstable: false }));
    }

    #[test]
    fn silence_does_not_count_toward_the_span() {
        let mut link = LinkMonitor::default();
        // One second of poses after settling, then none.
        let now = send(&mut link, 0, 480, |_| 5);
        assert_eq!(link.evaluate(now + 4_500_000), None);
    }

    #[test]
    fn says_nothing_too_early_or_about_old_poses() {
        let mut link = LinkMonitor::default();
        let now = send(&mut link, 0, 600, |_| 5);
        assert_eq!(link.evaluate(now), None);
        let now = send(&mut link, now, 600, |_| 5);
        assert!(link.evaluate(now).is_some());
        assert_eq!(link.evaluate(now + 2 * WINDOW_US), None);
    }
}
