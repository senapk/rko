//! Gráficos pequenos e independentes para apresentação no terminal.

use crate::{
    history::HistoryEvent,
    styled_text::{StyledText, TextStyle},
};
use chrono::DateTime;

#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub points: Vec<(f64, f64)>,
    pub color: String,
    pub line: bool,
}

impl Series {
    pub fn new(points: Vec<(f64, f64)>, color: impl Into<String>) -> Self {
        Self {
            points,
            color: color.into(),
            line: true,
        }
    }

    pub fn markers(points: Vec<(f64, f64)>, color: impl Into<String>) -> Self {
        Self {
            points,
            color: color.into(),
            line: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Cell {
    glyph: char,
    style: TextStyle,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            glyph: ' ',
            style: TextStyle::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TerminalChart {
    width: usize,
    height: usize,
    series: Vec<Series>,
    y_min: f64,
    y_max: f64,
}

/// Extrai a evolução percentual dos eventos de execução persistidos.
/// Eventos de outros tipos ou sem `report.percent` são ignorados.
pub fn execution_history_points(events: &[HistoryEvent]) -> Vec<(f64, f64)> {
    events
        .iter()
        .filter(|event| event.kind() == "execution")
        .enumerate()
        .filter_map(|(index, event)| {
            let percent = event.payload.get("report")?.get("percent")?.as_f64()?;
            Some(((index + 1) as f64, percent))
        })
        .collect()
}

/// Converte os timestamps das execuções em tempo decorrido normalizado (0–100).
pub fn execution_history_elapsed_points(events: &[HistoryEvent]) -> Vec<(f64, f64)> {
    let timestamps = events
        .iter()
        .filter(|event| event.kind() == "execution")
        .filter_map(|event| DateTime::parse_from_rfc3339(&event.timestamp).ok())
        .collect::<Vec<_>>();
    let Some(first) = timestamps.first() else {
        return Vec::new();
    };
    let total = timestamps
        .last()
        .map(|last| (*last - *first).num_milliseconds() as f64)
        .unwrap_or(0.0);
    timestamps
        .iter()
        .enumerate()
        .map(|(index, timestamp)| {
            let elapsed = (*timestamp - *first).num_milliseconds() as f64;
            let value = if total > 0.0 {
                elapsed / total * 100.0
            } else {
                0.0
            };
            ((index + 1) as f64, value)
        })
        .collect()
}

impl TerminalChart {
    pub fn new(
        width: usize,
        height: usize,
        series: Vec<Series>,
        y_min: f64,
        y_max: Option<f64>,
    ) -> Self {
        let width = width.max(5);
        let height = height.max(3);
        let values = series
            .iter()
            .flat_map(|item| item.points.iter().map(|(_, y)| *y))
            .filter(|y| y.is_finite());
        let inferred_max = values.fold(None, |max: Option<f64>, value| {
            Some(max.map_or(value, |current| current.max(value)))
        });
        let mut y_max = y_max.unwrap_or_else(|| inferred_max.unwrap_or(y_min + 1.0));
        if y_max <= y_min {
            y_max = y_min + 1.0;
        }
        Self {
            width,
            height,
            series,
            y_min,
            y_max,
        }
    }

    pub fn render(&self) -> Vec<StyledText> {
        let values = self
            .series
            .iter()
            .flat_map(|item| item.points.iter().copied())
            .filter(|(x, y)| x.is_finite() && y.is_finite())
            .collect::<Vec<_>>();
        let x_min = values
            .iter()
            .map(|(x, _)| *x)
            .reduce(f64::min)
            .unwrap_or(0.0);
        let mut x_max = values
            .iter()
            .map(|(x, _)| *x)
            .reduce(f64::max)
            .unwrap_or(x_min + 1.0);
        if x_max <= x_min {
            x_max = x_min + 1.0;
        }
        let y_ticks = ticks(self.y_min, self.y_max);
        let label_width = y_ticks
            .iter()
            .map(|value| format_number(*value).chars().count())
            .max()
            .unwrap_or(3)
            .max(3)
            .min(self.width - 3);
        let plot_width = (self.width - label_width - 1).max(2);
        let plot_height = (self.height - 1).max(1);
        let mut cells = vec![vec![Cell::default(); plot_width]; plot_height];
        for cell in &mut cells[plot_height - 1] {
            cell.glyph = '─';
        }
        let x_ticks = ticks(x_min, x_max);
        let x_columns = x_ticks
            .iter()
            .map(|value| x_to_column(*value, x_min, x_max, plot_width))
            .collect::<Vec<_>>();
        for column in &x_columns {
            cells[plot_height - 1][*column].glyph = '┬';
        }
        for series in &self.series {
            let style = TextStyle::parse(&series.color);
            let points = series
                .points
                .iter()
                .filter(|(x, y)| x.is_finite() && y.is_finite())
                .map(|(x, y)| {
                    (
                        x_to_column(*x, x_min, x_max, plot_width),
                        self.y_to_row(*y, plot_height),
                    )
                })
                .collect::<Vec<_>>();
            if series.line {
                for pair in points.windows(2) {
                    draw_line(
                        &mut cells,
                        pair[0],
                        pair[1],
                        Cell {
                            glyph: '▓', style
                        },
                    );
                }
                if points.len() == 1 {
                    put(
                        &mut cells,
                        points[0],
                        Cell {
                            glyph: '▓', style
                        },
                    );
                }
            } else {
                for point in points {
                    put(
                        &mut cells,
                        point,
                        Cell {
                            glyph: '█', style
                        },
                    );
                }
            }
        }
        let mut output = Vec::with_capacity(self.height);
        for (row, cells) in cells.iter().enumerate() {
            let label = y_ticks
                .iter()
                .find(|value| self.y_to_row(**value, plot_height) == row)
                .map(|value| format_number(*value))
                .unwrap_or_default();
            let axis = if row == plot_height - 1 {
                '┼'
            } else if !label.is_empty() {
                '┤'
            } else {
                '│'
            };
            let mut line = StyledText::plain(format!(
                "{:>width$}{axis}",
                fit(&label, label_width),
                width = label_width
            ));
            append_cells(&mut line, cells);
            output.push(line);
        }
        output.push(x_labels(self.width, label_width + 1, &x_ticks, &x_columns));
        output
    }

    fn y_to_row(&self, value: f64, height: usize) -> usize {
        let normalized = value.clamp(self.y_min, self.y_max);
        (((self.y_max - normalized) / (self.y_max - self.y_min) * (height - 1) as f64).round()
            as usize)
            .min(height - 1)
    }
}

fn ticks(lower: f64, upper: f64) -> [f64; 3] {
    [upper, (lower + upper) / 2.0, lower]
}
fn format_number(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}
fn fit(value: &str, width: usize) -> String {
    value.chars().take(width).collect()
}
fn x_to_column(value: f64, lower: f64, upper: f64, width: usize) -> usize {
    (((value - lower) / (upper - lower) * (width - 1) as f64).round() as usize).min(width - 1)
}
fn put(cells: &mut [Vec<Cell>], (column, row): (usize, usize), cell: Cell) {
    cells[row][column] = cell;
}

fn draw_line(cells: &mut [Vec<Cell>], start: (usize, usize), end: (usize, usize), cell: Cell) {
    let (mut x, mut y) = (start.0 as isize, start.1 as isize);
    let (x1, y1) = (end.0 as isize, end.1 as isize);
    let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
    let (sx, sy) = (if x < x1 { 1 } else { -1 }, if y < y1 { 1 } else { -1 });
    let mut error = dx + dy;
    loop {
        put(cells, (x as usize, y as usize), cell);
        if (x, y) == (x1, y1) {
            break;
        }
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            x += sx;
        }
        if twice <= dx {
            error += dx;
            y += sy;
        }
    }
}

fn append_cells(line: &mut StyledText, cells: &[Cell]) {
    for cell in cells {
        line.push(cell.style, cell.glyph.to_string());
    }
}

fn x_labels(width: usize, prefix: usize, ticks: &[f64; 3], columns: &[usize]) -> StyledText {
    let mut row = vec![' '; width];
    let mut occupied = vec![false; width];
    for (value, column) in ticks.iter().zip(columns) {
        let label = format_number(*value);
        let start = (prefix + column.saturating_sub(label.chars().count() / 2))
            .min(width.saturating_sub(label.chars().count()))
            .max(prefix);
        let end = start + label.chars().count();
        if end <= width && !occupied[start..end].iter().any(|used| *used) {
            for (offset, character) in label.chars().enumerate() {
                row[start + offset] = character;
                occupied[start + offset] = true;
            }
        }
    }
    StyledText::plain(row.into_iter().collect::<String>())
}
