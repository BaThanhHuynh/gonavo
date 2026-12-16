use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};

#[derive(Clone, Copy)]
pub(crate) struct Motion {
    pub(crate) period: f32,
    pub(crate) damping: f32,
}

pub(crate) const GROW: Motion = Motion {
    period: 0.34,
    damping: 0.86,
};
pub(crate) const SETTLE: Motion = Motion {
    period: 0.42,
    damping: 0.9,
};
pub(crate) const ARRIVE: Motion = Motion {
    period: 0.28,
    damping: 0.94,
};
pub(crate) const BOUNCE: Motion = Motion {
    period: 0.30,
    damping: 0.6,
};
pub(crate) const GLIDE: Motion = Motion {
    period: 0.18,
    damping: 1.0,
};
pub(crate) const PILL: Motion = Motion {
    period: 0.26,
    damping: 0.74,
};
pub(crate) const HOVER: Motion = Motion {
    period: 0.08,
    damping: 1.0,
};
pub(crate) const SCROLL: Motion = Motion {
    period: 0.08,
    damping: 1.0,
};
pub(crate) const PRESS_SCALE: f32 = 0.96;
pub(crate) const ARRIVE_MS: u64 = 320;
pub(crate) const STRETCH_GAIN: f32 = 0.055;
pub(crate) const PINCH: f32 = 0.14;

pub(crate) fn stretch(velocity: f32, cap: f32) -> f32 {
    (velocity.abs() * STRETCH_GAIN).min(cap)
}

impl Motion {
    pub(crate) fn settle(self, from: f32, to: f32, t: f32) -> f32 {
        let omega = std::f32::consts::TAU / self.period;
        let zeta = self.damping.clamp(0.05, 0.999);
        let damped = omega * (1.0 - zeta * zeta).sqrt();
        let decay = (-zeta * omega * t).exp();
        to + (from - to) * decay * ((damped * t).cos() + zeta * omega / damped * (damped * t).sin())
    }
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct Spring {
    pub(crate) x: f32,
    pub(crate) v: f32,
}

impl Spring {
    pub(crate) fn at(x: f32) -> Self {
        Self { x, v: 0.0 }
    }

    pub(crate) fn toward(&mut self, target: f32, motion: Motion, dt: f32, still: bool) -> bool {
        self.toward_within(target, motion, dt, still, 0.2, 2.0)
    }

    pub(crate) fn toward_within(
        &mut self,
        target: f32,
        motion: Motion,
        dt: f32,
        still: bool,
        rest_x: f32,
        rest_v: f32,
    ) -> bool {
        if still {
            *self = Self::at(target);
            return false;
        }
        let omega = std::f32::consts::TAU / motion.period;
        let mut left = dt.max(0.0);
        while left > 0.0 {
            let h = left.min(1.0 / 240.0);
            let pull = -omega * omega * (self.x - target) - 2.0 * motion.damping * omega * self.v;
            self.v += pull * h;
            self.x += self.v * h;
            left -= h;
        }
        if (self.x - target).abs() < rest_x && self.v.abs() < rest_v {
            *self = Self::at(target);
            return false;
        }
        true
    }
}

pub(crate) fn reduced_motion() -> bool {
    let mut animate: i32 = 1;
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&mut animate as *mut i32).cast(),
            0,
        )
    };
    read != 0 && animate == 0
}

pub(crate) fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub(crate) fn out_expo(t: f32) -> f32 {
    if t >= 1.0 {
        1.0
    } else {
        1.0 - 2f32.powf(-10.0 * t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounce_overshoots_then_settles_on_the_target() {
        let mut spring = Spring::at(0.0);
        let mut peak = 0.0f32;
        let mut frames = 0;
        while spring.toward_within(1.0, BOUNCE, 1.0 / 120.0, false, 0.002, 0.02) {
            peak = peak.max(spring.x);
            frames += 1;
            assert!(frames < 240, "spring must come to rest within two seconds");
        }
        assert!(peak > 1.05 && peak < 1.15, "overshoot was {peak}");
        assert!(frames as f32 / 120.0 < 0.8, "took {frames} frames");
        assert_eq!(spring, Spring::at(1.0));
    }

    #[test]
    fn glide_never_overshoots() {
        let mut spring = Spring::at(0.0);
        let mut peak = 0.0f32;
        while spring.toward_within(1.0, GLIDE, 1.0 / 120.0, false, 0.002, 0.02) {
            peak = peak.max(spring.x);
        }
        assert!(peak <= 1.0001, "peak was {peak}");
    }

    #[test]
    fn still_jumps_straight_to_the_target() {
        let mut spring = Spring::at(0.0);
        assert!(!spring.toward(5.0, BOUNCE, 0.016, true));
        assert_eq!(spring.x, 5.0);
    }
}
