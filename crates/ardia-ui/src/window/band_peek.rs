use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ardia_state::platform::{EdgeStripOverPages, PlatformProfile};
use gpui::{
    AnyElement, App, Context, DispatchPhase, Focusable, IntoElement, MouseExitEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Styled, Task, Window, canvas, div, prelude::*,
};

use crate::msg::{Emit, Msg};
use crate::scale::px;
use crate::sidebar::motion_clock;
use crate::sidebar::tab_strip::{PEEK_CLOSE_DEBOUNCE, PEEK_HOVER_HEIGHT};
use crate::window::browser_window::BrowserWindowView;
use crate::window::layout::ChromeLayout;
use crate::window::motion::{Motion, PEEK_MOVE};

const BAND_HOLD_SLACK: f32 = ardia_theme::tokens::space::M;

pub(crate) struct BandPeek {
    motion: Motion,
    out: bool,
    pointer_over: bool,
    leave_at: Option<Instant>,
    timer: Option<Task<()>>,
}

impl Default for BandPeek {
    fn default() -> Self {
        BandPeek {
            motion: Motion::rest(0.0),
            out: false,
            pointer_over: false,
            leave_at: None,
            timer: None,
        }
    }
}

impl BandPeek {
    pub(crate) fn reveal_value(&self, now: Instant) -> f32 {
        self.motion.value(now)
    }

    pub(crate) fn running(&self, now: Instant) -> bool {
        self.motion.running(now)
    }

    pub(crate) fn is_out(&self) -> bool {
        self.out
    }

    pub(crate) fn pointer_over(&self) -> bool {
        self.pointer_over
    }

    pub(crate) fn reset(&mut self) -> bool {
        let was =
            self.out || self.pointer_over || self.leave_at.is_some() || self.motion.target() > 0.0;
        self.motion.snap(0.0);
        self.out = false;
        self.pointer_over = false;
        self.leave_at = None;
        self.timer = None;
        was
    }

    pub(crate) fn reveal_now(&mut self) -> bool {
        let changed = !self.out || self.leave_at.is_some() || self.motion.target() < 1.0;
        self.out = true;
        self.leave_at = None;
        self.timer = None;
        self.motion.snap(1.0);
        changed
    }

    pub(crate) fn set_pointer(
        &mut self,
        over: bool,
        held: bool,
        reduce: bool,
        now: Instant,
    ) -> (bool, Option<Instant>) {
        self.pointer_over = over;
        if over {
            self.leave_at = None;
            self.timer = None;
            if !self.out {
                self.out = true;
                self.move_to(1.0, reduce, now);
                return (true, None);
            }
            return (false, None);
        }
        if !self.out || held {
            if held {
                self.leave_at = None;
                self.timer = None;
            }
            return (false, None);
        }
        if self.leave_at.is_none() {
            let at = now + PEEK_CLOSE_DEBOUNCE;
            self.leave_at = Some(at);
            return (false, Some(at));
        }
        (false, None)
    }

    pub(crate) fn sync_held(
        &mut self,
        held: bool,
        pointer_inside: bool,
        reduce: bool,
        now: Instant,
    ) -> (bool, Option<Instant>) {
        if held {
            self.leave_at = None;
            self.timer = None;
            if !self.out {
                self.out = true;
                self.move_to(1.0, reduce, now);
                return (true, None);
            }
            return (false, None);
        }
        if self.out && !self.pointer_over && !pointer_inside && self.leave_at.is_none() {
            let at = now + PEEK_CLOSE_DEBOUNCE;
            self.leave_at = Some(at);
            return (false, Some(at));
        }
        (false, None)
    }

    pub(crate) fn due(&mut self, held: bool, reduce: bool, now: Instant) -> bool {
        self.timer = None;
        let Some(at) = self.leave_at else {
            return false;
        };
        if now < at {
            return false;
        }
        self.leave_at = None;
        if held || self.pointer_over {
            return false;
        }
        if self.out {
            self.out = false;
            self.move_to(0.0, reduce, now);
            return true;
        }
        false
    }

    fn move_to(&mut self, target: f32, reduce: bool, now: Instant) {
        let (duration, curve) = PEEK_MOVE;
        self.motion.go(
            target,
            if reduce { Duration::ZERO } else { duration },
            curve,
            now,
        );
    }
}

