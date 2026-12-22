#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

#[cfg(unix)]
pub use self::unix::{Connector, bind, endpoint_label};
#[cfg(windows)]
pub use self::windows::{Connector, bind, endpoint_label};
