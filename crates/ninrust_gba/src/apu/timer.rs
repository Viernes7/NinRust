//! Shared cycle-counter helper for the channel frequency timers.

/// Advances a down-counter of `cycles` and returns how many times it expired.
///
/// `counter` holds the cycles left until the next expiry; on expiry it is
/// reloaded with `period` (which must be at least 1). Runs in O(1).
pub(super) fn advance(counter: &mut u32, period: u32, cycles: u32) -> u32 {
    if cycles < *counter {
        *counter -= cycles;
        return 0;
    }
    let rest = cycles - *counter;
    *counter = period - rest % period;
    1 + rest / period
}