pub(crate) fn trigger_band(layout: &ChromeLayout) -> f32 {
    layout.edge_band.max(PEEK_HOVER_HEIGHT)
}

pub(crate) fn hold_band(layout: &ChromeLayout) -> f32 {
    layout.band_height() + BAND_HOLD_SLACK
}

pub(crate) fn over_top_edge(x: f32, y: f32, width: f32, trigger: f32) -> bool {
    (0.0..=width).contains(&x) && (0.0..trigger).contains(&y)
}

pub(crate) fn over_band_area(x: f32, y: f32, width: f32, hold: f32) -> bool {
    (0.0..=width).contains(&x) && (0.0..=hold).contains(&y)
}

impl BrowserWindowView {
    pub(crate) fn full_width_options(
        &self,
        id: &str,
        now: Instant,
    ) -> crate::window::layout::FullWidthOptions {
        let settings = &self.state.settings;
        crate::window::layout::FullWidthOptions {
            auto_hide: settings.full_width_toolbar && settings.auto_hide_chrome.hides_toolbar(),
            reveal: self.band_peek.reveal_value(now),
            rail: settings.full_width_toolbar && self.state.sidebar_style(id).is_icons(),
        }
    }

    pub(crate) fn band_overlay(
        &self,
        chrome: &crate::window::chrome::Chrome,
        band_edge: Option<AnyElement>,
        root_replaced: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        if root_replaced {
            return Vec::new();
        }
        let keep_active = self.holds_key_appearance(cx);
        let painted = self.backdrop.panel_fallback(window);
        let mut out = Vec::new();
        if let Some(edge) = band_edge {
            out.push(edge);
        }
        if let Some(band) =
            crate::window::panes::draw_floating_band(chrome, window, cx, keep_active, painted)
        {
            out.push(band);
        }
        out
    }

    pub(crate) fn band_peek_held(&self, bookmarks_held: bool, window: &Window, cx: &App) -> bool {
        let id = self.window_id.as_str();
        let chrome = self.state.window(id).map(|w| &w.chrome);
        let command_open = self.panel.is_open() && !self.panel.is_hero();
        let address_focused = self.panel.input.focus_handle(cx).is_focused(window);
        let popover_open = chrome.is_some_and(|c| c.popover.is_some() || c.downloads_open);
        command_open
            || address_focused
            || popover_open
            || self.overlays.history_open()
            || self.host.extension_popup(&self.window_id).is_some()
            || self.host.pin_dialog_open(&self.window_id)
            || self.host.extension_install(&self.window_id).is_some()
            || self.site.zoom_bubble()
            || self.ui.menu.is_some()
            || crate::window::hover_hold::native_menu_shown_in(self.gpui_window)
            || bookmarks_held
    }

