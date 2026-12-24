use std::backtrace::Backtrace;
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};

pub fn install(log_file: impl Into<PathBuf>) {
    let log_file = log_file.into();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if record(info, &log_file).is_some() {
            tracing::error!(path = %log_file.display(), "已记录崩溃信息");
        }
        previous(info);
    }));
}

fn record(info: &PanicHookInfo<'_>, path: impl AsRef<Path>) -> Option<()> {
    let path = path.as_ref();
    std::fs::create_dir_all(path.parent()?).ok()?;
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path).ok()?;
    let location = match info.location() {
        Some(location) => {
            format!("{}:{}:{}", location.file(), location.line(), location.column())
        },
        None => "未知位置".to_owned(),
    };
    let message = match info.payload().downcast_ref::<&str>() {
        Some(message) => (*message).to_owned(),
        None => match info.payload().downcast_ref::<String>() {
            Some(message) => message.clone(),
            None => "未知 panic".to_owned(),
        },
    };
    let thread = std::thread::current();
    let name = thread.name().unwrap_or("未命名线程").to_owned();
    let backtrace = Backtrace::force_capture();
    writeln!(
        file,
        "时间: {}\n线程: {}\n位置: {}\n信息: {}\n调用栈:\n{}",
        jiff::Timestamp::now(),
        name,
        location,
        message,
        backtrace
    )
    .ok()?;
    Some(())
}
