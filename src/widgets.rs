use ratatui::{
    prelude::*,
    text::Line,
    widgets::{Paragraph, Wrap, canvas},
};

pub mod information;
pub mod keymap;
pub mod satellite_groups;
pub mod sky;
pub mod tabs;
pub mod timeline;
pub mod world_map;

/// Converts window coordinates to area coordinates.
#[must_use]
fn window_to_area(global: Position, area: Rect) -> Option<Position> {
    if !area.contains(global) {
        return None;
    }
    Some(Position::new(global.x - area.x, global.y - area.y))
}

/// Builds a centered paragraph with word wrapping.
fn centered_paragraph<'a>(text: impl Into<Text<'a>>) -> Paragraph<'a> {
    Paragraph::new(text).centered().wrap(Wrap { trim: true })
}

/// Prints a canvas label aligned to the cell its braille shape occupies.
///
/// ratatui grids shapes by dot but labels by cell, so printing directly with
/// [`canvas::Context::print`] can place the label up to one cell away from the
/// shape at the same coordinate.
fn print_label<'a>(
    ctx: &mut canvas::Context<'a>,
    area: Rect,
    x: f64,
    y: f64,
    line: impl Into<Line<'a>>,
) {
    let Some((x, y)) = snap_label_to_shape(ctx, x, y, area) else {
        return;
    };
    ctx.print(x, y, line);
}

/// Snaps a label onto the cell a braille shape at the same coordinate occupies:
/// ratatui grids shapes by dot but labels by cell.
fn snap_label_to_shape(
    ctx: &mut canvas::Context,
    x: f64,
    y: f64,
    area: Rect,
) -> Option<(f64, f64)> {
    let painter = canvas::Painter::from(ctx);
    // Braille packs 2x4 dots per cell.
    let (dot_x, dot_y) = painter.get_point(x, y)?;
    let (&[left, right], &[bottom, top]) = painter.bounds();
    let (cell_x, cell_y) = ((dot_x / 2) as f64, (dot_y / 4) as f64);
    let (w, h) = (f64::from(area.width) - 1.0, f64::from(area.height) - 1.0);
    Some((
        (left + (cell_x + 0.5) * (right - left) / w).clamp(left, right),
        (top - (cell_y + 0.5) * (top - bottom) / h).clamp(bottom, top),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::widgets::canvas::Canvas;

    #[test]
    fn snap_label_to_shape_preserves_the_braille_cell() {
        let area = Rect::new(0, 0, 40, 12);
        let mut buffer = Buffer::empty(area);

        Canvas::default()
            .x_bounds([-180.0, 180.0])
            .y_bounds([-90.0, 90.0])
            .paint(|ctx| {
                let (&[left, right], &[bottom, top]) = canvas::Painter::from(&mut *ctx).bounds();
                let (width, height) = (
                    f64::from(area.width - 1) / (right - left),
                    f64::from(area.height - 1) / (top - bottom),
                );

                for &(x, y) in &[(0.0, 0.0), (123.4, 45.6), (-179.0, -89.0)] {
                    let (dot_x, dot_y) = canvas::Painter::from(&mut *ctx).get_point(x, y).unwrap();
                    let (x, y) = snap_label_to_shape(ctx, x, y, area).unwrap();
                    let label_cell = (((x - left) * width) as usize, ((top - y) * height) as usize);

                    assert_eq!((dot_x / 2, dot_y / 4), label_cell,);
                }
            })
            .render(area, &mut buffer);
    }
}
