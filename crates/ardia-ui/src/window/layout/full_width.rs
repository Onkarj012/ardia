use super::{ChromeLayout, LayoutInput, Rect};
use ardia_state::model::EffectiveLayout;
use ardia_state::shortcuts::Platform;
use ardia_theme::layout::{lights, sidebar, toolbar};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FullWidthOptions {
    pub auto_hide: bool,
    pub reveal: f32,
    pub rail: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BandLayout {
    pub height: f32,
    pub auto_hide: bool,
    pub peek: Option<Rect>,
    pub rail: bool,
}

pub(super) struct ResolvedBand {
    pub band: f32,
    pub full_width: bool,
    pub layout: BandLayout,
    pub sidebar_width: f32,
}

pub(super) fn resolve_band(input: &LayoutInput, width: f32) -> ResolvedBand {
    let height = input.full_width_band();
    let full_width = height > 0.0;
    let auto_hide = full_width && input.full_width.auto_hide;
    let band = if auto_hide { 0.0 } else { height };
    let peek = band_peek_rect(auto_hide, input.full_width.reveal, width, height);
    let rail = full_width && input.full_width.rail;
    let sidebar_width = if rail {
        sidebar::RAIL_WIDTH
    } else {
        input.sidebar_width.max(0.0)
    };
    ResolvedBand {
        band,
        full_width,
        layout: BandLayout {
            height,
            auto_hide,
            peek,
            rail,
        },
        sidebar_width,
    }
}

pub(super) fn band_lights(
    full_screen: bool,
    layout: BandLayout,
    lights_center: [f32; 2],
) -> Option<[f32; 2]> {
    if full_screen {
        None
    } else if layout.auto_hide {
        layout
            .peek
            .map(|rect| [lights::X, rect.y + toolbar::REGULAR.height / 2.0])
    } else {
        Some(lights_center)
    }
}

pub(super) fn sidebar_top(
    full_width: bool,
    arc: bool,
    sidebar_field: bool,
    caption_row: f32,
    inset: f32,
    lights_y: f32,
) -> (f32, f32) {
    if full_width {
        return (0.0, inset.max(sidebar::PINNED_TOP - sidebar::HEADER));
    }
    let header = if arc {
        sidebar::HEADER + caption_row
    } else {
        sidebar::header_of(false, lights_y)
    };
    let first_row_top = caption_row
        + if sidebar_field {
            sidebar::first_row_top(true, lights_y) + super::ARC_FIELD_ROW + super::ARC_FIELD_GAP
                - (sidebar::PINNED_TOP - sidebar::HEADER)
        } else if arc {
            sidebar::first_row_top(true, lights_y)
        } else {
            sidebar::first_row_top(false, lights_y)
        };
    (header, first_row_top)
}

pub(super) fn lights_center(input: &LayoutInput, inset: f32, band: f32) -> [f32; 2] {
    if band > 0.0 {
        [lights::X, toolbar::REGULAR.height / 2.0]
    } else if input.layout == EffectiveLayout::ArcSidebar {
        lights::ARC_CENTER
    } else {
        lights::center(inset, input.compact)
    }
}

fn band_peek_rect(
    band_auto_hide: bool,
    band_reveal: f32,
    width: f32,
    band_height: f32,
) -> Option<Rect> {
    if !band_auto_hide || band_height <= 0.0 {
        return None;
    }
    let reveal = super::ease(band_reveal);
    (reveal > 0.0).then(|| Rect::new(0.0, -(1.0 - reveal) * band_height, width, band_height))
}

pub(super) fn corner_card(
    card: Rect,
    width: f32,
    inset: f32,
    row: &toolbar::ToolbarRow,
    full_width: bool,
    band: BandLayout,
) -> Option<Rect> {
    if !full_width {
        return Some(card);
    }
    if band.auto_hide {
        return band
            .peek
            .map(|rect| Rect::new(0.0, rect.y, (width - inset).max(0.0), row.height));
    }
    Some(Rect::new(0.0, 0.0, (width - inset).max(0.0), row.height))
}

impl LayoutInput {
    pub(super) fn full_width_band(&self) -> f32 {
        match self.full_width_rows {
            Some(bookmarks)
                if self.layout == EffectiveLayout::Sidebar
                    && self.has_sidebar
                    && !self.page_full_screen
                    && !self.address.field_hidden() =>
            {
                toolbar::REGULAR.height + bookmarks.max(0.0)
            }
            _ => 0.0,
        }
    }
}

impl ChromeLayout {
    pub fn in_band(&self) -> bool {
        self.band_layout.height > 0.0
    }

    pub fn band_height(&self) -> f32 {
        self.band_layout.height
    }

    pub fn band_auto_hide(&self) -> bool {
        self.band_layout.auto_hide
    }

    pub fn band_peek(&self) -> Option<Rect> {
        self.band_layout.peek
    }

    pub fn sidebar_rail(&self) -> bool {
        self.band_layout.rail
    }

    pub fn toolbar_compact(&self, setting: bool) -> bool {
        setting && !self.in_band()
    }

    pub fn has_toolbar(&self) -> bool {
        self.toolbar_row > 0.0 || self.band > 0.0 || self.band_layout.peek.is_some()
    }

    #[cfg(test)]
    pub fn band_peek_shown(&self) -> f32 {
        let Some(peek) = self.band_layout.peek else {
            return 0.0;
        };
        if peek.h <= 0.0 {
            return 1.0;
        }
        (1.0 + peek.y / peek.h).clamp(0.0, 1.0)
    }

    pub fn band_toolbar_rect(&self) -> Option<Rect> {
        let y = if self.band > 0.0 {
            0.0
        } else {
            self.band_layout.peek?.y
        };
        let left = if self.lights.is_some()
            && crate::window::caption_buttons::platform() == Platform::Mac
        {
            crate::sidebar::header::mac_lights_end()
        } else {
            0.0
        };
        Some(Rect::new(
            left,
            y,
            (self.width - left - self.frame.inset).max(0.0),
            toolbar::REGULAR.height,
        ))
    }

    pub fn toolbar_rect(&self) -> Rect {
        self.band_toolbar_rect().unwrap_or(Rect::new(
            self.card.x,
            self.card.y,
            self.card.w,
            self.toolbar_row,
        ))
    }

    pub fn toolbar_span(&self) -> f32 {
        self.band_toolbar_rect().map_or(self.card.w, |rect| rect.w)
    }
}

pub(super) fn shift_below(rect: Rect, band: f32) -> Rect {
    Rect::new(rect.x, rect.y + band, rect.w, (rect.h - band).max(0.0))
}

pub(super) fn below(rect: Option<Rect>, band: f32) -> Option<Rect> {
    rect.map(|rect| shift_below(rect, band))
}
