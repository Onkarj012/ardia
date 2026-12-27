use crate::macros::string_enum;

string_enum!(SidebarStyle { Full = "full", Icons = "icons" } default Full);
string_enum!(AutoHideChrome { Off = "off", Toolbar = "toolbar", Sidebar = "sidebar", Both = "both" } default Off);

impl SidebarStyle {
    pub const fn is_icons(self) -> bool {
        matches!(self, SidebarStyle::Icons)
    }

    pub const fn toggled(self) -> Self {
        match self {
            SidebarStyle::Full => SidebarStyle::Icons,
            SidebarStyle::Icons => SidebarStyle::Full,
        }
    }
}

impl AutoHideChrome {
    pub const fn hides_toolbar(self) -> bool {
        matches!(self, AutoHideChrome::Toolbar | AutoHideChrome::Both)
    }

    pub const fn hides_sidebar(self) -> bool {
        matches!(self, AutoHideChrome::Sidebar | AutoHideChrome::Both)
    }
}
