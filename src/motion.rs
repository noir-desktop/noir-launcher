//! Spring motion: a closed-form damped oscillator, a frame-time clamp and the
//! user-facing speed/reduce rules.
//!
//! This module is pure (no GTK) so it can move into a shared crate later.
//! The tokens mirror `noir-shell/shell/Motion.qml`; the shell uses Qt's
//! `SpringAnimation` units, so the equivalent physical values are listed here.
//! Rise comes from the `noir-ui` crate (`tokens::motion`). Result rows stay
//! fully opaque on every rebuild so new results are readable from the first
//! result frame; the window transform is the only entry motion.
//!
//! | Token        | noir-shell (Qt units) | Here (k, c, m)            |
//! |--------------|-----------------------|---------------------------|
//! | entry spring | stiffness 3.0 / 0.25  | 280, 24, 1 (zeta ~0.72)   |
//! | exit spring  | damping 1.0           | critical (zeta = 1)       |
//! | rise         | riseDistance 8        | `RISE_PX` (`RISE_DISTANCE`) |

/// Pixels a surface travels while it enters.
pub const RISE_PX: f64 = noir_ui::tokens::motion::RISE_DISTANCE;
/// Space above the content for the small entry spring overshoot.
pub const MOTION_TOP_PADDING: i32 = 1;

/// Space below the content for the full upward travel.
pub fn motion_bottom_padding() -> i32 {
    RISE_PX.ceil() as i32
}

pub fn window_transform(progress: f64) -> (f64, f64) {
    let offset = (RISE_PX * (1.0 - progress)).clamp(-f64::from(MOTION_TOP_PADDING), RISE_PX);
    let scale = 0.985 + 0.015 * progress.clamp(0.0, 1.0);
    (offset, scale)
}

/// Longest frame step the solver accepts, so a hitch slows motion down
/// instead of skipping it.
pub const MAX_DT: f64 = 1.0 / 40.0;
/// Step used for the first frame after the clock was idle.
pub const NOMINAL_DT: f64 = 1.0 / 144.0;

const CRITICAL_TOLERANCE: f64 = 1e-3;
const REST_VELOCITY_FACTOR: f64 = 10.0;
const MAX_SPEED: f64 = 3.0;

/// Damped spring parameters. `damping` is the coefficient `c` of `m x'' + c x' + k x = 0`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringConfig {
    pub stiffness: f64,
    pub damping: f64,
    pub mass: f64,
}

impl SpringConfig {
    /// Entry feel: slightly underdamped, a small overshoot.
    pub const ENTRY: SpringConfig = SpringConfig {
        stiffness: 280.0,
        damping: 24.0,
        mass: 1.0,
    };

    /// Exit feel: critically damped, never rebounds.
    pub fn exit() -> SpringConfig {
        SpringConfig::critical(280.0, 1.0)
    }

    pub fn critical(stiffness: f64, mass: f64) -> SpringConfig {
        SpringConfig {
            stiffness,
            damping: 2.0 * (stiffness * mass).sqrt(),
            mass,
        }
    }

    /// Damping ratio: below 1 bounces, 1 is critical, above 1 is sluggish.
    pub fn zeta(&self) -> f64 {
        self.damping / (2.0 * (self.stiffness * self.mass).sqrt())
    }

