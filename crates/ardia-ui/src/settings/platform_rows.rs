use ardia_state::platform::{Platform, PlatformProfile};
use ardia_state::shortcuts::key_text;

use super::rows::{Options, When};

pub const APP_ICON_PLACES: &str = crate::platform_copy::APP_ICON_PLACES;

pub const AUTO_UPDATE_TITLE: &str = crate::platform_copy::AUTO_UPDATE_TITLE;
pub(super) const AUTO_UPDATE_EXPLAINS: &str = crate::platform_copy::AUTO_UPDATE_EXPLAINS;

pub(super) const MAC_ONLY: When = if PlatformProfile::current().platform.is_mac() {
    When::Always
} else {
    When::Unavailable
};

pub(super) const fn address_bar_action_for(platform: Platform) -> Options {
    if PlatformProfile::for_os(platform)
        .capabilities
        .address_bar_share()
    {
        &[
            ("copyLink", "Copy Link"),
            ("bookmark", "Bookmark"),
            ("share", "Share"),
            ("findOnPage", "Find on Page"),
        ]
    } else {
        &[
            ("copyLink", "Copy Link"),
            ("bookmark", "Bookmark"),
            ("findOnPage", "Find on Page"),
        ]
    }
}

pub(super) const ADDRESS_BAR_ACTION: Options = address_bar_action_for(Platform::current());
pub(super) const GLOWS: Options = &[("full", "Full"), ("soft", "Soft"), ("off", "Off")];
pub(super) const SIDEBAR_STYLE: Options = &[("full", "Full"), ("icons", "Icons")];
pub(super) const AUTO_HIDE_CHROME: Options = &[
    ("off", "Off"),
    ("toolbar", "Toolbar"),
    ("sidebar", "Sidebar"),
    ("both", "Both"),
];
pub(super) const WINDOW_BUTTONS: Options = &[
    ("native", "Native"),
    ("trafficLights", "Traffic lights"),
    ("hidden", "From the desktop"),
];
pub(super) const SELECTED_TOP_APP: Options = &[
    ("ring", "Ring"),
    ("fill", "Fill only"),
    ("outline", "Outline only"),
];
pub(super) const PEEK_BUTTONS: Options = &[
    ("top", "In the title bar"),
    ("left", "On the left"),
    ("right", "On the right"),
];

pub(super) fn full_width_toolbar_shown(
    settings: &ardia_state::settings::Settings,
    top: bool,
) -> bool {
    !settings.minimalism_mode
        && !top
        && settings.address_bar == ardia_state::settings::AddressBar::Toolbar
        && settings.full_width_toolbar
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DesktopCapabilities {
    pub global_shortcut: bool,
    pub haptics: bool,
    pub keep_on_top: bool,
}

pub fn keys_for(text: &str, platform: Platform) -> String {
    if platform.is_mac() {
        return text.to_owned();
    }
    let text = text
        .replace("⌃Tab", "Ctrl+Tab")
        .replace("⌃1–⌃9", "⌥1–⌥9")
        .replace("⌘Q", "Ctrl+Shift+Q");
    key_text(&text, platform).into_owned()
}

pub fn shown_keys(text: &str) -> gpui::SharedString {
    keys_for(crate::i18n::tr(text), Platform::current()).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ardia_state::commands::Command;

    #[test]
    fn the_address_bar_offers_share_only_where_the_command_runs() {
        for platform in Platform::ALL {
            let offered = address_bar_action_for(platform)
                .iter()
                .any(|(value, _)| *value == "share");
            assert!(
                !offered || Command::Share.refusal_on(platform).is_none(),
                "{platform:?}"
            );
        }
        assert!(Command::Share.refusal_on(Platform::Linux).is_some());
    }
}
