use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, MouseButton, MouseEvent, MouseEventKind};
use jiff::{SignedDuration, Timestamp, tz::TimeZone};
use ratatui::{
    prelude::*,
    widgets::{
        Block, Borders,
        canvas::{self, Canvas, Context},
    },
};

use crate::{
    app::States, config::TimelineConfig, event::Event, shared_state::SharedState,
    utils::calculate_pass_times, widgets::window_to_area,
};

const SECS_PER_HOUR: f64 = 3600.0;

pub struct Timeline<'a> {
    pub state: &'a mut TimelineState,
    pub shared: &'a SharedState,
}

#[derive(Default)]
pub struct TimelineState {
    /// Current mouse position within the widget's area.
    mouse_position: Option<Position>,
    /// The time step to advance or rewind when scrolling time.
    time_delta: SignedDuration,
    /// Cached satellite pass segments for the selected object.
    pass_times: Vec<(Timestamp, Timestamp)>,
    /// The inner rendering area of the widget.
    inner_area: Rect,
}

impl TimelineState {
    /// Creates a new `TimelineState` with the given configuration.
    pub fn with_config(config: TimelineConfig) -> Self {
        Self {
            time_delta: SignedDuration::from_mins(config.time_delta_mins),
            ..Default::default()
        }
    }

    /// Recomputes the cached pass times for the selected object.
    fn update(&mut self, shared: &SharedState) {
        let (Some(object), Some(station)) = (&shared.selected_object, &shared.ground_station)
        else {
            self.pass_times.clear();
            return;
        };

        let current_time = shared.time.time();
        let window_duration = SignedDuration::from_hours(Timeline::WINDOW_HOURS as i64);
        self.pass_times = calculate_pass_times(
            object,
            &station.position,
            &(current_time - window_duration / 2),
            &(current_time + window_duration / 2),
        );
    }

    fn hovered_time(&self, current_time: Timestamp) -> Option<Timestamp> {
        let mouse = self.mouse_position?;
        Some(canvas_x_to_time(
            area_to_canvas_x(self.inner_area, mouse),
            current_time,
        ))
    }
}

impl Widget for Timeline<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = self.block();
        self.state.inner_area = block.inner(area);
        block.render(area, buf);

        self.render_canvas(buf);
    }
}

impl Timeline<'_> {
    const WINDOW_HOURS: f64 = 8.0;

    fn block(&self) -> Block<'static> {
        let current_time = self.shared.time.time();
        let mut block = Block::new()
            .borders(Borders::LEFT | Borders::RIGHT | Borders::BOTTOM)
            .title_bottom(
                format!(
                    "{} ({:+}m)",
                    current_time
                        .to_zoned_datetime(TimeZone::system())
                        .strftime("%Y-%m-%d %H:%M:%S"),
                    self.shared.time.time_offset().as_mins()
                )
                .white(),
            );

        if let Some(time) = self.state.hovered_time(current_time) {
            let label = time
                .to_zoned_datetime(TimeZone::system())
                .strftime("%Y-%m-%d %H:%M:%S")
                .to_string();
            block = block.title_bottom(Line::from(label).right_aligned());
        }

        block
    }

    fn render_canvas(&self, buf: &mut Buffer) {
        Canvas::default()
            .x_bounds([0.0, Self::WINDOW_HOURS])
            .y_bounds([0.0, 1.0])
            .paint(|ctx| {
                Self::draw_axis(ctx);
                ctx.layer();
                self.draw_pass_times(ctx);
                ctx.layer();
                self.draw_hour_marks(ctx);
                ctx.layer();
                Self::draw_current_time_marker(ctx);
            })
            .render(self.state.inner_area, buf);
    }

    fn draw_axis(ctx: &mut Context) {
        ctx.draw(&canvas::Line::new(
            0.0,
            0.5,
            Self::WINDOW_HOURS,
            0.5,
            Color::DarkGray,
        ));
    }

    fn draw_hour_marks(&self, ctx: &mut Context) {
        let current_time = self.shared.time.time();
        let minutes = SignedDuration::from_mins(
            current_time.to_zoned_datetime(TimeZone::UTC).minute() as i64,
        );
        for hour_offset in ((-Self::WINDOW_HOURS / 2.0) as i64..=(Self::WINDOW_HOURS / 2.0) as i64)
            .map(SignedDuration::from_hours)
        {
            let mark_time = current_time + hour_offset - minutes;
            let x = time_to_canvas_x(mark_time, current_time);

            ctx.draw(&canvas::Line::new(x, 0.5, x, 0.5, Color::White));

            let hours = mark_time.to_zoned_datetime(TimeZone::system()).hour() % 24;
            ctx.print(x, 0.0, format!("{hours:02}").fg(Color::DarkGray));
        }
    }

    fn draw_current_time_marker(ctx: &mut Context) {
        ctx.draw(&canvas::Line::new(
            Self::WINDOW_HOURS / 2.0,
            0.0,
            Self::WINDOW_HOURS / 2.0,
            1.0,
            Color::LightRed,
        ));
    }

    fn draw_pass_times(&self, ctx: &mut Context) {
        let current_time = self.shared.time.time();

        for (start_time, end_time) in &self.state.pass_times {
            let x1 = time_to_canvas_x(*start_time, current_time);
            let x2 = time_to_canvas_x(*end_time, current_time);
            if x2 < 0.0 || x1 > Self::WINDOW_HOURS {
                continue;
            }
            let x1 = x1.max(0.0);
            let x2 = x2.min(Self::WINDOW_HOURS);

            debug_assert!(x2 >= 0.0 && x1 <= Self::WINDOW_HOURS && x2 >= x1);
            ctx.draw(&canvas::Line::new(x1, 0.5, x2, 0.5, Color::LightYellow));
        }
    }
}

