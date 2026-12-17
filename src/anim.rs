//! GTK glue for spring motion: a bin widget that draws its child translated and
//! faded, and a controller that drives one progress spring per window.
//!
//! Progress `p` runs 0 (hidden) to 1 (shown). The child is drawn `RISE_PX * (1 - p)`
//! pixels low with opacity `p`, so the entry spring's overshoot lifts it a hair
//! past rest. Frames are only requested while the spring moves.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::ObjectSubclassIsExt;
use gtk4::{ApplicationWindow, TickCallbackId, Widget};

use crate::config;
use crate::motion::{
    self, CloseGuard, FrameClock, Spring, SpringConfig, Surface, CLOSE_DEADLINE_MS, RISE_PX,
};
use gtk4::ListBox;
use std::time::Duration;

/// Progress distance below which the spring counts as settled.
const REST_EPSILON: f64 = 0.002;

mod imp {
    use std::cell::{Cell, RefCell};

    use gtk4::glib;
    use gtk4::graphene;
    use gtk4::prelude::*;
    use gtk4::subclass::prelude::*;
    use gtk4::{BinLayout, Snapshot, Widget};

    #[derive(Default)]
    pub struct MotionBin {
        pub child: RefCell<Option<Widget>>,
        pub offset: Cell<f64>,
        pub opacity: Cell<f64>,
        pub scale: Cell<f64>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for MotionBin {
        const NAME: &'static str = "NoirMotionBin";
        type Type = super::MotionBin;
        type ParentType = Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_layout_manager_type::<BinLayout>();
        }
    }

    impl ObjectImpl for MotionBin {
        fn dispose(&self) {
            if let Some(child) = self.child.take() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for MotionBin {
        fn snapshot(&self, snapshot: &Snapshot) {
            let Some(child) = self.child.borrow().clone() else {
                return;
            };
            let opacity = self.opacity.get().clamp(0.0, 1.0);
            if opacity <= 0.0 {
                return;
            }
            snapshot.save();
            let obj = self.obj();
            let scale = self.scale.get() as f32;
            snapshot.translate(&graphene::Point::new(0.0, self.offset.get() as f32));
            if (scale - 1.0).abs() > 0.0005 {
                let cx = obj.width() as f32 * 0.5;
                let cy = obj.height() as f32 * 0.5;
                snapshot.translate(&graphene::Point::new(cx, cy));
                snapshot.scale(scale, scale);
                snapshot.translate(&graphene::Point::new(-cx, -cy));
            }
            snapshot.push_opacity(opacity);
            obj.snapshot_child(&child, snapshot);
            snapshot.pop();
            snapshot.restore();
        }
    }
}

glib::wrapper! {
    pub struct MotionBin(ObjectSubclass<imp::MotionBin>) @extends Widget;
}

impl MotionBin {
    fn new(child: &impl IsA<Widget>) -> MotionBin {
        let bin: MotionBin = glib::Object::new();
        bin.imp().opacity.set(0.0);
        bin.imp().scale.set(0.985);
        child.set_parent(&bin);
        *bin.imp().child.borrow_mut() = Some(child.clone().upcast());
        bin
    }

    fn set_progress(&self, progress: f64, opacity: f64) {
        let imp = self.imp();
        imp.offset.set(RISE_PX * (1.0 - progress));
        imp.opacity.set(opacity.clamp(0.0, 1.0));
        imp.scale.set(0.985 + 0.015 * progress);
        self.queue_draw();
    }
}

struct Motion {
    window: glib::WeakRef<ApplicationWindow>,
    bin: MotionBin,
    spring: RefCell<Spring>,
    clock: RefCell<FrameClock>,
    tick: RefCell<Option<TickCallbackId>>,
    guard: RefCell<CloseGuard>,
    hide_source: RefCell<Option<glib::SourceId>>,
}

thread_local! {
    static CURRENT: RefCell<Option<Rc<Motion>>> = const { RefCell::new(None) };
}

fn window_speed() -> f64 {
    let system_reduced = gtk4::Settings::default().is_some_and(|s| !s.is_gtk_enable_animations());
    config::get()
        .motion
        .effective_speed(Surface::Window, system_reduced)
}

impl Motion {
    fn apply(&self) {
        let progress = self.spring.borrow().value();
        // Entry keeps text at full contrast from the first frame; only the
        // exit fade follows the spring so the backdrop can clear quickly.
        let opacity = if self.guard.borrow().is_closing() {
            progress
        } else {
            motion::entry_opacity()
        };
        self.bin.set_progress(progress, opacity);
    }