    pub(crate) fn reveal_band_for_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.layout.is_some_and(|l| l.band_auto_hide()) {
            return;
        }
        if self.band_peek.reveal_now() {
            window.refresh();
            cx.notify();
        }
    }

    pub(crate) fn band_edge_hover(
        &mut self,
        over: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.layout.is_some_and(|l| l.band_auto_hide()) {
            return;
        }
        let bookmarks_held = crate::bookmarks_bar::holds_band(&self.window_id, cx);
        let held = self.band_peek_held(bookmarks_held, window, cx);
        let reduce = self.reduce_motion(cx);
        let now = motion_clock::now();
        let (opened, hide_at) = self.band_peek.set_pointer(over, held, reduce, now);
        if opened && !reduce {
            window.hold_interactive_motion();
        }
        self.schedule_band_close(hide_at, window, cx);
        if opened {
            cx.notify();
        }
    }

    fn schedule_band_close(
        &mut self,
        at: Option<Instant>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.band_peek.leave_at.is_none() {
            self.band_peek.timer = None;
        }
        let Some(at) = at else {
            return;
        };
        let wait = at.saturating_duration_since(motion_clock::now());
        if wait.is_zero() {
            self.band_peek.timer = None;
            self.band_close_due(window, cx);
            return;
        }
        self.band_peek.timer = Some(cx.spawn_in(window, async move |view, cx| {
            motion_clock::sleep_until(cx.background_executor().clone(), at).await;
            let _ = view.update_in(cx, |view, window, cx| view.band_close_due(window, cx));
        }));
    }

    fn band_close_due(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bookmarks_held = crate::bookmarks_bar::holds_band(&self.window_id, cx);
        let held = self.band_peek_held(bookmarks_held, window, cx);
        let reduce = self.reduce_motion(cx);
        if self.band_peek.due(held, reduce, motion_clock::now()) {
            if !reduce {
                window.hold_interactive_motion();
            }
            cx.notify();
        }
    }

    pub(crate) fn sync_band_peek(
        &mut self,
        layout: &ChromeLayout,
        bookmarks_held: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !layout.band_auto_hide() {
            if self.band_peek.reset() {
                cx.defer_in(window, |_, _, cx| cx.notify());
            }
            return None;
        }
        let held = self.band_peek_held(bookmarks_held, window, cx);
        let reduce = self.reduce_motion(cx);
        let now = motion_clock::now();
        let trigger = trigger_band(layout);
        let hold = hold_band(layout);
        let (mx, my) = crate::scale::logical_point(window.mouse_position());
        let pointer_inside = window.is_window_hovered()
            && if self.band_peek.is_out() {
                over_band_area(mx, my, layout.width, hold)
            } else {
                over_top_edge(mx, my, layout.width, trigger)
            };
        let (opened, hide_at) = self.band_peek.sync_held(held, pointer_inside, reduce, now);
        if opened {
            cx.defer_in(window, |_, _, cx| cx.notify());
        }
        if hide_at.is_some() {
            self.schedule_band_close(hide_at, window, cx);
        }
        let over_page = if layout.frame.inset < trigger {
            PlatformProfile::for_os(crate::window::caption_buttons::platform())
                .input
                .edge_strip_over_pages
        } else {
            EdgeStripOverPages::LeftToPage
        };
        Some(band_edge_watch(
            &self.emit,
            layout.width,
            trigger,
            hold,
            self.band_peek.is_out(),
            self.band_peek.pointer_over(),
            over_page,
        ))
    }
}

