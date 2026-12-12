use std::time::Instant;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Open,
    Close,
    History,
}

#[derive(Clone, Copy)]
pub struct Motion {
    pub kind: Kind,
    pub height: u32,
    from: u32,
    to: u32,
    started: Option<Instant>,
}

impl Motion {
    pub fn new(kind: Kind, from: u32, to: u32) -> Self {
        Self {
            kind,
            height: from,
            from,
            to,
            started: None,
        }
    }

    // The first presented frame, not the tray click, starts the clock.
    pub fn advance(&mut self, now: Instant) -> bool {
        let start = *self.started.get_or_insert(now);
        let duration = if self.kind == Kind::Close { 0.16 } else { 0.20 };
        let t = (now.saturating_duration_since(start).as_secs_f32() / duration).min(1.);
        let eased = match self.kind {
            Kind::Open => 1. - (1. - t).powi(3),
            Kind::Close => t * t,
            Kind::History => t * t * (3. - 2. * t),
        };
        self.height =
            (self.from as f32 + (self.to as f32 - self.from as f32) * eased).round() as u32;
        t >= 1. || self.height == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn opening_waits_for_the_first_frame_and_reverses_without_a_jump() {
        let mut open = Motion::new(Kind::Open, 1, 300);
        let start = Instant::now() + Duration::from_secs(2);
        assert!(!open.advance(start));
        assert_eq!(open.height, 1);
        assert!(!open.advance(start + Duration::from_millis(80)));
        assert!((2..300).contains(&open.height));
        let mut close = Motion::new(Kind::Close, open.height, 0);
        close.advance(start);
        assert_eq!(close.height, open.height);
        assert!(close.advance(start + Duration::from_millis(160)));
        assert_eq!(close.height, 0);
    }
    #[test]
    fn history_moves_both_ways() {
        for (from, to) in [(144, 232), (232, 144)] {
            let mut motion = Motion::new(Kind::History, from, to);
            let start = Instant::now();
            motion.advance(start);
            motion.advance(start + Duration::from_millis(100));
            assert_eq!(motion.height, 188);
            assert!(motion.advance(start + Duration::from_millis(200)));
            assert_eq!(motion.height, to);
        }
    }
}
