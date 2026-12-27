use super::super::platform_rows::{AUTO_HIDE_CHROME, SIDEBAR_STYLE};
use super::{
    Control::{Popup, Toggle},
    Pane::Appearance,
    Row, When, row,
};

pub(super) const FULL_WIDTH_TOOLBAR: Row = row("appearance.fullWidthToolbar", Appearance, "Toolbar", "Full-width toolbar", Toggle("fullWidthToolbar"))
        .explains("Shows the toolbar and bookmarks across the top of the window, above the sidebar.")
        .keys("full width toolbar full-width toolbar across top window zen multiple toolbars bookmarks bar above sidebar")
        .when(When::ToolbarAddress, "Put the address in the toolbar and turn off Minimalism mode");

pub(super) const SIDEBAR_STYLE_ROW: Row = row(
    "appearance.sidebarStyle",
    Appearance,
    "Toolbar",
    "Sidebar style",
    Popup("sidebarStyle", SIDEBAR_STYLE),
)
.explains("Choose the default sidebar style for new windows: full width or icons only.")
.keys("sidebar style rail icon only icons narrow compact vertical tabs zen")
.when(
    When::FullWidthToolbar,
    "Turn on Full-width toolbar to use this",
);

pub(super) const AUTO_HIDE: Row = row(
    "appearance.autoHideChrome",
    Appearance,
    "Toolbar",
    "Auto-hide",
    Popup("autoHideChrome", AUTO_HIDE_CHROME),
)
.explains("Hides the toolbar, sidebar, or both until you move the pointer to the edge.")
.keys("auto hide autohide compact mode zen hide toolbar hide sidebar both edge hover reveal")
.when(
    When::FullWidthToolbar,
    "Turn on Full-width toolbar to use this",
);
