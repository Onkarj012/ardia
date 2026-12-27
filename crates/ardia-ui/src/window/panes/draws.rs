use gpui::{AnyElement, App, IntoElement, ParentElement, Styled, Window, div, prelude::*};

use super::{CardSpec, SidebarSpec};
use crate::scale::px;
use crate::window::chrome::Chrome;
use crate::window::layout::Rect;
use crate::window::place_at::PlaceAt;

#[derive(Clone, Copy, PartialEq)]
pub struct TabStripSpec {
    pub rect: Rect,
    pub sink: f32,
}

pub fn draw_tab_strip(c: &Chrome, spec: &TabStripSpec, _: &mut Window, _: &mut App) -> AnyElement {
    crate::sidebar::tab_strip::with_selected_sink(spec.sink, || {
        gpui::hot_call!(crate::sidebar::tab_strip::tab_strip, &c.ink(), spec.rect)
    })
}

pub(super) fn stationary(view: gpui::AnyView, clip: Rect, fresh: bool) -> AnyElement {
    let bounds = gpui::Bounds::new(
        gpui::point(px(clip.x), px(clip.y)),
        gpui::size(px(clip.w), px(clip.h)),
    );
    div()
        .id("stationary-dock")
        .absolute()
        .inset_0()
        .child(view.stationary_clip(bounds, fresh))
        .into_any_element()
}

pub fn draw_sidebar(
    c: &Chrome,
    spec: &SidebarSpec,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    crate::sidebar::group_list::motion::with_folds(window, cx, |window| {
        if c.layout.sidebar.is_some() {
            gpui::hot_call!(crate::sidebar::docked_sidebar, c, window, spec.rect)
        } else {
            gpui::hot_call!(crate::sidebar::sidebar_body, c, window)
        }
    })
}

fn band_contents(
    c: &Chrome,
    bar: Rect,
    band: f32,
    width: f32,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let bookmarks = (band - bar.h).max(0.0);
    let toolbar_rect = Rect::new(0.0, 0.0, bar.w, bar.h);
    crate::sidebar::header::window_drag(div())
        .id("full-width-band")
        .size_full()
        .relative()
        .child(
            div()
                .absolute()
                .left(px(bar.x))
                .top_0()
                .w(px(bar.w))
                .h(px(bar.h))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(gpui::hot_call!(
                    crate::content::toolbar::toolbar,
                    c,
                    toolbar_rect,
                    None
                )),
        )
        .when(bookmarks > 0.0, |this| {
            this.child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(bar.h))
                    .w(px(width))
                    .h(px(bookmarks))
                    .child(crate::chrome_slots::compose(
                        crate::chrome_slots::SlotId::BookmarksBar,
                        c.window.id.as_str(),
                        None,
                        || {
                            gpui::hot_call!(
                                crate::bookmarks_bar::bookmarks_bar,
                                c,
                                width,
                                window,
                                cx
                            )
                        },
                    )),
            )
        })
}

pub fn draw_band(c: &Chrome, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    if c.layout.band <= 0.0 {
        return None;
    }
    let bar = c.layout.band_toolbar_rect()?;
    let band = c.layout.band;
    let width = c.layout.width;
    Some(
        div()
            .absolute()
            .left_0()
            .top_0()
            .w(px(width))
            .h(px(band))
            .child(band_contents(c, bar, band, width, window, cx))
            .into_any_element(),
    )
}

pub fn draw_floating_band(
    c: &Chrome,
    window: &mut Window,
    cx: &mut App,
    keep_vibrancy_active: bool,
    painted_backdrop: Option<crate::window::backdrop_fallback::PanelFallback>,
) -> Option<AnyElement> {
    let rect = c.layout.band_peek()?;
    let bar = c.layout.band_toolbar_rect()?;
    let body = band_contents(c, bar, rect.h, rect.w, window, cx);
    Some(
        crate::sidebar::peek_backdrop::floating_card(
            div()
                .id("full-width-band-peek")
                .debug_selector(|| "full-width-band-peek".into()),
            c.look,
            crate::sidebar::peek_backdrop::FloatingCard {
                backdrop_id: "band-peek-backdrop",
                window: [c.layout.width, c.layout.height],
                rect,
                radius: 0.0,
                keep_active: keep_vibrancy_active,
                painted: painted_backdrop,
                elevation: 1.0,
            },
            body,
        )
        .into_any_element(),
    )
}

pub fn draw_card(c: &Chrome, spec: &CardSpec, window: &mut Window, cx: &mut App) -> AnyElement {
    let card = spec.card;
    let toolbar_row = spec.toolbar_row;
    let bookmarks_bar = spec.bookmarks_bar;
    let share_bar = spec.share_bar;
    div()
        .id("content-card")
        .debug_selector(|| "content-card".into())
        .place_at(card)
        .rounded(px(c.layout.frame.radius))
        .map(|this| crate::content::split_view::card_fill(this, c, card, c.p.card))
        .when(toolbar_row > 0.0 && !spec.collapsed_toolbar, |this| {
            this.child(match c.active {
                Some(tab) if spec.developer_bar => {
                    gpui::hot_call!(crate::content::developer_bar::developer_bar, c, tab, card.w)
                }
                _ => gpui::hot_call!(crate::content::toolbar::toolbar, c, card, None),
            })
        })
        .when(bookmarks_bar > 0.0, |this| {
            this.child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(toolbar_row))
                    .w(px(card.w))
                    .h(px(bookmarks_bar))
                    .child(crate::chrome_slots::compose(
                        crate::chrome_slots::SlotId::BookmarksBar,
                        c.window.id.as_str(),
                        None,
                        || {
                            gpui::hot_call!(
                                crate::bookmarks_bar::bookmarks_bar,
                                c,
                                card.w,
                                window,
                                cx
                            )
                        },
                    )),
            )
        })
        .when(share_bar > 0.0, |this| {
            this.child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(toolbar_row + bookmarks_bar))
                    .w(px(card.w))
                    .h(px(share_bar))
                    .overflow_hidden()
                    .children(
                        spec.share_tab.as_ref().and_then(|tab| {
                            gpui::hot_call!(crate::media::share::share_bar, c, tab)
                        }),
                    ),
            )
        })
        .into_any_element()
}
