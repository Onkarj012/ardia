use super::{ActionError, Topics, Tx};
use crate::ids::WindowId;
use crate::model::{EffectiveLayout, Frame, TabLayout};
use crate::settings::{AddressBar, Settings};
use crate::state::BrowserState;
use crate::windows::{BrowserWindow, LAST_WINDOW_PLACEMENT, WindowKind, WindowPlacement};
use serde::Deserialize;
use std::sync::Arc;

impl BrowserState {
    pub fn full_width_band_active(&self, window: &str) -> bool {
        self.settings.full_width_toolbar
            && self.effective_layout(window) == EffectiveLayout::Sidebar
            && self
                .windows
                .get(window)
                .is_some_and(|w| w.kind.shows_sidebar())
            && !self.minimalism_in(window)
    }

    pub fn sidebar_style(&self, window: &str) -> crate::settings::SidebarStyle {
        self.windows
            .get(window)
            .and_then(|w| w.sidebar_style)
            .unwrap_or(self.settings.sidebar_style)
    }

    pub fn default_auto_hides_tabs(&self, window: &str) -> bool {
        self.settings.auto_hide_tabs
            || (self.full_width_band_active(window)
                && self.settings.auto_hide_chrome.hides_sidebar())
    }

    pub fn auto_hides_tabs(&self, window: &str) -> bool {
        self.windows
            .get(window)
            .and_then(|w| w.auto_hide_tabs)
            .unwrap_or_else(|| self.default_auto_hides_tabs(window))
    }

    pub fn last_window_placement(&self) -> Option<WindowPlacement> {
        let saved = self.persisted.extra.get(LAST_WINDOW_PLACEMENT)?;
        WindowPlacement::deserialize(saved)
            .ok()
            .filter(|last| last.frame.is_valid())
    }
}

impl Tx<'_> {
    pub(super) fn toggle_sidebar(&mut self, window: &WindowId) -> Result<(), ActionError> {
        let hidden = self.s.auto_hides_tabs(window.as_str());
        self.edit_window(window, Topics::WINDOWS, |w| {
            w.auto_hide_tabs = Some(!hidden)
        })?;
        Ok(())
    }

    pub(super) fn toggle_sidebar_style(&mut self, window: &WindowId) -> Result<(), ActionError> {
        let next = self.s.sidebar_style(window.as_str()).toggled();
        self.edit_window(window, Topics::WINDOWS, |w| w.sidebar_style = Some(next))?;
        Ok(())
    }

    pub(super) fn is_last_main_window(&self, window: &WindowId) -> bool {
        self.s
            .windows
            .get(window)
            .is_some_and(|w| w.kind == WindowKind::Main)
            && self
                .s
                .windows
                .values()
                .all(|o| o.id == *window || o.kind != WindowKind::Main)
    }

    pub(super) fn remember_last_window_placement(&mut self, w: &BrowserWindow) {
        let Some(frame) = w.frame.filter(Frame::is_valid) else {
            return;
        };
        let placement = WindowPlacement {
            frame,
            maximized: w.maximized,
        };
        if let Ok(saved) = serde_json::to_value(placement) {
            Arc::make_mut(&mut self.s.persisted)
                .extra
                .insert(LAST_WINDOW_PLACEMENT.to_owned(), saved);
        }
    }

    pub(super) fn window_auto_hide_defaults(&self) -> Vec<(WindowId, bool)> {
        self.s
            .windows
            .keys()
            .map(|id| (id.clone(), self.s.default_auto_hides_tabs(id.as_str())))
            .collect()
    }

    pub(super) fn drop_window_overrides(
        &mut self,
        before_settings: &Settings,
        before_defaults: &[(WindowId, bool)],
        tab_layout: bool,
    ) {
        if tab_layout {
            let layouts: Vec<WindowId> = self
                .s
                .windows
                .values()
                .filter(|w| w.tab_layout.is_some())
                .map(|w| w.id.clone())
                .collect();
            for id in layouts {
                if let Some(w) = self.window_mut(&id) {
                    w.tab_layout = None;
                }
            }
        }
        let clear_auto_hide: Vec<WindowId> = before_defaults
            .iter()
            .filter_map(|(id, before)| {
                let has_override = self
                    .s
                    .windows
                    .get(id)
                    .is_some_and(|w| w.auto_hide_tabs.is_some());
                (has_override && self.s.default_auto_hides_tabs(id.as_str()) != *before)
                    .then(|| id.clone())
            })
            .collect();
        for id in clear_auto_hide {
            if let Some(w) = self.window_mut(&id) {
                w.auto_hide_tabs = None;
            }
        }
        let closed_auto_hide = |settings: &Settings, layout: Option<TabLayout>| {
            let effective = EffectiveLayout::of(
                layout.unwrap_or(settings.tab_layout),
                settings.address_bar == AddressBar::Sidebar || settings.minimalism_mode,
            );
            let full_width_band = settings.full_width_toolbar
                && effective == EffectiveLayout::Sidebar
                && !settings.minimalism_mode;
            settings.auto_hide_tabs
                || (full_width_band && settings.auto_hide_chrome.hides_sidebar())
        };
        let saved = self.s.closed.windows.iter().any(|c| {
            let after_layout = if tab_layout {
                None
            } else {
                c.window.tab_layout
            };
            let auto_hide_changed = closed_auto_hide(before_settings, c.window.tab_layout)
                != closed_auto_hide(&self.s.settings, after_layout);
            (auto_hide_changed && c.window.auto_hide_tabs.is_some())
                || (tab_layout && c.window.tab_layout.is_some())
        });
        if saved {
            let after_settings = Arc::clone(&self.s.settings);
            for entry in &mut self.closed_mut().windows {
                let after_layout = if tab_layout {
                    None
                } else {
                    entry.window.tab_layout
                };
                if closed_auto_hide(before_settings, entry.window.tab_layout)
                    != closed_auto_hide(&after_settings, after_layout)
                {
                    entry.window.auto_hide_tabs = None;
                }
                if tab_layout {
                    entry.window.tab_layout = None;
                }
            }
        }
    }
}
