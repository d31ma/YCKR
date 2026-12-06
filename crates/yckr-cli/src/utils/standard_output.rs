use std::fs::File;
use std::io;

pub struct StandardOutput;

impl StandardOutput {
    #[cfg(unix)]
    pub fn copy() -> io::Result<File> {
        use std::os::fd::AsFd as _;
        Ok(File::from(io::stdout().as_fd().try_clone_to_owned()?))
    }

    #[cfg(windows)]
    pub fn copy() -> io::Result<File> {
        use std::os::windows::io::AsHandle as _;
        Ok(File::from(io::stdout().as_handle().try_clone_to_owned()?))
    }
}
