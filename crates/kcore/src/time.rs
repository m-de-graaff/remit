//! Time arithmetic for the boot clock.

use core::fmt;

/// Converts a tick count from a counter running at `hz` ticks per second
/// into microseconds.
pub fn ticks_to_micros(ticks: u64, hz: u64) -> u64 {
    assert!(hz != 0, "counter frequency is zero");
    (ticks as u128 * 1_000_000 / hz as u128) as u64
}

/// A duration in microseconds that prints as milliseconds: `3.214 ms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Micros(pub u64);

impl fmt::Display for Micros {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:03} ms", self.0 / 1000, self.0 % 1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_of_ticks_is_a_million_micros() {
        assert_eq!(ticks_to_micros(3_000_000_000, 3_000_000_000), 1_000_000);
    }

    #[test]
    fn partial_micros_round_down() {
        // 2999 ticks at 1 kHz is 2.999 s.
        assert_eq!(ticks_to_micros(2999, 1000), 2_999_000);
        // 1 tick at 3 MHz is a third of a microsecond.
        assert_eq!(ticks_to_micros(1, 3_000_000), 0);
    }

    #[test]
    fn large_tick_counts_do_not_overflow() {
        // A week of ticks at 4 GHz overflows u64 when multiplied by 1_000_000.
        let week = 7 * 24 * 3600;
        assert_eq!(
            ticks_to_micros(week * 4_000_000_000, 4_000_000_000),
            week * 1_000_000
        );
    }

    #[test]
    #[should_panic(expected = "counter frequency is zero")]
    fn zero_frequency_panics() {
        ticks_to_micros(1, 0);
    }

    #[test]
    fn micros_print_as_milliseconds() {
        assert_eq!(Micros(3214).to_string(), "3.214 ms");
        assert_eq!(Micros(5).to_string(), "0.005 ms");
        assert_eq!(Micros(1_840_000).to_string(), "1840.000 ms");
    }
}
