use std::borrow::Cow;

use arboard::Clipboard;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{
    prelude::*,
    style::palette::tailwind,
    widgets::{
        Block, Borders, Cell, Row, Scrollbar, ScrollbarState, StatefulWidget, Table, TableState,
    },
};
use rust_i18n::t;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::{
    app::States,
    event::Event,
    geocoder,
    object::Object,
    shared_state::SharedState,
    widgets::{centered_paragraph, window_to_area},
};

/// A widget that displays information about a selected object.
pub struct Information<'a> {
    pub state: &'a mut InformationState,
    pub shared: &'a SharedState,
}

/// State of a [`Information`] widget.
#[derive(Default)]
pub struct InformationState {
    /// Key-value pairs representing the object information to display in the
    /// table.
    table_entries: Vec<(String, String)>,
    /// The current state of the table widget.
    table_state: TableState,
    /// The inner rendering area of the widget.
    inner_area: Rect,
}

impl InformationState {
    fn scroll_up(&mut self) {
        *self.table_state.offset_mut() = self.table_state.offset().saturating_sub(1);
    }

    fn scroll_down(&mut self) {
        *self.table_state.offset_mut() = (self.table_state.offset() + 1).min(self.max_offset());
    }

    fn max_offset(&self) -> usize {
        self.table_entries
            .len()
            .saturating_sub(self.inner_area.height as usize)
    }

    fn select_row_at(&mut self, y: u16) -> Option<usize> {
        let row = y as usize + self.table_state.offset();
        let index = (row < self.table_entries.len()).then_some(row);
        self.table_state.select(index);
        index
    }
}

impl Widget for Information<'_> {
    fn render(mut self, area: Rect, buf: &mut Buffer) {
        let block = Self::block();
        self.state.inner_area = block.inner(area);
        block.render(area, buf);

        if let Some(object) = self.shared.selected_object() {
            self.render_table(buf, object);
            self.render_scrollbar(area, buf);
        } else {
            centered_paragraph(t!("no_object_selected").dark_gray())
                .render(self.state.inner_area, buf);
        }
    }
}

impl Information<'_> {
    fn block() -> Block<'static> {
        Block::new().borders(Borders::LEFT | Borders::RIGHT | Borders::BOTTOM)
    }

    fn table(&mut self, object: &Object) -> Table<'static> {
        self.update_table_entries(object);
        if self.state.table_entries.is_empty() {
            return Table::default();
        }

        let key_width = self
            .state
            .table_entries
            .iter()
            .map(|(key, _)| key.width())
            .max()
            .unwrap();
        let widths = [Constraint::Max(key_width as u16), Constraint::Fill(1)];
        let [_left, right] = Layout::horizontal(widths)
            .areas(self.state.inner_area)
            .map(|rect| rect.width);
        let right = right.saturating_sub(1) as usize;

        let rows = self
            .state
            .table_entries
            .iter()
            .enumerate()
            .map(|(row_index, (key, value))| {
                let value = truncate(value, right);
                let row_color = if row_index % 2 == 0 {
                    tailwind::SLATE.c950
                } else {
                    tailwind::SLATE.c900
                };
                Row::new([
                    Cell::from(Text::from(key.to_owned().bold())),
                    Cell::from(Text::from(value.to_string())),
                ])
                .bg(row_color)
                .height(1)
            });

        Table::new(rows, widths).row_highlight_style(Style::new().add_modifier(Modifier::REVERSED))
    }

    fn render_table(&mut self, buf: &mut Buffer, object: &Object) {
        StatefulWidget::render(
            self.table(object),
            self.state.inner_area,
            buf,
            &mut self.state.table_state,
        );
    }

    fn render_scrollbar(&self, area: Rect, buf: &mut Buffer) {
        let inner_area = Rect {
            height: area.height.saturating_sub(1),
            ..area
        };
        Scrollbar::default().render(
            inner_area,
            buf,
            &mut ScrollbarState::new(self.state.max_offset())
                .position(self.state.table_state.offset()),
        );
    }

    fn update_table_entries(&mut self, object: &Object) {
        const UNKNOWN: &str = "(Unknown)";

        let Ok(state) = object.predict(&self.shared.time.time()) else {
            self.state.table_entries.clear();
            self.state.table_state = TableState::default();
            return;
        };
        let (country, city) = geocoder::country_city(&state.position);
        let elements = object.elements();
        self.state.table_entries = vec![
            (
                t!("info-name").into(),
                object.name().unwrap_or(UNKNOWN).into(),
            ),
            (
                t!("info-cospar_id").into(),
                elements
                    .international_designator
                    .as_deref()
                    .unwrap_or(UNKNOWN)
                    .into(),
            ),
            (t!("info-norad_id").into(), elements.norad_id.to_string()),
            (
                t!("info-longitude").into(),
                format!("{:9.4}°", state.longitude()),
            ),
            (
                t!("info-latitude").into(),
                format!("{:9.4}°", state.latitude()),
            ),
            (
                t!("info-altitude").into(),
                format!("{:8.3} km", state.altitude()),
            ),
            (
                t!("info-speed").into(),
                format!("{:.2} km/s", state.speed()),
            ),
            (
                t!("info-period").into(),
                format!("{:.2} min", object.orbital_period().as_secs_f64() / 60.0),
            ),
            (t!("info-location").into(), format!("{city}, {country}")),
            (
                t!("info-epoch").into(),
                object.epoch().strftime("%Y-%m-%d %H:%M:%S").to_string(),
            ),
            (
                t!("info-drag_term").into(),
                format!("{} 1/ER", elements.drag_term),
            ),
            (
                t!("info-inclination").into(),
                format!("{}°", elements.inclination),
            ),
            (
                t!("info-right_ascension").into(),
                format!("{}°", elements.right_ascension),
            ),
            (
                t!("info-eccentricity").into(),
                elements.eccentricity.to_string(),
            ),
            (
                t!("info-mean_anomaly").into(),
                format!("{}°", elements.mean_anomaly),
            ),
            (
                t!("info-mean_motion").into(),
                format!("{} 1/day", elements.mean_motion),
            ),
            (
                t!("info-rev_num").into(),
                elements.revolution_number.to_string(),
            ),
        ];
    }
}

