use alacritty_terminal::Term;
use alacritty_terminal::event::WindowSize;
use alacritty_terminal::term::{Config, Osc52};
#[cfg(unix)]
use portable_pty::PtySize;

use crate::terminal::session::Dimensions;
use crate::terminal::session::runtime::Listener;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridSize {
    dimensions: Dimensions,
    cell_width: f32,
    cell_height: f32,
    font_size: f32,
}

impl GridSize {
    pub fn new(dimensions: Dimensions, cell_width: f32, cell_height: f32, font_size: f32) -> Self {
        Self { dimensions, cell_width, cell_height, font_size }
    }

    pub fn dimensions(self) -> Dimensions {
        self.dimensions
    }

    pub fn cell_width(self) -> f32 {
        self.cell_width
    }

    pub fn cell_height(self) -> f32 {
        self.cell_height
    }

    pub fn font_size(self) -> f32 {
        self.font_size
    }

    pub fn window_size(self) -> WindowSize {
        WindowSize {
            num_lines: self.dimensions.lines as u16,
            num_cols: self.dimensions.columns as u16,
            cell_width: self.cell_width.ceil() as u16,
            cell_height: self.cell_height.ceil() as u16,
        }
    }

    #[cfg(unix)]
    pub fn pty_size(self) -> PtySize {
        let size = self.window_size();
        PtySize {
            rows: size.num_lines,
            cols: size.num_cols,
            pixel_width: size.num_cols.saturating_mul(size.cell_width),
            pixel_height: size.num_lines.saturating_mul(size.cell_height),
        }
    }
}

pub struct Screen {
    terminal: Term<Listener>,
    grid_size: GridSize,
    resize_revision: u64,
}

impl Screen {
    pub fn new(grid_size: GridSize, listener: Listener) -> Self {
        let terminal = Term::new(
            Config { scrolling_history: 10000, osc52: Osc52::Disabled, ..Config::default() },
            &grid_size.dimensions(),
            listener,
        );
        Self { terminal, grid_size, resize_revision: 0 }
    }

    pub fn terminal(&self) -> &Term<Listener> {
        &self.terminal
    }

    pub fn terminal_mut(&mut self) -> &mut Term<Listener> {
        &mut self.terminal
    }

    pub fn grid_size(&self) -> GridSize {
        self.grid_size
    }

    pub fn resize_revision(&self) -> u64 {
        self.resize_revision
    }

    #[cfg(unix)]
    pub fn resize(&mut self, grid_size: GridSize) {
        self.terminal.resize(grid_size.dimensions());
        self.grid_size = grid_size;
        self.resize_revision = self.resize_revision.wrapping_add(1);
    }
}