    fn stop_tick(&self) {
        if let Some(id) = self.tick.take() {
            id.remove();
        }
        self.clock.borrow_mut().idle();
    }

    fn cancel_deadline(&self) {
        if let Some(source) = self.hide_source.borrow_mut().take() {
            source.remove();
        }
    }

    fn schedule_deadline(self: &Rc<Self>, generation: u64) {
        self.cancel_deadline();
        let this = Rc::clone(self);
        let source =
            glib::timeout_add_local_once(Duration::from_millis(CLOSE_DEADLINE_MS), move || {
                *this.hide_source.borrow_mut() = None;
                if !this.guard.borrow().deadline_fires(generation) {
                    return;
                }
                this.guard.borrow_mut().finish();
                this.stop_tick();
                if let Some(window) = this.window.upgrade() {
                    window.hide();
                }
            });
        *self.hide_source.borrow_mut() = Some(source);
    }

    fn hide_now(&self) {
        self.cancel_deadline();
        self.guard.borrow_mut().finish();
        self.stop_tick();
        if let Some(window) = self.window.upgrade() {
            window.hide();
        }
    }

    fn start_tick(self: &Rc<Self>) {
        if self.tick.borrow().is_some() {
            return;
        }
        let this = Rc::clone(self);
        let id = self.bin.add_tick_callback(move |_, frame_clock| {
            // A config reload that enables reduced motion during close hides
            // at once instead of waiting for the spring or the deadline.
            if this.guard.borrow().is_closing() && window_speed() <= 0.0 {
                this.hide_now();
                return glib::ControlFlow::Break;
            }
            let dt = this.clock.borrow_mut().tick(frame_clock.frame_time());
            let moving = this.spring.borrow_mut().step(dt);
            this.apply();
            if moving {
                return glib::ControlFlow::Continue;
            }
            // The callback ends itself, so drop the id without removing it.
            this.tick.borrow_mut().take();
            this.clock.borrow_mut().idle();
            if this.guard.borrow().is_closing() {
                this.hide_now();
            }
            glib::ControlFlow::Break
        });
        *self.tick.borrow_mut() = Some(id);
    }

    fn enter(self: &Rc<Self>) {
        self.stop_tick();
        self.cancel_deadline();
        self.guard.borrow_mut().cancel();
        let speed = window_speed();
        let mut spring = self.spring.borrow_mut();
        if speed <= 0.0 {
            spring.snap_to(1.0);
            drop(spring);
            self.apply();
            return;
        }
        spring.set_config(motion::scaled(SpringConfig::ENTRY, speed));
        spring.snap_to(0.0);
        spring.set_target(1.0);
        drop(spring);
        self.apply();
        self.start_tick();
    }

    fn reopen(self: &Rc<Self>) {
        if !self.guard.borrow().is_closing() {
            return;
        }
        self.cancel_deadline();
        self.guard.borrow_mut().cancel();
        let speed = window_speed();
        let mut spring = self.spring.borrow_mut();
        spring.set_config(motion::scaled(SpringConfig::ENTRY, speed.max(0.1)));
        spring.set_target(1.0);
        drop(spring);
        self.apply();
        self.start_tick();
    }

    fn close(self: &Rc<Self>) {
        let Some(window) = self.window.upgrade() else {
            return;
        };
        if !window.is_visible() || self.guard.borrow().is_closing() {
            return;
        }
        let speed = window_speed();
        if speed <= 0.0 {
            self.hide_now();
            return;
        }
        let generation = self.guard.borrow_mut().begin();
        let mut spring = self.spring.borrow_mut();
        spring.set_config(motion::scaled(SpringConfig::exit(), speed));
        spring.set_exit_target(0.0);
        drop(spring);
        self.apply();
        self.start_tick();
        self.schedule_deadline(generation);
    }

