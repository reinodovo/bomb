use std::time::Instant;

pub trait Clock {
    fn now_ms(&self) -> u64;
}

pub struct SystemClock {
    start: Instant,
}

impl SystemClock {
    pub fn now() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Clock for SystemClock {
    fn now_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::sleep;
    use std::time::Duration;

    #[test]
    fn time_passes() {
        let expected_elapsed_ms = 10;
        let clock = SystemClock::now();
        let start = clock.now_ms();
        sleep(Duration::from_millis(expected_elapsed_ms));
        let end = clock.now_ms();
        assert!(end - start >= expected_elapsed_ms);
    }
}
