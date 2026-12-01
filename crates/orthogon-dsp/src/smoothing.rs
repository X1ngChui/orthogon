//! Linear parameter smoothing with constant ramp duration.

/// Ramps linearly to each new target over a fixed number of samples. A new target restarts
/// the ramp from the current value, so every change takes exactly the configured duration.
/// When the ramp ends the value is set to the target exactly (no accumulated rounding).
#[derive(Clone, Debug)]
pub struct LinearSmoother {
    current: f64,
    target: f64,
    step: f64,
    remaining: u32,
    len: u32,
}

impl LinearSmoother {
    /// Smoother at rest at `value`, ramping over `len` samples (at least 1).
    pub fn new(value: f64, len: u32) -> Self {
        Self {
            current: value,
            target: value,
            step: 0.0,
            remaining: 0,
            len: len.max(1),
        }
    }

    /// Starts a ramp to `target` (no-op if already at rest there).
    pub fn set_target(&mut self, target: f64) {
        if target == self.target {
            return;
        }
        self.target = target;
        self.remaining = self.len;
        self.step = (target - self.current) / self.len as f64;
    }

    /// Jumps to `value` without ramping.
    pub fn reset(&mut self, value: f64) {
        self.current = value;
        self.target = value;
        self.remaining = 0;
        self.step = 0.0;
    }

    /// Whether the value is at its target.
    pub fn is_settled(&self) -> bool {
        self.remaining == 0
    }

    /// Current value.
    pub fn value(&self) -> f64 {
        self.current
    }

    /// Target value.
    pub fn target(&self) -> f64 {
        self.target
    }

    /// Advances one sample and returns the new value.
    #[inline]
    pub fn advance(&mut self) -> f64 {
        if self.remaining > 0 {
            self.remaining -= 1;
            self.current = if self.remaining == 0 {
                self.target
            } else {
                self.current + self.step
            };
        }
        self.current
    }

    /// Fills `out` with the next `out.len()` values.
    pub fn fill(&mut self, out: &mut [f64]) {
        if self.remaining == 0 {
            out.fill(self.current);
            return;
        }
        for v in out.iter_mut() {
            *v = self.advance();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_is_linear_and_exact_at_end() {
        let mut s = LinearSmoother::new(0.0, 4);
        s.set_target(1.0);
        let v: Vec<f64> = (0..6).map(|_| s.advance()).collect();
        assert_eq!(v, vec![0.25, 0.5, 0.75, 1.0, 1.0, 1.0]);
        // Retarget mid-ramp: a full-length ramp from the current value.
        s.set_target(0.0);
        s.advance();
        s.set_target(1.0);
        let w: Vec<f64> = (0..4).map(|_| s.advance()).collect();
        assert_eq!(*w.last().unwrap(), 1.0);
        assert!(s.is_settled());
    }
}
