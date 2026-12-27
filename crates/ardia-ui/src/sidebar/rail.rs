use std::sync::Arc;

use ardia_state::model::SidebarSide;
use ardia_state::tabs::Tab;
use ardia_theme::layout::{panel, sidebar};
use gpui::{
    Anchor, AnyElement, IntoElement, MouseButton, ParentElement, SharedString, Styled, anchored,
    deferred, div, point, prelude::*,
};

use crate::msg::{MenuTarget, Msg};
use crate::primitives::a11y::Accessible;
use crate::primitives::controls::{IconButton, TabControl, field_metrics, text_field, tooltip};
use crate::primitives::icons::Icon;
use crate::primitives::shapes::Divider;
use crate::primitives::tokens::{icon_size, space};
use crate::scale::px;
use crate::sidebar::model::{Entry, Sections};
use crate::sidebar::{mouse_buttons, row_look, tab_row};
use crate::window::chrome::Chrome;

#[derive(Clone, Debug, Default)]
pub struct RailTabs {
    pub pinned: Vec<Arc<Tab>>,
    pub unpinned: Vec<Arc<Tab>>,
}

fn collect_entries(entries: &[Entry], out: &mut Vec<Arc<Tab>>) {
    for entry in entries {
        match entry {
            Entry::Tab { tab, .. } => out.push(Arc::clone(tab)),
            Entry::Split { tabs, .. } => out.extend(tabs.iter().cloned()),
            Entry::Group { children, .. } => collect_entries(children, out),
        }
    }
}

pub fn rail_tabs(sections: &Sections) -> RailTabs {
    let mut pinned = Vec::with_capacity(sections.tiles.len() + sections.pinned.len());
    pinned.extend(sections.tiles.iter().cloned());
    collect_entries(&sections.pinned, &mut pinned);
    let mut unpinned = Vec::with_capacity(sections.unpinned.len());
    collect_entries(&sections.unpinned, &mut unpinned);
    RailTabs { pinned, unpinned }
}

fn rail_rename_popover(c: &Chrome) -> AnyElement {
    let surface = c.surface();
    let side = c.state.sidebar_side(c.window.id.as_str());
    let horizontal_gap = sidebar::INSET + space::S;
    let (anchor_edge, anchor, dx) = match side {
        SidebarSide::Left => (
            div().absolute().top_0().left_full(),
            Anchor::TopLeft,
            horizontal_gap,
        ),
        SidebarSide::Right => (
            div().absolute().top_0().left_0(),
            Anchor::TopRight,
            -horizontal_gap,
        ),
    };
    let dy = -(field_metrics::TEXT_HEIGHT + 2.0 * space::S - sidebar::ROW_HEIGHT) / 2.0;
    let panel = crate::popovers::panel::surface(
        "rail-rename",
        crate::sidebar::tile_letters::WIDTH,
        surface.p,
    )
    .debug_selector(|| "rail-rename-popover".into())
    .p(px(space::S))
    .on_mouse_down(MouseButton::Middle, |_, _, cx| cx.stop_propagation())
    .child(
        div()
            .w_full()
            .debug_selector(|| "rename-input".into())
            .child(text_field(c.rename_input, surface.p, false)),
    );
    anchor_edge
        .child(
            deferred(
                anchored()
                    .anchor(anchor)
                    .offset(point(px(dx), px(dy)))
                    .snap_to_window_with_margin(px(panel::POPOVER_MARGIN))
                    .child(panel),
            )
            .with_priority(3),
        )
        .into_any_element()
}

