//! Release-build log file. Logging and clearing share one handle so a clear really empties the file
//! and later lines start at the beginning (a second handle would leave the writer at its old offset).

use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

struct LogFile {
    path: PathBuf,
    file: Arc<Mutex<File>>,
}

static LOG: OnceLock<LogFile> = OnceLock::new();

/// Writer handed to tracing; each write locks the shared file.
pub struct LogWriter(Arc<Mutex<File>>);

impl Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(buf)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.0.lock().unwrap().flush()
    }
}

/// Creates (truncates) the log file; returns a factory for tracing's `with_writer`.
pub fn open(path: PathBuf) -> std::io::Result<impl Fn() -> LogWriter + Send + Sync + 'static> {
    let file = Arc::new(Mutex::new(File::create(&path)?));
    let shared = Arc::clone(&file);
    let _ = LOG.set(LogFile { path, file });
    Ok(move || LogWriter(Arc::clone(&shared)))
}

/// Current size in bytes, or None when logging goes to the console (debug builds).
pub fn size() -> Option<u64> {
    let log = LOG.get()?;
    std::fs::metadata(&log.path).ok().map(|m| m.len())
}

pub fn clear() -> std::io::Result<()> {
    let Some(log) = LOG.get() else { return Ok(()) };
    let mut file = log.file.lock().unwrap();
    file.set_len(0)?;
    file.seek(SeekFrom::Start(0))?;
    Ok(())
}

pub fn human_size(bytes: u64) -> String {
    match bytes {
        b if b < 1024 => format!("{b} B"),
        b if b < 1024 * 1024 => format!("{:.0} KB", b as f64 / 1024.0),
        b => format!("{:.1} MB", b as f64 / (1024.0 * 1024.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_empties_file_and_restarts_at_zero() {
        let path = std::env::temp_dir().join(format!("lookahead-log-test-{}.log", std::process::id()));
        let make = open(path.clone()).unwrap();
        make().write_all(b"first line that is long\n").unwrap();
        clear().unwrap();
        make().write_all(b"after\n").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"after\n");
        assert_eq!(size(), Some(6));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn sizes_read_naturally() {
        assert_eq!(human_size(512), "512 B");
        assert_eq!(human_size(20 * 1024), "20 KB");
        assert_eq!(human_size(3 * 1024 * 1024 + 300_000), "3.3 MB");
    }
}
