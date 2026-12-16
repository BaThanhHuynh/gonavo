use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};

#[derive(Clone, Copy)]
pub(crate) struct Motion {
    pub(crate) period: f32,
    pub(crate) damping: f32,
}

pub(crate) const GROW: Motion = Motion {
    period: 0.32,
    damping: 0.88,
};
pub(crate) const SETTLE: Motion = Motion {
    period: 0.40,
    damping: 0.9,
};
pub(crate) const ARRIVE: Motion = Motion {
    period: 0.26,
    damping: 0.94,
};
pub(crate) const BOUNCE: Motion = Motion {
    period: 0.28,
    damping: 0.64,
};
pub(crate) const GLIDE: Motion = Motion {
    period: 0.18,
    damping: 1.0,
};
pub(crate) const PILL: Motion = Motion {
    period: 0.24,
    damping: 0.78,
};
pub(crate) const HOVER: Motion = Motion {
    period: 0.08,
    damping: 1.0,
};
pub(crate) const SCROLL: Motion = Motion {
    period: 0.11,
    damping: 1.0,
};
pub(crate) const PRESS_SCALE: f32 = 0.96;
pub(crate) const ARRIVE_MS: u64 = 280;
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
        let dt = dt.max(0.0);
        if dt > 0.0 {
            let omega = std::f32::consts::TAU / motion.period;
            let zeta = motion.damping.max(0.01);
            let x0 = self.x - target;
            let v0 = self.v;
            if (zeta - 1.0).abs() < 1e-4 {
                let decay = (-omega * dt).exp();
                let c2 = v0 + omega * x0;
                self.x = target + decay * (x0 + c2 * dt);
                self.v = decay * (v0 - omega * c2 * dt);
            } else if zeta < 1.0 {
                let wd = omega * (1.0 - zeta * zeta).sqrt();
                let decay = (-zeta * omega * dt).exp();
                let c2 = (v0 + zeta * omega * x0) / wd;
                let (sin_t, cos_t) = (wd * dt).sin_cos();
                self.x = target + decay * (x0 * cos_t + c2 * sin_t);
                self.v = decay
                    * ((c2 * wd - zeta * omega * x0) * cos_t
                        - (x0 * wd + zeta * omega * c2) * sin_t);
            } else {
                let wh = omega * (zeta * zeta - 1.0).sqrt();
                let r1 = -zeta * omega + wh;
                let r2 = -zeta * omega - wh;
                let c1 = (v0 - r2 * x0) / (2.0 * wh);
                let c2 = x0 - c1;
                let e1 = (r1 * dt).exp();
                let e2 = (r2 * dt).exp();
                self.x = target + c1 * e1 + c2 * e2;
                self.v = c1 * r1 * e1 + c2 * r2 * e2;
            }
        }
        if (self.x - target).abs() < rest_x && self.v.abs() < rest_v {
            *self = Self::at(target);
            return false;
        }
        true
    }
}

pub(crate) struct FrameClock {
    running: Arc<AtomicBool>,
    pending: Arc<AtomicBool>,
    wake: Option<Sender<()>>,
}

impl FrameClock {
    pub(crate) fn new(hwnd: HWND, message: u32) -> Self {
        let running = Arc::new(AtomicBool::new(false));
        let pending = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let bg_running = running.clone();
        let bg_pending = pending.clone();
        let handle = hwnd as usize;
        thread::spawn(move || {
            while rx.recv().is_ok() {
                while bg_running.load(Ordering::Acquire) {
                    if unsafe { DwmFlush() } < 0 {
                        thread::sleep(Duration::from_millis(16));
                    }
                    if !bg_running.load(Ordering::Acquire) {
                        break;
                    }
                    if !bg_pending.swap(true, Ordering::AcqRel) {
                        unsafe { PostMessageW(handle as HWND, message, 0, 0) };
                    }
                }
            }
        });
        Self {
            running,
            pending,
            wake: Some(tx),
        }
    }

    pub(crate) fn start(&self) {
        if !self.running.swap(true, Ordering::AcqRel)
            && let Some(wake) = &self.wake
        {
            let _ = wake.send(());
        }
    }

    pub(crate) fn stop(&self) {
        self.running.store(false, Ordering::Release);
    }

    pub(crate) fn ack(&self) {
        self.pending.store(false, Ordering::Release);
    }
}

impl Drop for FrameClock {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        self.wake.take();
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

    #[test]
    fn analytical_spring_is_invariant_to_step_subdivision() {
        for motion in [
            BOUNCE,
            GLIDE,
            PILL,
            Motion {
                period: 0.25,
                damping: 1.4,
            },
        ] {
            let mut single = Spring { x: 0.0, v: 3.5 };
            let mut split = single;
            single.toward_within(10.0, motion, 0.05, false, 1e-6, 1e-6);
            for _ in 0..10 {
                split.toward_within(10.0, motion, 0.005, false, 1e-6, 1e-6);
            }
            assert!(
                (single.x - split.x).abs() < 1e-4 && (single.v - split.v).abs() < 1e-3,
                "single={single:?} split={split:?}"
            );
        }
    }
}