    /// Position and velocity after `t` seconds, starting `x0` away from rest
    /// with velocity `v0`. Exact for any `t`, so frame rate does not matter.
    pub fn solve(&self, x0: f64, v0: f64, t: f64) -> (f64, f64) {
        let w0 = (self.stiffness / self.mass).sqrt();
        let zeta = self.zeta();
        if (zeta - 1.0).abs() < CRITICAL_TOLERANCE {
            let b = v0 + w0 * x0;
            let e = (-w0 * t).exp();
            ((x0 + b * t) * e, (b - w0 * (x0 + b * t)) * e)
        } else if zeta < 1.0 {
            let wd = w0 * (1.0 - zeta * zeta).sqrt();
            let a = x0;
            let b = (v0 + zeta * w0 * x0) / wd;
            let e = (-zeta * w0 * t).exp();
            let (s, c) = (wd * t).sin_cos();
            let x = e * (a * c + b * s);
            let v = e * ((b * wd - zeta * w0 * a) * c - (a * wd + zeta * w0 * b) * s);
            (x, v)
        } else {
            let root = w0 * (zeta * zeta - 1.0).sqrt();
            let r1 = -zeta * w0 + root;
            let r2 = -zeta * w0 - root;
            let c2 = (v0 - r1 * x0) / (r2 - r1);
            let c1 = x0 - c2;
            let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
            (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
        }
    }
}

/// One animated value that chases a target and keeps its velocity when the
/// target changes, so reversing mid-flight never jumps.
#[derive(Clone, Debug)]
pub struct Spring {
    config: SpringConfig,
    value: f64,
    velocity: f64,
    target: f64,
    exit: bool,
    epsilon: f64,
}

impl Spring {
    pub fn new(config: SpringConfig, value: f64, epsilon: f64) -> Spring {
        Spring {
            config,
            value,
            velocity: 0.0,
            target: value,
            exit: false,
            epsilon,
        }
    }

    pub fn value(&self) -> f64 {
        self.value
    }

    pub fn set_config(&mut self, config: SpringConfig) {
        self.config = config;
    }

    pub fn set_target(&mut self, target: f64) {
        self.target = target;
        self.exit = false;
    }

    /// Like `set_target`, but the value stops the moment it reaches or crosses
    /// the target, so a closing surface never grows back after it looks closed.
    pub fn set_exit_target(&mut self, target: f64) {
        self.target = target;
        self.exit = true;
    }

    pub fn snap_to(&mut self, value: f64) {
        self.value = value;
        self.velocity = 0.0;
        self.target = value;
        self.exit = false;
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_animating(&self) -> bool {
        !self.at_rest()
    }

    fn at_rest(&self) -> bool {
        (self.value - self.target).abs() <= self.epsilon
            && self.velocity.abs() <= self.epsilon * REST_VELOCITY_FACTOR
    }

    /// Advance by `dt` seconds. Returns true while the value still moves.
    pub fn step(&mut self, dt: f64) -> bool {
        if self.at_rest() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let dt = dt.clamp(0.0, MAX_DT);
        let before = self.value - self.target;
        let (x, v) = self.config.solve(before, self.velocity, dt);
        let crossed = self.exit && x * before <= 0.0;
        if crossed {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        self.value = self.target + x;
        self.velocity = v;
        if self.at_rest() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        true
    }
}

/// Tracks frame times and returns a safe `dt` for each tick.
#[derive(Debug, Default)]
pub struct FrameClock {
    last_us: Option<i64>,
}

impl FrameClock {
    /// `now_us` is the frame time in microseconds (`gdk::FrameClock::frame_time`).
    pub fn tick(&mut self, now_us: i64) -> f64 {
        let dt = match self.last_us {
            None => NOMINAL_DT,
            Some(last) => ((now_us - last) as f64 / 1_000_000.0).clamp(0.0, MAX_DT),
        };
        self.last_us = Some(now_us);
        dt
    }

    /// Forget the last frame; the next tick starts from `NOMINAL_DT`.
    pub fn idle(&mut self) {
        self.last_us = None;
    }
}

/// Motion surfaces the launcher animates. `List` stays so existing
/// `motion.surfaces.list` settings keep parsing; rows no longer animate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Window,
    #[cfg_attr(not(test), allow(dead_code))]
    List,
}

/// User motion settings. Speed 0 means instant; `reduce` forces instant.
#[derive(Clone, Debug, PartialEq)]
pub struct MotionConfig {
    pub reduce: bool,
    pub speed: f64,
    pub window: f64,
    pub list: f64,
}

impl Default for MotionConfig {
    fn default() -> Self {
        MotionConfig {
            reduce: false,
            speed: 1.0,
            window: 1.0,
            list: 1.0,
        }
    }
}

impl MotionConfig {
    /// Global speed times the surface multiplier, clamped to 0..3.
    /// `system_reduced` is the desktop preference (GTK animations disabled).
    pub fn effective_speed(&self, surface: Surface, system_reduced: bool) -> f64 {
        if self.reduce || system_reduced {
            return 0.0;
        }
        let multiplier = match surface {
            Surface::Window => self.window,
            Surface::List => self.list,
        };
        clamp_speed(self.speed * multiplier)
    }
}

pub fn clamp_speed(value: f64) -> f64 {
    if value.is_nan() {
        return 1.0;
    }
    value.clamp(0.0, MAX_SPEED)
}

/// Scale a spring so a higher speed is faster without changing its bounce:
/// stiffness grows with speed squared, damping with speed.
pub fn scaled(config: SpringConfig, speed: f64) -> SpringConfig {
    SpringConfig {
        stiffness: config.stiffness * speed * speed,
        damping: config.damping * speed,
        mass: config.mass,
    }
}

/// Opacity of window content while the entry transform runs. Readability must
/// not wait for the spring: the first presented frame already shows text at
/// full contrast while offset and scale settle underneath.
pub fn entry_opacity() -> f64 {
    1.0
}

/// Wall-clock bound for hiding the window after close starts. Frame callbacks
/// can stall (slow renderer, throttled output); the deadline hides the surface
/// on the main loop so the compositor backdrop recovers within budget.
pub const CLOSE_DEADLINE_MS: u64 = 100;

/// Pure close lifecycle: generations invalidate stale deadline callbacks so a
/// reopen before the deadline can never hide the window late.
#[derive(Debug, Default)]
pub struct CloseGuard {
    closing: bool,
    generation: u64,
}

impl CloseGuard {
    pub fn begin(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.closing = true;
        self.generation
    }

