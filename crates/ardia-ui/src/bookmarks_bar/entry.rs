use super::*;

pub fn bookmarks_bar(c: &Chrome, width: f32, window: &Window, cx: &mut App) -> AnyElement {
    let ctx = BarCtx::of(c, cx);
    let edge = SidebarEdge::of(c.layout);
    ctx.ui.update(cx, |ui, _| ui.sidebar_edge = edge);
    let in_band = c.layout.in_band();
    div()
        .h(px(fit::drawn_height(c.window.id.as_str())))
        .overflow_hidden()
        .child(BarView {
            tree: c.state.bookmarks_of(&ctx.profile).cloned(),
            import_dismissed: c.state.settings.bookmarks_import_dismissed,
            ink: if in_band {
                crate::content::toolbar::ink_for(c, None)
            } else {
                ink(c)
            },
            top_radius: fit::top_radius(c.layout),
            pill_hover: in_band,
            width,
            window_handle: window.window_handle(),
            ctx,
        })
        .into_any_element()
}

pub(super) fn import_button(
    ctx: &BarCtx,
    ink: ToolbarInk,
    pill: bool,
    window_handle: AnyWindowHandle,
) -> AnyElement {
    let host = Arc::clone(&ctx.host);
    let menu = ctx.clone();
    div()
        .debug_selector(|| "bookmarks-bar-import".into())
        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
            cx.stop_propagation();
            context_menu::show(
                &menu,
                None,
                native::import_button_menu(),
                event.position,
                window_handle,
                cx,
            );
        })
        .child(chip(
            ctx.host.as_ref(),
            "bookmarks-bar-import",
            None,
            Some("rectangle.portrait.and.arrow.right"),
            Some("Import bookmarks".into()),
            None,
            ink,
            false,
            false,
            pill,
            &ctx.p,
            Some("Add bookmarks from another browser".into()),
            false,
            move |_, _, _| host.open_utility_window(UtilityWindowKind::Import),
        ))
        .into_any_element()
}