    fn reset(&self) {
        cancel_cascade();
        self.stop_tick();
        self.cancel_deadline();
        self.guard.borrow_mut().cancel();
        self.spring.borrow_mut().snap_to(0.0);
        self.apply();
    }
}

/// Wraps `child` in a motion bin, makes it the window child and animates the
/// window every time it is shown. Hiding through `close` plays the exit first.
pub fn install(window: &ApplicationWindow, child: &impl IsA<Widget>) {
    let bin = MotionBin::new(child);
    window.set_child(Some(&bin));
    let motion = Rc::new(Motion {
        window: window.downgrade(),
        bin,
        spring: RefCell::new(Spring::new(SpringConfig::ENTRY, 0.0, REST_EPSILON)),
        clock: RefCell::new(FrameClock::default()),
        tick: RefCell::new(None),
        guard: RefCell::new(CloseGuard::default()),
        hide_source: RefCell::new(None),
    });
    motion.apply();
    {
        let motion = Rc::clone(&motion);
        window.connect_show(move |_| motion.enter());
    }
    {
        let motion = Rc::clone(&motion);
        window.connect_hide(move |_| motion.reset());
    }
    CURRENT.with(|current| *current.borrow_mut() = Some(motion));
}

fn with_motion<R>(f: impl FnOnce(&Rc<Motion>) -> R) -> Option<R> {
    let motion = CURRENT.with(|current| current.borrow().clone())?;
    Some(f(&motion))
}

/// Plays the exit spring, then hides. Hides at once when motion is off.
pub fn close(window: &impl IsA<Widget>) {
    if with_motion(|motion| motion.close()).is_none() {
        window.hide();
    }
}

/// True while the exit spring runs and the window is still on screen.
pub fn is_closing() -> bool {
    with_motion(|motion| motion.guard.borrow().is_closing()).unwrap_or(false)
}

/// Hides at once when a config reload enables reduced motion mid-close.
pub fn hide_now_if_reduced(window: &impl IsA<Widget>) {
    let reduced = window_speed() <= 0.0;
    let closing = with_motion(|motion| motion.guard.borrow().is_closing()).unwrap_or(false);
    if reduced && closing {
        with_motion(|motion| motion.hide_now());
    } else if !closing {
        let _ = window;
    }
}

/// Turns a running exit back into an entry from the current position.
pub fn reopen() {
    with_motion(|motion| motion.reopen());
}

/// One result row waiting to fade in.
struct RowFade {
    row: Widget,
    delay: f64,
    spring: Spring,
}

thread_local! {
    static LIST_TICK: RefCell<Option<TickCallbackId>> = const { RefCell::new(None) };
}

fn cancel_cascade() {
    if let Some(id) = LIST_TICK.with(|tick| tick.borrow_mut().take()) {
        id.remove();
    }
}

/// Fades the rows of `list` in one after another. Call when the list appears,
/// not on every keystroke. Does nothing when list motion is off.
pub fn cascade_in(list: &ListBox) {
    cancel_cascade();
    let system_reduced = gtk4::Settings::default().is_some_and(|s| !s.is_gtk_enable_animations());
    let speed = config::get()
        .motion
        .effective_speed(Surface::List, system_reduced);
    if speed <= 0.0 {
        return;
    }
    let fade = motion::scaled(SpringConfig::critical(420.0, 1.0), speed);
    let mut rows = Vec::new();
    let mut index = 0;
    let mut child = list.first_child();
    while let Some(row) = child {
        child = row.next_sibling();
        row.set_opacity(0.0);
        rows.push(RowFade {
            row,
            delay: motion::cascade_delay_ms(index, speed) / 1000.0,
            spring: {
                let mut spring = Spring::new(fade, 0.0, REST_EPSILON);
                spring.set_target(1.0);
                spring
            },
        });
        index += 1;
    }
    if rows.is_empty() {
        return;
    }
    let state = RefCell::new((rows, FrameClock::default(), 0.0_f64));
    let id = list.add_tick_callback(move |_, frame_clock| {
        let mut state = state.borrow_mut();
        let (rows, clock, elapsed) = &mut *state;
        let dt = clock.tick(frame_clock.frame_time());
        *elapsed += dt;
        let mut moving = false;
        for fade in rows.iter_mut() {
            if *elapsed < fade.delay {
                moving = true;
                continue;
            }
            moving |= fade.spring.step(dt);
            fade.row.set_opacity(fade.spring.value().clamp(0.0, 1.0));
        }
        if moving {
            glib::ControlFlow::Continue
        } else {
            LIST_TICK.with(|tick| tick.borrow_mut().take());
            glib::ControlFlow::Break
        }
    });
    LIST_TICK.with(|tick| *tick.borrow_mut() = Some(id));
}
