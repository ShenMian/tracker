use crossterm::event::MouseEvent;
use ratatui::{
    prelude::*,
    text::Line,
    widgets::{
        Block, Borders,
        canvas::{self, Canvas, Circle, Context},
    },
};
use rust_i18n::t;

use crate::{
    app::States,
    coordinates::Lla,
    event::Event,
    object::Object,
    orbit::{MIN_VISIBLE_ELEVATION, calculate_sky_track},
    shared_state::SharedState,
    widgets::{centered_paragraph, window_to_area},
};

/// A widget that displays the sky track on a polar plot.
pub struct Sky<'a> {
    pub state: &'a mut SkyState,
    pub shared: &'a SharedState,
}

/// State of a [`Sky`] widget.
#[derive(Default)]
pub struct SkyState {
    /// The area of the canvas.
    canvas_area: Rect,
    /// Current mouse position within the canvas's area.
    mouse_position: Option<(f64, f64)>,
    /// The inner rendering area of the widget.
    inner_area: Rect,
}

impl SkyState {
    fn hovered_az_el(&self) -> Option<(f64, f64)> {
        let (x, y) = self.mouse_position?;
        Some(canvas_to_az_el(x, y))
    }
}

impl Widget for Sky<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let block = self.block();
        self.state.inner_area = block.inner(area);
        block.render(area, buf);
        self.state.canvas_area = centered_square(self.state.inner_area);

        if self
            .state
            .canvas_area
            .width
            .min(self.state.canvas_area.height)
            < 5
        {
            centered_paragraph(t!("no_enough_space").dark_gray())
                .render(self.state.inner_area, buf);
            return;
        }

        let Some(station) = &self.shared.ground_station else {
            centered_paragraph(t!("sky-no_ground_station").dark_gray())
                .render(self.state.inner_area, buf);
            return;
        };

        let Some(object) = self.shared.selected_object() else {
            centered_paragraph(t!("no_object_selected").dark_gray())
                .render(self.state.inner_area, buf);
            return;
        };

        self.render_graph(buf, &station.position, object);
    }
}

impl Sky<'_> {
    fn block(&self) -> Block<'static> {
        let mut block = Block::new().borders(Borders::LEFT | Borders::RIGHT | Borders::BOTTOM);
        if let Some((az, el)) = self.state.hovered_az_el() {
            block =
                block.title_bottom(Line::from(format!("Az {az:.1}°, El {el:.1}°")).right_aligned());
        }
        block
    }

    fn render_graph(&self, buf: &mut Buffer, station_position: &Lla, object: &Object) {
        Canvas::default()
            .x_bounds([-1.0, 1.0])
            .y_bounds([-1.0, 1.0])
            .paint(|ctx| {
                Self::draw_grid(ctx);
                ctx.layer();
                self.draw_sky_track(ctx, station_position, object);
            })
            .render(self.state.canvas_area, buf);
    }

    fn draw_grid(ctx: &mut Context) {
        for radius in [1.0, 0.67, 0.33] {
            ctx.draw(&Circle::new(0.0, 0.0, radius, Color::DarkGray));
        }
        ctx.draw(&canvas::Line::new(-1.0, 0.0, 1.0, 0.0, Color::DarkGray));
        ctx.draw(&canvas::Line::new(0.0, -1.0, 0.0, 1.0, Color::DarkGray));
        ctx.print(0.0, 1.0, "N".green());
        ctx.print(1.0, 0.0, "E".green());
        ctx.print(0.0, -1.0, "S".green());
        ctx.print(-1.0, 0.0, "W".green());
    }

    /// Draw the sky track on the polar plot.
    fn draw_sky_track(&self, ctx: &mut Context, station_position: &Lla, object: &Object) {
        const UNKNOWN_NAME: &str = "UNK";

        let time = self.shared.time.time();

        let points = calculate_sky_track(object, station_position, &time)
            .into_iter()
            .map(|(az, el)| az_el_to_canvas(az, el))
            .collect();
        Self::draw_lines(ctx, points, Color::LightBlue);

        // Draw current satellite position if visible
        let Ok(state) = object.predict(&time) else {
            return;
        };
        let (az, el) = state.position.az_el(station_position);
        if el >= MIN_VISIBLE_ELEVATION {
            let (x, y) = az_el_to_canvas(az, el);
            let object_name = object.name().unwrap_or(UNKNOWN_NAME);
            self.draw_label(
                ctx,
                x,
                y,
                "+".light_red().slow_blink() + format!(" {object_name}").white(),
            );
        }
    }

    /// Draws lines between points.
    fn draw_lines(ctx: &mut Context, points: Vec<(f64, f64)>, color: Color) {
        for window in points.windows(2) {
            let (x1, y1) = window[0];
            let (x2, y2) = window[1];
            ctx.draw(&canvas::Line::new(x1, y1, x2, y2, color));
        }
    }

    fn draw_label<'a>(&self, ctx: &mut Context<'a>, x: f64, y: f64, line: impl Into<Line<'a>>) {
        crate::widgets::print_label(ctx, self.state.canvas_area, x, y, line);
    }
}

fn centered_square(area: Rect) -> Rect {
    let width = area.width.min(area.height * 2);
    let height = width / 2;
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

pub fn handle_event(event: Event, states: &mut States) {
    if let Event::Mouse(event) = event {
        handle_mouse_event(event, states);
    }
}

fn handle_mouse_event(event: MouseEvent, states: &mut States) {
    let global_mouse = Position::new(event.column, event.row);
    let canvas_area = states.tab_state.sky.canvas_area;
    let Some(local_mouse) = window_to_area(global_mouse, canvas_area) else {
        states.tab_state.sky.mouse_position = None;
        return;
    };

    // Convert window coordinates to canvas coordinates in [-1.0, 1.0].
    let local_x = (local_mouse.x as f64 + 0.5) / (canvas_area.width) as f64;
    let local_y = (local_mouse.y as f64 + 0.5) / (canvas_area.height) as f64;
    let canvas_x = local_x * 2.0 - 1.0;
    let canvas_y = 1.0 - (local_y * 2.0);
    if canvas_x.hypot(canvas_y) > 1.0 {
        states.tab_state.sky.mouse_position = None;
        return;
    }
    states.tab_state.sky.mouse_position = Some((canvas_x, canvas_y));
}

/// Converts azimuth and elevation to canvas coordinates.
///
/// Canvas is a unit circle using a Cartesian coordinate system.
fn az_el_to_canvas(az: f64, el: f64) -> (f64, f64) {
    let r = 1.0 - (el / 90.0);
    debug_assert!((0.0..=1.0).contains(&r));
    polar_to_cartesian(r, (-az + 90.0).to_radians())
}

/// Converts canvas coordinates to azimuth and elevation.
fn canvas_to_az_el(x: f64, y: f64) -> (f64, f64) {
    let (r, theta) = cartesian_to_polar(x, y);
    let el = (1.0 - r) * 90.0;
    let az = (90.0 - theta.to_degrees()).rem_euclid(360.0);
    (az, el)
}

/// Converts polar coordinates to Cartesian coordinates.
fn polar_to_cartesian(r: f64, theta: f64) -> (f64, f64) {
    let (sin_theta, cos_theta) = theta.sin_cos();
    (r * cos_theta, r * sin_theta)
}

/// Converts Cartesian coordinates to polar coordinates.
fn cartesian_to_polar(x: f64, y: f64) -> (f64, f64) {
    let r = x.hypot(y);
    let theta = y.atan2(x);
    (r, theta)
}
