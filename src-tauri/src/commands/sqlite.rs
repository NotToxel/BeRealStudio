use rusqlite::{Connection, OpenFlags, Result};
use std::{path::Path, time::Duration};

pub fn open_sqlite(path: impl AsRef<Path>, writable: bool) -> Result<Connection> {
    let db = if writable {
        Connection::open(path)?
    } else {
        Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?
    };
    db.busy_timeout(Duration::from_secs(5))?;
    if writable {
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;")?;
    }
    Ok(db)
}
