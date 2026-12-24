pub fn process_ids(session: i32) -> [i32; 1] {
    [session]
}

pub fn process_alive(pid: i32) -> bool {
    unsafe { libc::kill(pid, 0) == 0 }
}