pub fn handle_event(event: Event, states: &mut States) -> Result<()> {
    match event {
        Event::Update => handle_update_event(states),
        Event::Key(event) => handle_key_event(event, states),
        Event::Mouse(event) => handle_mouse_event(event, states),
        _ => Ok(()),
    }
}

fn handle_update_event(states: &mut States) -> Result<()> {
    states.timeline_state.update(&states.shared);
    Ok(())
}

fn handle_key_event(event: KeyEvent, states: &mut States) -> Result<()> {
    if let KeyCode::Char('r') = event.code {
        states.shared.time.set_time_offset(SignedDuration::ZERO)
    }

    Ok(())
}

fn handle_mouse_event(event: MouseEvent, states: &mut States) -> Result<()> {
    let state = &mut states.timeline_state;
    let shared = &mut states.shared;

    let global_mouse = Position::new(event.column, event.row);
    let inner_area = state.inner_area;
    let Some(local_mouse) = window_to_area(global_mouse, inner_area) else {
        state.mouse_position = None;
        return Ok(());
    };
    state.mouse_position = Some(local_mouse);

    let time = canvas_x_to_time(
        area_to_canvas_x(inner_area, local_mouse),
        shared.time.time(),
    );

    match event.kind {
        MouseEventKind::Down(MouseButton::Left) => {
            shared.time.set_time(time);
        }
        MouseEventKind::ScrollUp => {
            shared.time.rewind_time(state.time_delta);
        }
        MouseEventKind::ScrollDown => {
            shared.time.advance_time(state.time_delta);
        }
        _ => {}
    }

    Ok(())
}

/// Converts a position within a rectangular area to a canvas x-coordinate.
fn area_to_canvas_x(area: Rect, position: Position) -> f64 {
    (position.x as f64 + 0.5) / area.width as f64 * Timeline::WINDOW_HOURS
}

/// Converts a time to a canvas x-coordinate relative to a reference time.
fn time_to_canvas_x(time: Timestamp, reference: Timestamp) -> f64 {
    let hours_offset = time.duration_since(reference).as_secs_f64() / SECS_PER_HOUR;
    Timeline::WINDOW_HOURS / 2.0 + hours_offset
}

/// Converts a canvas x-coordinate to a time relative to a reference time.
fn canvas_x_to_time(x: f64, reference: Timestamp) -> Timestamp {
    let hours_offset = x - Timeline::WINDOW_HOURS / 2.0;
    reference + SignedDuration::from_secs((hours_offset * SECS_PER_HOUR).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::civil::DateTime;

    fn at(y: i16, m: i8, d: i8, h: i8) -> Timestamp {
        DateTime::new(y, m, d, h, 0, 0, 0)
            .unwrap()
            .to_zoned_datetime(TimeZone::UTC)
            .unwrap()
            .timestamp()
    }

    #[test]
    fn current_time_maps_to_the_center_of_the_window() {
        let reference = at(2026, 6, 21, 12);
        let x = time_to_canvas_x(reference, reference);
        assert!((x - Timeline::WINDOW_HOURS / 2.0).abs() < 1e-12);
    }

    #[test]
    fn area_x_maps_cells_across_the_window() {
        let area = Rect::new(0, 0, 80, 10);
        let left = area_to_canvas_x(area, Position::new(0, 0));
        let right = area_to_canvas_x(area, Position::new(79, 0));

        assert!((left - 0.5 / 80.0 * Timeline::WINDOW_HOURS).abs() < 1e-12);
        assert!((right - 79.5 / 80.0 * Timeline::WINDOW_HOURS).abs() < 1e-12);
        assert!(left < right);
    }
}
