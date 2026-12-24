use rustix::fs::Stat;

pub fn stat_device_and_mode(stat: &Stat) -> (u64, u32) {
    (stat.st_dev, stat.st_mode)
}
