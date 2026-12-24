use rustix::fs::Stat;

use crate::i18n::tools as text;

pub fn stat_device_and_mode(stat: &Stat) -> (u64, u32) {
    (stat.st_dev as u64, u32::from(stat.st_mode))
}

pub fn basename_error(name: impl AsRef<str>) -> Option<&'static str> {
    let name = name.as_ref();
    name.contains(':').then(text::name_colon)
}