fn rail_tab(c: &Chrome, tab: &Arc<Tab>) -> AnyElement {
    let active = c.is_active(&tab.id);
    let selected = !active && c.is_selected(&tab.id);
    let renaming = c.renaming_tab(&tab.id);
    let title = SharedString::from(tab_row::shown_title(c, tab));
    let favicon = if matches!(&tab.pin, Some(pin) if pin.is_tile()) {
        c.tile_favicon(tab)
    } else {
        c.favicon(tab)
    };
    let container = row_look::container_mark(c.state, tab);
    let marks = row_look::shown_marks(c.state, tab, active, false);
    let lift = row_look::favicon_lift(c.look, &favicon);
    let defer_pick = c.layout.peek.is_some()
        || tab_row::holds_selection(c, &tab.id)
        || tab_row::shows_another_split(c, &tab.id);
    let fill = row_look::row_fill(c, active, selected);
    let glow = if fill.glow {
        row_look::selected_glow(c)
    } else {
        Vec::new()
    };
    let id = tab.id.clone();
    let frame = TabControl::frame(
        tab_row::row_id("rail-tab", tab.id.as_str()),
        sidebar::ROW_HEIGHT,
        row_look::chrome_radius(),
    )
    .a11y_button(title.clone())
    .aria_selected(active)
    .debug_selector(move || format!("rail-tab:{}", id.as_str()))
    .relative()
    .flex_none()
    .w_full()
    .justify_center();
    tab_row::paint_row(frame, fill, glow, !renaming, None)
        .when_some(container, |this, mark| {
            this.child(row_look::container_wash(mark, row_look::chrome_radius()))
        })
        .when(!renaming, |row| row.tooltip(tooltip(title, c.p)))
        .on_mouse_down(MouseButton::Left, tab_row::pick(c, tab, defer_pick))
        .on_mouse_up(MouseButton::Left, |_, _, _| {
            crate::press_telemetry::note_press_released()
        })
        .when(defer_pick, |row| {
            row.on_click(tab_row::pick_on_click(c, tab))
        })
        .on_mouse_down(MouseButton::Right, tab_row::menu(c, tab))
        .on_mouse_down(MouseButton::Middle, tab_row::middle_press(c, tab))
        .on_mouse_up(MouseButton::Middle, tab_row::middle_release(c, tab))
        .on_mouse_up_out(MouseButton::Middle, tab_row::middle_cancel(c, tab))
        .child(tab_row::icon_slot(c, tab, active, &favicon, marks, lift))
        .when(renaming, |row| row.child(rail_rename_popover(c)))
        .into_any_element()
}

fn new_tab_button(c: &Chrome) -> AnyElement {
    let emit = c.emit.clone();
    div()
        .flex_none()
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            emit.send(
                Msg::Menu(Some((MenuTarget::NewTab, event.position))),
                window,
                cx,
            );
        })
        .child(
            IconButton::new("rail-new-tab", Icon::Plus, c.p)
                .selector("rail-new-tab")
                .square(sidebar::ROW_HEIGHT, row_look::chrome_radius())
                .glyph(icon_size::XL)
                .color(c.p.text_tab)
                .fills(c.p.tab_hover, c.p.tab_pressed)
                .tooltip(tab_row::new_tab_tooltip(c), c.p)
                .on_click(c.emit.click(Msg::command("newTab"))),
        )
        .into_any_element()
}

