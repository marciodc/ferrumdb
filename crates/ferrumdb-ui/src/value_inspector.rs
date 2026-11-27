use crate::app::FerrumDbApp;
use ferrumdb_core::ResultSet;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::*;

/// Renders a compact inspector strip for the currently selected cell in `DataTable`.
pub fn render_value_inspector(
    result: &ResultSet,
    selected_cell: Option<(usize, usize)>,
    cx: &mut Context<FerrumDbApp>,
) -> Option<impl IntoElement + use<>> {
    let (row_ix, col_ix) = selected_cell?;
    let col = result.columns.get(col_ix)?;
    let val = result.rows.get(row_ix)?.get(col_ix)?;

    let theme = cx.theme();
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg_card = theme.sidebar;

    let display = val.display_string();
    let copy_text = display.clone();
    let header = format!(
        "L{}, {} ({}):",
        row_ix + 1,
        col.name,
        col.native_type
    );

    Some(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .px_3()
            .py_1p5()
            .border_t_1()
            .border_color(border_color)
            .bg(bg_card)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .flex_1()
                    .overflow_hidden()
                    .child(div().text_xs().font_semibold().text_color(muted).child(header))
                    .child(div().text_xs().truncate().child(display)),
            )
            .child(
                Button::new("copy-cell-value")
                    .label("Copiar Valor")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.copy_text_to_clipboard(copy_text.clone(), "Valor copiado", cx);
                    })),
            ),
    )
}