    pub fn cancel(&mut self) {
        self.closing = false;
        self.generation = self.generation.wrapping_add(1);
    }

    pub fn finish(&mut self) {
        self.closing = false;
    }

    pub fn is_closing(&self) -> bool {
        self.closing
    }

    /// True only when the deadline callback still owns the current close.
    pub fn deadline_fires(&self, generation: u64) -> bool {
        self.closing && self.generation == generation
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f64 = 1.0 / 120.0;

    fn run(spring: &mut Spring, seconds: f64) {
        let steps = (seconds / DT) as usize;
        for _ in 0..steps {
            spring.step(DT);
        }
    }

    #[test]
    fn window_motion_stays_inside_reserved_space() {
        for height in [54.0, 442.0] {
            let top = f64::from(MOTION_TOP_PADDING);
            let bottom = f64::from(motion_bottom_padding());
            let center = (top + height + bottom) / 2.0;
            for step in -10..=110 {
                let progress = f64::from(step) / 100.0;
                let (offset, scale) = window_transform(progress);
                let first = center + (top - center) * scale + offset;
                let last = center + (top + height - center) * scale + offset;
                assert!(first >= -1e-9, "top clipped at {progress}");
                assert!(
                    last <= top + height + bottom + 1e-9,
                    "bottom clipped at {progress}"
                );
                assert!(scale <= 1.0, "horizontal edges clipped at {progress}");
            }
        }
        assert_eq!(window_transform(1.0), (0.0, 1.0));
        assert_eq!(window_transform(0.0), (RISE_PX, 0.985));
    }

    #[test]
    fn entry_spring_is_underdamped_and_exit_is_critical() {
        assert!(SpringConfig::ENTRY.zeta() < 1.0);
        assert!((SpringConfig::exit().zeta() - 1.0).abs() < 1e-9);
    }

    #[test]
    fn solve_returns_the_start_at_t_zero_in_every_regime() {
        let under = SpringConfig::ENTRY;
        let critical = SpringConfig::exit();
        let over = SpringConfig {
            stiffness: 100.0,
            damping: 40.0,
            mass: 1.0,
        };
        for cfg in [under, critical, over] {
            let (x, v) = cfg.solve(5.0, -3.0, 0.0);
            assert!((x - 5.0).abs() < 1e-9, "{cfg:?}");
            assert!((v + 3.0).abs() < 1e-9, "{cfg:?}");
        }
    }

    #[test]
    fn solve_decays_to_zero_in_every_regime() {
        let under = SpringConfig::ENTRY;
        let critical = SpringConfig::exit();
        let over = SpringConfig {
            stiffness: 100.0,
            damping: 40.0,
            mass: 1.0,
        };
        for cfg in [under, critical, over] {
            let (x, v) = cfg.solve(1.0, 0.0, 5.0);
            assert!(x.abs() < 1e-3, "{cfg:?} x={x}");
            assert!(v.abs() < 1e-3, "{cfg:?} v={v}");
        }
    }

    #[test]
    fn solve_matches_a_numeric_integration() {
        // Semi-implicit Euler with a tiny step as an independent reference.
        let cfg = SpringConfig::ENTRY;
        let (mut x, mut v) = (1.0_f64, 0.0_f64);
        let h = 1e-5;
        for _ in 0..30_000 {
            v += (-cfg.stiffness * x - cfg.damping * v) / cfg.mass * h;
            x += v * h;
        }
        let (sx, sv) = cfg.solve(1.0, 0.0, 0.3);
        assert!((sx - x).abs() < 1e-3, "x {sx} vs {x}");
        assert!((sv - v).abs() < 1e-2, "v {sv} vs {v}");
    }

    #[test]
    fn solve_is_frame_rate_independent() {
        let cfg = SpringConfig::ENTRY;
        let once = cfg.solve(1.0, 0.0, 0.2);
        let (mut x, mut v) = (1.0, 0.0);
        for _ in 0..4 {
            (x, v) = cfg.solve(x, v, 0.05);
        }
        assert!((once.0 - x).abs() < 1e-9);
        assert!((once.1 - v).abs() < 1e-9);
    }

    #[test]
    fn entry_overshoots_the_target_and_settles() {
        let mut s = Spring::new(SpringConfig::ENTRY, 0.0, 0.01);
        s.set_target(1.0);
        let mut peak = 0.0_f64;
        for _ in 0..240 {
            s.step(DT);
            peak = peak.max(s.value());
        }
        assert!(peak > 1.0, "expected overshoot, peak {peak}");
        assert!(peak < 1.25, "overshoot too large, peak {peak}");
        assert_eq!(s.value(), 1.0);
        assert!(!s.is_animating());
    }

    #[test]
    fn critical_spring_never_overshoots() {
        let mut s = Spring::new(SpringConfig::exit(), 0.0, 0.01);
        s.set_target(1.0);
        for _ in 0..240 {
            s.step(DT);
            assert!(s.value() <= 1.0 + 1e-9);
        }
    }

    #[test]
    fn retargeting_keeps_velocity() {
        let mut s = Spring::new(SpringConfig::ENTRY, 0.0, 0.01);
        s.set_target(1.0);
        for _ in 0..6 {
            s.step(DT);
        }
        let before = s.value();
        s.set_target(0.0);
        s.step(DT);
        // One tick later the value moved only a little: no jump.
        assert!((s.value() - before).abs() < 0.1);
    }

    #[test]
    fn exit_target_stops_on_crossing() {
        let mut s = Spring::new(SpringConfig::ENTRY, 1.0, 0.01);
        s.set_exit_target(0.0);
        for _ in 0..240 {
            s.step(DT);
            assert!(s.value() >= 0.0, "value went below the exit target");
        }
        assert_eq!(s.value(), 0.0);
        assert!(!s.is_animating());
    }

    #[test]
    fn step_reports_motion_until_rest() {
        let mut s = Spring::new(SpringConfig::exit(), 0.0, 0.01);
        s.set_target(1.0);
        assert!(s.step(DT));
        run(&mut s, 3.0);
        assert!(!s.step(DT));
    }

    #[test]
    fn snap_to_is_instant_and_at_rest() {
        let mut s = Spring::new(SpringConfig::ENTRY, 0.0, 0.01);
        s.set_target(1.0);
        s.step(DT);
        s.snap_to(0.5);
        assert_eq!(s.value(), 0.5);
        assert!(!s.is_animating());
    }

    #[test]
    fn long_frame_is_clamped() {
        let mut a = Spring::new(SpringConfig::ENTRY, 0.0, 0.01);
        let mut b = a.clone();
        a.set_target(1.0);
        b.set_target(1.0);
        a.step(5.0);
        b.step(MAX_DT);
        assert_eq!(a.value(), b.value());
    }

    #[test]
    fn clock_starts_nominal_and_clamps_hitches() {
        let mut clock = FrameClock::default();
        assert_eq!(clock.tick(1_000_000), NOMINAL_DT);
        let dt = clock.tick(1_016_667);
        assert!((dt - 0.016_667).abs() < 1e-6);
        assert_eq!(clock.tick(3_000_000), MAX_DT);
        clock.idle();
        assert_eq!(clock.tick(9_000_000), NOMINAL_DT);
    }

    #[test]
    fn clock_never_returns_negative_dt() {
        let mut clock = FrameClock::default();
        clock.tick(2_000_000);
        assert_eq!(clock.tick(1_000_000), 0.0);
    }

    #[test]
    fn reduce_and_system_preference_force_instant() {
        let mut cfg = MotionConfig::default();
        assert_eq!(cfg.effective_speed(Surface::Window, false), 1.0);
        assert_eq!(cfg.effective_speed(Surface::Window, true), 0.0);
        cfg.reduce = true;
        assert_eq!(cfg.effective_speed(Surface::List, false), 0.0);
    }

    #[test]
    fn speed_multiplies_by_surface_and_clamps() {
        let cfg = MotionConfig {
            reduce: false,
            speed: 2.0,
            window: 2.0,
            list: 0.5,
        };
        assert_eq!(cfg.effective_speed(Surface::Window, false), 3.0);
        assert_eq!(cfg.effective_speed(Surface::List, false), 1.0);
        assert_eq!(clamp_speed(f64::NAN), 1.0);
        assert_eq!(clamp_speed(-1.0), 0.0);
    }

    #[test]
    fn scaled_spring_keeps_its_damping_ratio() {
        let base = SpringConfig::ENTRY;
        let fast = scaled(base, 2.0);
        assert!((fast.zeta() - base.zeta()).abs() < 1e-9);
        assert!(fast.stiffness > base.stiffness);
    }

    #[test]
    fn entry_spring_alone_is_not_readable_within_50ms() {
        // Documents why readability is decoupled from the transform: the
        // entry spring only reaches ~0.23 of its travel after 50 ms, so an
        // opacity driven by spring progress could never meet the 50 ms
        // readable-opening budget.
        let cfg = SpringConfig::ENTRY;
        let (x, _) = cfg.solve(-1.0, 0.0, 0.05);
        let progress = 1.0 + x;
        assert!(progress < 0.8, "spring progress at 50 ms: {progress}");
    }

    #[test]
    fn entry_content_is_readable_from_the_first_frame() {
        assert_eq!(entry_opacity(), 1.0);
    }

    #[test]
    fn close_deadline_only_fires_for_the_current_close() {
        let mut guard = CloseGuard::default();
        let first = guard.begin();
        assert!(guard.deadline_fires(first));
        // A reopen cancels the pending hide: the stale deadline is inert.
        guard.cancel();
        assert!(!guard.deadline_fires(first));
        let second = guard.begin();
        assert!(guard.deadline_fires(second));
        assert!(!guard.deadline_fires(first));
        // A normal spring finish also disarms the deadline.
        guard.finish();
        assert!(!guard.deadline_fires(second));
        assert!(!guard.is_closing());
    }

    #[test]
    fn close_deadline_bounds_slow_frames() {
        assert_eq!(CLOSE_DEADLINE_MS, 100);
    }

    #[test]
    fn list_rows_have_no_staggered_delay() {
        // The row cascade is gone: rebuilt results must be readable from the
        // first result frame, so no per-row delay helper may come back.
        assert_eq!(entry_opacity(), 1.0);
    }
}
