//! A hybrid logical clock: wall-clock milliseconds plus a counter, so every change
//! gets a time that is later than everything this device has seen, even when
//! clocks disagree or several changes happen in the same millisecond. Written as
//! text that sorts in time order ("0001766300000000-00000").

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Hlc {
    pub ms: u64,
    pub n: u32,
}

impl Hlc {
    /// The next time for a change made here at wall time `now`.
    pub fn tick(self, now: u64) -> Hlc {
        if now > self.ms {
            Hlc { ms: now, n: 0 }
        } else {
            Hlc {
                ms: self.ms,
                n: self.n + 1,
            }
        }
    }

    /// The time after receiving `remote` at wall time `now`: later than both.
    pub fn recv(self, remote: Hlc, now: u64) -> Hlc {
        let ms = self.ms.max(remote.ms).max(now);
        let n = match (ms == self.ms, ms == remote.ms) {
            (true, true) => self.n.max(remote.n) + 1,
            (true, false) => self.n + 1,
            (false, true) => remote.n + 1,
            (false, false) => 0,
        };
        Hlc { ms, n }
    }

    pub fn parse(s: &str) -> Option<Hlc> {
        let (ms, n) = s.split_once('-')?;
        Some(Hlc {
            ms: ms.parse().ok()?,
            n: n.parse().ok()?,
        })
    }
}

impl fmt::Display for Hlc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016}-{:05}", self.ms, self.n)
    }
}

/// Milliseconds since 1970 by the system clock.
pub fn wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_forward_even_when_the_clock_stands_still_or_goes_back() {
        let a = Hlc::default().tick(1000);
        assert_eq!(a, Hlc { ms: 1000, n: 0 });
        let b = a.tick(1000);
        assert_eq!(b, Hlc { ms: 1000, n: 1 });
        let c = b.tick(900);
        assert!(c > b);
    }

    #[test]
    fn receiving_moves_past_the_remote_time() {
        let here = Hlc { ms: 1000, n: 3 };
        let far = Hlc { ms: 5000, n: 7 };
        let r = here.recv(far, 1200);
        assert!(r > far && r > here);
        assert_eq!(r, Hlc { ms: 5000, n: 8 });
        assert_eq!(
            here.recv(Hlc { ms: 10, n: 0 }, 2000),
            Hlc { ms: 2000, n: 0 }
        );
    }

    #[test]
    fn text_sorts_like_the_clock() {
        let a = Hlc { ms: 999, n: 12 };
        let b = Hlc { ms: 1000, n: 2 };
        assert!(a.to_string() < b.to_string());
        assert_eq!(Hlc::parse(&a.to_string()), Some(a));
    }
}
