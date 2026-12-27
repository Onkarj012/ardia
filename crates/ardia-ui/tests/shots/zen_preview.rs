use super::*;

pub(super) fn shoot_the_full_width_toolbar() {
    for appearance in ["light", "dark"] {
        for full in [false, true] {
            for bar in ["always", "never"] {
                let mut shot = Shot::open(|host, window| {
                    titled_tabs(host, window, 5);
                    host.dispatch(Action::UpdateSettings {
                        patch: SettingsPatch::new()
                            .set("bookmarksBar", bar)
                            .set("appearance", appearance)
                            .set("fullWidthToolbar", full),
                        from_sync: false,
                    });
                });
                let profile = shot
                    .host
                    .store()
                    .snapshot()
                    .window(shot.window.as_str())
                    .map(|w| ardia_ui::bookmarks_bar::bookmark_profile(&w.profile_id))
                    .expect("the window's profile");
                for (title, url) in [
                    ("Mail", "https://mail.example/"),
                    ("Calendar", "https://calendar.example/"),
                    ("Docs", "https://docs.example/"),
                ] {
                    edits::add_url_to_bar(shot.host.store(), &profile, title, url)
                        .expect("a bookmark");
                }
                shot.settle();
                let mode = if full { "zen" } else { "today" };
                let bars = if bar == "always" {
                    "bookmarks"
                } else {
                    "nobar"
                };
                shot.save(&format!("zen-{mode}-{bars}-{appearance}"), 0, 2000);
            }
        }
    }
}

pub(super) fn shoot_step_two() {
    for appearance in ["light", "dark"] {
        for (name, style, hide) in [
            ("rail", "icons", "off"),
            ("autohide-toolbar", "full", "toolbar"),
            ("autohide-both", "icons", "both"),
        ] {
            let mut shot = Shot::open(|host, window| {
                let tabs = titled_tabs(host, window, 6);
                host.dispatch(Action::PinTabs {
                    tabs: tabs.into_iter().take(2).collect(),
                    pin: Some(ardia_state::model::TabPin::Row),
                });
                host.dispatch(Action::UpdateSettings {
                    patch: SettingsPatch::new()
                        .set("bookmarksBar", "always")
                        .set("appearance", appearance)
                        .set("fullWidthToolbar", true)
                        .set("sidebarStyle", style)
                        .set("autoHideChrome", hide),
                    from_sync: false,
                });
            });
            shot.settle();
            shot.save(&format!("zen2-{name}-{appearance}"), 0, 2000);
        }
    }
}