fn band_edge_watch(
    emit: &Emit,
    width: f32,
    trigger: f32,
    hold: f32,
    out: bool,
    reported: bool,
    over_page: EdgeStripOverPages,
) -> AnyElement {
    let emit = emit.clone();
    let listener = canvas(
        move |_, window, _| {
            if over_page == EdgeStripOverPages::InputRegion {
                let strip = gpui::Bounds::new(
                    gpui::point(px(0.0), px(0.0)),
                    gpui::size(px(width), px(trigger)),
                );
                window.insert_hitbox(strip, gpui::HitboxBehavior::Normal);
            }
        },
        move |_, _, window, _| {
            let last = Rc::new(Cell::new(reported));
            let moved = (emit.clone(), Rc::clone(&last));
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let (x, y) = crate::scale::logical_point(event.position);
                let dragging = event.pressed_button.is_some() || cx.has_active_drag();
                let over = if out {
                    over_band_area(x, y, width, hold)
                } else {
                    !dragging && over_top_edge(x, y, width, trigger)
                };
                if over != moved.1.get() {
                    moved.1.set(over);
                    moved.0.send(Msg::BandEdgeHover(over), window, cx);
                }
            });
            let exited = (emit.clone(), Rc::clone(&last));
            window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !exited.1.get() {
                    return;
                }
                exited.1.set(false);
                exited.0.send(Msg::BandEdgeHover(false), window, cx);
            });
            let released = (emit.clone(), last);
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !out {
                    return;
                }
                let (x, y) = crate::scale::logical_point(event.position);
                let over = over_band_area(x, y, width, hold);
                if over != released.1.get() {
                    released.1.set(over);
                    released.0.send(Msg::BandEdgeHover(over), window, cx);
                }
            });
        },
    )
    .absolute()
    .size_0();
    if over_page != EdgeStripOverPages::PageHole {
        return listener.into_any_element();
    }
    div()
        .id("band-peek-edge")
        .debug_selector(|| "band-peek-edge".into())
        .absolute()
        .left_0()
        .top_0()
        .w(px(width))
        .h(px(trigger))
        .child(crate::content::web_slot::page_hole(0.0))
        .child(listener)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hovering_top_edge_slides_band_in_without_overshoot_and_hides_after_leave() {
        let t0 = Instant::now();
        let mut peek = BandPeek::default();
        assert_eq!(peek.reveal_value(t0), 0.0);
        assert!(!peek.is_out());

        let (opened, hide) = peek.set_pointer(true, false, false, t0);
        assert!(opened);
        assert!(hide.is_none());
        assert!(peek.is_out());
        assert_eq!(peek.reveal_value(t0), 0.0);
        let mid = peek.reveal_value(t0 + PEEK_MOVE.0 / 2);
        assert!(mid > 0.5 && mid < 1.0, "mid={mid}");
        assert_eq!(peek.reveal_value(t0 + PEEK_MOVE.0), 1.0);
        assert!(!peek.running(t0 + PEEK_MOVE.0));

        let t1 = t0 + PEEK_MOVE.0;
        let (opened, hide) = peek.set_pointer(false, false, false, t1);
        assert!(!opened);
        let due = hide.expect("scheduled close");
        assert_eq!(due, t1 + PEEK_CLOSE_DEBOUNCE);
        assert!(!peek.due(false, false, t1 + PEEK_CLOSE_DEBOUNCE / 2));
        assert!(peek.is_out());
        assert!(peek.due(false, false, due));
        assert!(!peek.is_out());
        assert_eq!(peek.reveal_value(due + PEEK_MOVE.0), 0.0);
    }

    #[test]
    fn held_band_stays_open_on_leave_and_closes_once_released() {
        let t0 = Instant::now();
        let mut peek = BandPeek::default();
        assert!(peek.reveal_now());
        assert_eq!(peek.reveal_value(t0), 1.0);
        assert!(peek.is_out());

        let (_, hide) = peek.set_pointer(false, true, false, t0);
        assert!(hide.is_none());
        assert!(peek.is_out());

        let (_, hide) = peek.sync_held(false, false, false, t0);
        let due = hide.expect("close scheduled once hold drops");
        assert!(peek.due(false, false, due));
        assert!(!peek.is_out());
    }

    #[gpui::test]
    fn native_menu_in_window_holds_auto_hidden_band_open(cx: &mut gpui::TestAppContext) {
        let _clock = crate::tests::support::SteppedClock::start();
        let browser = crate::tests::support::Browser::open(cx);
        let other = crate::tests::support::Browser::open(cx);
        browser.act(
            cx,
            ardia_state::Action::UpdateSettings {
                patch: ardia_state::settings::SettingsPatch::new()
                    .set("fullWidthToolbar", true)
                    .set("autoHideChrome", "toolbar"),
                from_sync: false,
            },
        );
        browser.redraw(cx);

        let other_hold = crate::window::hover_hold::native_menu_hold(other.handle.window_id());
        let held_by_other = browser.update(cx, |view, window, cx| {
            view.band_peek_held(false, window, cx)
        });
        assert!(!held_by_other);
        drop(other_hold);

        crate::tests::support::send_and_park(&browser, cx, Msg::BandEdgeHover(true));
        browser.redraw(cx);
        assert!(browser.view(cx, |view| view.band_peek.is_out()));

        let hold = crate::window::hover_hold::native_menu_hold(browser.handle.window_id());
        assert!(browser.view(cx, |view| view.ui().menu.is_none()));
        assert!(browser.update(cx, |view, window, cx| {
            view.band_peek_held(false, window, cx)
        }));

        crate::tests::support::send_and_park(&browser, cx, Msg::BandEdgeHover(false));
        let wait = PEEK_CLOSE_DEBOUNCE + Duration::from_millis(50);
        motion_clock::advance(wait);
        cx.executor().advance_clock(wait);
        cx.run_until_parked();
        browser.redraw(cx);
        assert!(browser.view(cx, |view| view.band_peek.is_out()));

        drop(hold);
        crate::tests::support::send_and_park(&browser, cx, Msg::NativeMenuClosed);
        motion_clock::advance(wait);
        cx.executor().advance_clock(wait);
        cx.run_until_parked();
        browser.redraw(cx);
        assert!(!browser.view(cx, |view| view.band_peek.is_out()));
    }
}
