use std::io::{self, Write};
use std::iter;

pub fn print_table<const N: usize>(
    headers: [&str; N],
    rows: impl IntoIterator<Item = [impl AsRef<str>; N]>,
) {
    let _ = write_table(io::stdout().lock(), headers, rows);
}

fn write_table<const N: usize>(
    mut output: impl Write,
    headers: [&str; N],
    rows: impl IntoIterator<Item = [impl AsRef<str>; N]>,
) -> io::Result<()> {
    let rows: Vec<_> = rows.into_iter().collect();
    let rows = iter::once(headers).chain(rows.iter().map(|row| row.each_ref().map(AsRef::as_ref)));
    let mut widths = [0; N];
    for row in rows.clone() {
        for (width, cell) in widths.iter_mut().zip(row) {
            for line in cell.lines() {
                *width = (*width).max(line.chars().count());
            }
        }
    }

    let mut border = String::from("+");
    for width in widths {
        border.extend(iter::repeat_n('-', width + 2));
        border.push('+');
    }
    let newline = if cfg!(windows) { "\r\n" } else { "\n" };

    write!(output, "{border}{newline}")?;
    for row in rows {
        let height = row.iter().map(|cell| cell.lines().count()).max().unwrap_or_default().max(1);
        let mut lines = row.map(str::lines);
        for _ in 0..height {
            write!(output, "|")?;
            for (column, width) in lines.iter_mut().zip(widths) {
                let line = column.next().unwrap_or_default();
                write!(output, " {line:<width$} |")?;
            }
            write!(output, "{newline}")?;
        }
        write!(output, "{border}{newline}")?;
    }
    Ok(())
}