pub fn rail_body(c: &Chrome) -> AnyElement {
    let ink = c.ink();
    let c = &ink;
    let tabs = rail_tabs(c.sections);
    let show_divider = !tabs.pinned.is_empty() && !tabs.unpinned.is_empty();
    mouse_buttons::switch_profiles(div().id("sidebar-rail"), c)
        .debug_selector(|| "sidebar-rail".into())
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .pt(px(c.layout.first_row_top))
        .pb(px(sidebar::INSET))
        .px(px(sidebar::INSET))
        .gap(px(space::XS))
        .text_color(c.p.text)
        .child(
            div()
                .id("sidebar-rail-tabs")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(sidebar::ROW_GAP))
                .children(tabs.pinned.iter().map(|tab| rail_tab(c, tab)))
                .when(show_divider, |this| {
                    this.child(
                        div()
                            .debug_selector(|| "sidebar-rail-divider".into())
                            .flex_none()
                            .w_full()
                            .py(px(space::XS))
                            .child(Divider::horizontal(c.p)),
                    )
                })
                .children(tabs.unpinned.iter().map(|tab| rail_tab(c, tab))),
        )
        .child(new_tab_button(c))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ardia_state::BrowserState;
    use ardia_state::actions::{Action, NewTab};
    use ardia_state::model::TabPin;
    use ardia_state::persistence::session::{LoadOptions, SessionData};
    use ardia_state::store::BrowserStore;

    #[test]
    fn rail_tabs_places_tiles_and_pinned_tabs_before_unpinned_tabs() {
        let store = BrowserStore::in_memory(
            BrowserState::from_session(SessionData::fresh(LoadOptions::default()), 0),
            ardia_state::ids::IdGen::with_launch("rail"),
        );
        store
            .dispatch(Action::OpenWindow {
                kind: ardia_state::windows::WindowKind::Main,
                profile: None,
                url: None,
                frame: None,
            })
            .expect("open window");
        let window = store
            .snapshot()
            .windows
            .keys()
            .next()
            .expect("window")
            .clone();
        let make = |url: &str| {
            let before = store.snapshot().windows[&window].tab_ids.clone();
            store
                .dispatch(Action::NewTab {
                    window: window.clone(),
                    tab: NewTab {
                        url: Some(url.to_owned()),
                        ..Default::default()
                    },
                })
                .expect("new tab");
            store.snapshot().windows[&window]
                .tab_ids
                .iter()
                .find(|id| !before.contains(id))
                .expect("created")
                .clone()
        };
        let regular_a = make("https://a.example");
        let pinned_row = make("https://pinned.example");
        let tile = make("https://tile.example");
        let regular_b = make("https://b.example");
        store
            .dispatch(Action::PinTabs {
                tabs: vec![pinned_row.clone()],
                pin: Some(TabPin::Row),
            })
            .expect("pin row");
        store
            .dispatch(Action::PinTabs {
                tabs: vec![tile.clone()],
                pin: Some(TabPin::Tile { folder: None }),
            })
            .expect("pin tile");
        let sections = crate::sidebar::model::sections(&store.snapshot(), window.as_str());
        let rail = rail_tabs(&sections);
        let pinned_ids: Vec<_> = rail.pinned.iter().map(|t| t.id.clone()).collect();
        let unpinned_ids: Vec<_> = rail.unpinned.iter().map(|t| t.id.clone()).collect();
        assert_eq!(pinned_ids, vec![tile, pinned_row]);
        assert!(unpinned_ids.contains(&regular_a));
        assert!(unpinned_ids.contains(&regular_b));
        let pos_a = unpinned_ids.iter().position(|id| id == &regular_a).unwrap();
        let pos_b = unpinned_ids.iter().position(|id| id == &regular_b).unwrap();
        assert!(pos_a < pos_b);
    }

    #[gpui::test]
    fn renaming_a_rail_tab_mounts_editor_popover_and_commits(cx: &mut gpui::TestAppContext) {
        use gpui::Focusable;
        let browser = crate::tests::support::Browser::open(cx);
        browser.act(
            cx,
            Action::UpdateSettings {
                patch: ardia_state::settings::SettingsPatch::new()
                    .set("fullWidthToolbar", true)
                    .set("sidebarStyle", "icons"),
                from_sync: false,
            },
        );
        let tab = browser.new_tab(cx, "https://example.com/");
        browser.redraw(cx);

        let selector: &'static str =
            Box::leak(format!("rail-tab:{}", tab.as_str()).into_boxed_str());
        let tile = browser.drawn(cx, selector);
        let mut visual = browser.visual(cx);
        visual.simulate_click(tile.center(), gpui::Modifiers::none());
        visual.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: tile.center(),
            modifiers: gpui::Modifiers::none(),
            click_count: 2,
            first_mouse: false,
        });
        visual.run_until_parked();

        assert_eq!(
            browser.view(cx, |view| view.ui().rename.clone()),
            Some(crate::msg::RenameTarget::Tab(tab.clone()))
        );
        let input_bounds = browser.drawn(cx, "rename-input");
        assert!(input_bounds.size.width > gpui::px(40.0));
        assert!(input_bounds.size.height > gpui::px(16.0));
        assert!(input_bounds.origin.x >= tile.right());
        let focused_and_rendered = browser.update(cx, |view, window, cx| {
            let handle = view.rename_input.focus_handle(cx);
            handle.is_focused(window) && handle.is_rendered(window)
        });
        assert!(focused_and_rendered);

        browser.typed(cx, "Docs");
        browser.keys(cx, "enter");
        browser.redraw(cx);
        assert_eq!(
            browser
                .state()
                .tab(tab.as_str())
                .and_then(|t| t.custom_title.as_deref()),
            Some("Docs")
        );
        assert!(browser.bounds(cx, "rename-input").is_none());

        crate::tests::support::send_and_park(
            &browser,
            cx,
            Msg::Rename(Some(crate::msg::RenameTarget::Tab(tab.clone()))),
        );
        browser.redraw(cx);
        assert!(browser.bounds(cx, "rename-input").is_some());
        browser.keys(cx, "escape");
        browser.redraw(cx);
        assert!(browser.bounds(cx, "rename-input").is_none());
        assert_eq!(
            browser
                .state()
                .tab(tab.as_str())
                .and_then(|t| t.custom_title.as_deref()),
            Some("Docs")
        );
    }
}
