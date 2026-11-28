use grep_printer::{Standard, Summary};
use termcolor::WriteColor;

#[derive(Clone)]
pub enum Printer<W> {
    Standard(Standard<W>),
    Summary(Summary<W>),
}

impl<W: WriteColor> Printer<W> {
    pub fn get_mut(&mut self) -> &mut W {
        match self {
            Self::Standard(printer) => printer.get_mut(),
            Self::Summary(printer) => printer.get_mut(),
        }
    }
}
