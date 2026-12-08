use std::io;
use std::path::Path;
use std::time::Duration;

pub(super) use std::os::unix::net::UnixStream as Stream;

pub(super) fn connect(
    path: &Path,
    read_timeout: Duration,
    write_timeout: Duration,
) -> io::Result<(Stream, Stream)> {
    let writer = Stream::connect(path)?;
    writer.set_read_timeout(Some(read_timeout))?;
    writer.set_write_timeout(Some(write_timeout))?;
    Ok((writer.try_clone()?, writer))
}
