use std::sync::Arc;

use ardia_state::actions::Action;
use ardia_state::tabs::Tab;
use ardia_state::{BrowserState, WindowId};
use ardia_theme::layout::toolbar;
use gpui::{AnyElement, MouseButton, ParentElement, Styled, div, prelude::*};

use super::{
    Bar, FIELD_MIN_WIDTH, NewTabTrail, PaneBadges, ToolbarPlan, items_fitting, minimum_slots,
    send_all, trailing_items, trailing_layout,
};
use crate::msg::Msg;
use crate::primitives::controls::IconButton;
use crate::primitives::icons::Icon;
use crate::scale::px;
use crate::sidebar::header::window_menu;
use crate::window::chrome::Chrome;

pub struct LeadingButtons {
    pub sidebar_toggle: bool,
    pub home: bool,
}

impl LeadingButtons {
    pub fn field_left(&self, row: &toolbar::ToolbarRow) -> f32 {
        row.field_left(self.sidebar_toggle) + if self.home { row.button_pitch() } else { 0.0 }
    }
}

pub fn plan_for(
    row: &toolbar::ToolbarRow,
    card_width: f32,
    card_radius: f32,
    buttons: LeadingButtons,
    casting: bool,
    actions: usize,
    trail: NewTabTrail,
) -> ToolbarPlan {
    let field_left = buttons.field_left(row);
    let alone = trailing_layout(row, 0, card_radius);
    let room = card_width - field_left - FIELD_MIN_WIDTH - alone.items_right - alone.field_right;
    let needed = minimum_slots(casting, actions);
    let end = card_width - trailing_layout(row, needed, card_radius).field_right;
    let minimum = PaneBadges::default().field_min(row);
    let mut slots = items_fitting(row, room);
    if end >= minimum + row.button {
        slots = slots.max(needed);
    }
    let demand = (casting, actions, slots.min(needed));
    let items = trail
        .items(row, card_width - field_left, card_radius, demand)
        .unwrap_or_else(|| trailing_items(casting, actions, slots));
    let trailing = trailing_layout(row, items.count(), card_radius);
    let mut plan = ToolbarPlan {
        leading_extra: 0.,
        toggle_end: if buttons.sidebar_toggle {
            toolbar::ICON_CENTERS[0] + row.button / 2.0
        } else {
            0.0
        },
        navigation_left: None,
        items,
        trailing,
        field_left,
        field_width: card_width - field_left - trailing.field_right,
    };
    let (floor, controls) = trail.reserved_field(minimum);
    plan.reserve_field(row, floor, controls);
    plan.field_width = plan.field_width.max(0.0);
    plan
}

pub(super) fn home_button(
    c: &Chrome,
    bar: &Bar,
    center: f32,
    tab: Option<&Arc<Tab>>,
    focus: Option<Msg>,
) -> AnyElement {
    let row = bar.row;
    let navigate = match tab {
        Some(tab) => Msg::Navigate {
            tab: tab.id.clone(),
            input: crate::pages::InternalPage::NewTab.url(),
        },
        None => Msg::command("newTab"),
    };
    let msgs: Vec<Msg> = focus.into_iter().chain([navigate]).collect();
    div()
        .debug_selector(|| "toolbar-home".into())
        .on_mouse_down(MouseButton::Right, window_menu::control_press)
        .absolute()
        .left(px(center - row.button / 2.0))
        .top(px(row.center - row.button / 2.0))
        .child(
            IconButton::new("toolbar-home", Icon::House, c.p)
                .selector("toolbar-home")
                .square(row.button, row.button_radius)
                .glyph(toolbar::GLYPH)
                .color(bar.ink.icon)
                .fills(bar.ink.hover, bar.ink.pressed)
                .tooltip("Home", c.p)
                .on_click(send_all(c.emit, msgs)),
        )
        .into_any_element()
}

pub fn sidebar_toggle_action(in_band: bool, window: WindowId) -> Msg {
    if in_band {
        Msg::Store(Action::ToggleSidebarStyle { window })
    } else {
        Msg::command("toggleSidebar")
    }
}

pub fn sidebar_toggle_tooltip(
    state: &BrowserState,
    in_band: bool,
    rail: bool,
    tabs_shown: bool,
) -> gpui::SharedString {
    if in_band {
        if rail {
            "Expand Sidebar".into()
        } else {
            "Collapse to Icons".into()
        }
    } else {
        crate::content::find_bar::with_shortcut(
            if tabs_shown { "Hide Tabs" } else { "Show Tabs" },
            crate::keybindings::hint(state, "toggleSidebar"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_keeps_its_space_beside_new_tab_menus_and_the_private_cue() {
        let row = &toolbar::REGULAR;
        for incognito_cue in [false, true] {
            let menus = NewTabTrail {
                menus: crate::sidebar::EmptyFieldButtons {
                    bookmarks: true,
                    extensions: true,
                },
                incognito_cue,
            };
            for sidebar_toggle in [false, true] {
                for width in 300..=900 {
                    let width = width as f32;
                    let plan = |trail| {
                        plan_for(
                            row,
                            width,
                            10.0,
                            LeadingButtons {
                                sidebar_toggle,
                                home: true,
                            },
                            false,
                            3,
                            trail,
                        )
                    };
                    let fitted = menus.fitted(0.0, plan);
                    if fitted.navigation_left.is_none() {
                        let home = row.icon_centers(sidebar_toggle)[3] + row.button_pitch();
                        assert!(fitted.field_left >= home + row.button / 2.0);
                    }
                    assert!(fitted.field_left + fitted.trailing.field_right <= width);
                    if incognito_cue {
                        let plain = plan(NewTabTrail::default());
                        assert!(fitted.field_width >= plain.field_width.min(FIELD_MIN_WIDTH));
                    }
                    if width >= 600.0 {
                        assert!(fitted.items.bookmarks && fitted.items.overflow);
                        assert_eq!(fitted.items.actions, 3);
                    }
                }
            }
        }
    }

    #[test]
    fn sidebar_toggle_switches_style_only_in_band_mode() {
        let window = WindowId::new("w1");
        assert_eq!(
            sidebar_toggle_action(true, window.clone()),
            Msg::Store(Action::ToggleSidebarStyle {
                window: window.clone()
            })
        );
        assert_eq!(
            sidebar_toggle_action(false, window),
            Msg::command("toggleSidebar")
        );
    }
}