pub fn handle_event(event: Event, states: &mut States) {
    if let Event::Mouse(event) = event {
        handle_mouse_event(event, states);
    }
}

fn handle_mouse_event(event: MouseEvent, states: &mut States) {
    let state = &mut states.tab_state.information;

    let global_mouse = Position::new(event.column, event.row);
    let Some(local_mouse) = window_to_area(global_mouse, state.inner_area) else {
        *state.table_state.selected_mut() = None;
        return;
    };

    match event.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            // Copy the clicked value to the clipboard.
            if let Some(index) = state.select_row_at(local_mouse.y)
                && let Some((_, value)) = state.table_entries.get(index)
                && let Ok(mut clipboard) = Clipboard::new()
            {
                let _ = clipboard.set_text(value);
            }
        }
        MouseEventKind::ScrollUp => {
            state.scroll_up();
            state.select_row_at(local_mouse.y);
        }
        MouseEventKind::ScrollDown => {
            state.scroll_down();
            state.select_row_at(local_mouse.y);
        }
        _ => {
            state.select_row_at(local_mouse.y);
        }
    }
}

/// Truncates a string to fit within the specified width, adding an ellipsis if
/// necessary.
fn truncate<'a>(str: &'a str, max_width: usize) -> Cow<'a, str> {
    const ELLIPSIS: &str = "…";
    if max_width == 0 {
        return Cow::Borrowed("");
    }
    if str.width() <= max_width {
        return Cow::Borrowed(str);
    }
    if max_width == ELLIPSIS.width() {
        return Cow::Borrowed(ELLIPSIS);
    }

    let budget = max_width - ELLIPSIS.width();
    let mut width = 0;
    let mut end = 0;
    for (index, ch) in str.char_indices() {
        let char_width = ch.width().unwrap_or(0);
        if width + char_width > budget {
            break;
        }
        width += char_width;
        end = index + ch.len_utf8();
    }
    Cow::Owned(format!("{}{ELLIPSIS}", &str[..end]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_borrows_strings_that_fit() {
        assert!(matches!(truncate("hello", 5), Cow::Borrowed(_)));
        assert_eq!(truncate("hello", 5), "hello");
        assert!(matches!(truncate("hello", 10), Cow::Borrowed(_)));
        assert_eq!(truncate("", 3), "");
    }

    #[test]
    fn truncate_adds_ellipsis_when_too_long() {
        let truncated = truncate("hello world", 8);
        assert_eq!(truncated, "hello w…");
        assert_eq!(truncated.width(), 8);
    }

    #[test]
    fn truncate_handles_narrow_widths() {
        assert_eq!(truncate("abc", 0), "");
        assert_eq!(truncate("abc", 1), "…");
        assert_eq!(truncate("abc", 2), "a…");
    }

    #[test]
    fn truncate_respects_display_width_of_wide_characters() {
        let truncated = truncate("中文测试", 5);
        assert_eq!(truncated, "中文…");
        assert_eq!(truncated.width(), 5);

        let truncated = truncate("中文测试", 4);
        assert_eq!(truncated, "中…");
        assert!(truncated.width() <= 4);
    }
}
