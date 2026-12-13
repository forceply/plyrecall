//! Product event storage. SQLite owns atomic commits and recovery; a hash chain
//! and externally held checkpoint receipt establish the audit boundary.
use super::ledger::Commit;
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    marker::PhantomData,
    path::{Path, PathBuf},
};

const APPLICATION: i64 = 0x5052434c;
const VERSION: i64 = 2;
const MAX_PAYLOAD: usize = 64 * 1024 * 1024;
const SCHEMA: &str = "
CREATE TABLE events(seq INTEGER PRIMARY KEY, request TEXT NOT NULL UNIQUE,
    payload TEXT NOT NULL, previous TEXT NOT NULL, digest TEXT NOT NULL);
CREATE TABLE tip(singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    count INTEGER NOT NULL, digest TEXT NOT NULL);
INSERT INTO tip VALUES(1,0,'');
CREATE TABLE checkpoints(count INTEGER PRIMARY KEY, digest TEXT NOT NULL,
    projection BLOB NOT NULL, checksum TEXT NOT NULL);
PRAGMA application_id=1347568460;
PRAGMA user_version=2;
";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub count: u64,
    pub digest: String,
    pub checkpoint_sha256: String,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn digest(seq: u64, id: &str, payload: &str, previous: &str) -> String {
    let mut h = Sha256::new();
    h.update(b"plyrecall-sqlite-event-v2\0");
    h.update(seq.to_le_bytes());
    for s in [id, payload, previous] {
        h.update((s.len() as u64).to_le_bytes());
        h.update(s.as_bytes());
    }
    format!("{:x}", h.finalize())
}

fn checksum(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn sql_int(n: u64) -> Result<i64, String> {
    i64::try_from(n).map_err(err)
}
fn nonnegative(n: i64) -> Result<u64, String> {
    u64::try_from(n).map_err(err)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

// SQLite WAL/SHM filenames must use the same underlying directory entry as
// the owner file. Canonicalize the parent for creation and the whole existing
// path for opening (including symlinks, junctions and Windows short names).
// Hard links have multiple directory entries, so reject them rather than
// attempting to use multiple SQLite WAL namespaces for one inode/file ID.
fn creation_path(path: &Path) -> Result<PathBuf, String> {
    let name = path.file_name().ok_or("invalid learning store filename")?;
    #[cfg(windows)]
    if name.to_string_lossy().contains(':') {
        return Err("alternate data streams are unsupported".into());
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    Ok(std::fs::canonicalize(parent).map_err(err)?.join(name))
}

fn single_link_file(path: &Path) -> Result<(), String> {
    let metadata = std::fs::metadata(path).map_err(err)?;
    if !metadata.is_file() {
        return Err("learning store must be a regular file".into());
    }
    #[cfg(unix)]
    let links = {
        use std::os::unix::fs::MetadataExt;
        metadata.nlink()
    };
    #[cfg(windows)]
    let links = windows_link_count(path)?;
    #[cfg(not(any(unix, windows)))]
    return Err("unsupported learning store filesystem identity".into());
    #[cfg(any(unix, windows))]
    if links != 1 {
        return Err("hard-linked learning store is unsupported".into());
    }
    Ok(())
}

#[cfg(windows)]
fn windows_link_count(path: &Path) -> Result<u64, String> {
    use std::{mem::MaybeUninit, os::windows::io::AsRawHandle};
    // ABI of BY_HANDLE_FILE_INFORMATION (DWORDs and three FILETIMEs).
    #[repr(C)]
    struct FileInformation {
        attributes: u32,
        creation: [u32; 2],
        access: [u32; 2],
        write: [u32; 2],
        volume: u32,
        size_high: u32,
        size_low: u32,
        links: u32,
        index_high: u32,
        index_low: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandle(
            handle: *mut std::ffi::c_void,
            info: *mut FileInformation,
        ) -> i32;
    }
    let file = File::open(path).map_err(err)?;
    let mut info = MaybeUninit::<FileInformation>::uninit();
    // SAFETY: the live File supplies a valid HANDLE; the ABI-sized output
    // buffer is writable, and the API initializes it on nonzero return.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), info.as_mut_ptr()) } == 0 {
        return Err(err(std::io::Error::last_os_error()));
    }
    Ok(u64::from(unsafe { info.assume_init() }.links))
}

fn existing_path(path: &Path) -> Result<PathBuf, String> {
    let path = std::fs::canonicalize(path).map_err(err)?;
    #[cfg(windows)]
    if path
        .file_name()
        .is_some_and(|n| n.to_string_lossy().contains(':'))
    {
        return Err("alternate data streams are unsupported".into());
    }
    single_link_file(&path)?;
    Ok(path)
}

// Explicit unlock is important on Unix: a concurrently spawned child can
// inherit the open file description between fork and exec, even with CLOEXEC.
// Closing only the parent's descriptor need not release flock immediately.
// SQLite connection is dropped first (declaration order); never unlink the lock.
struct OwnerLock(File);
impl Drop for OwnerLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

pub struct Store<E> {
    conn: Connection,
    // Separate lock file: never interfere with SQLite's own byte-range locks.
    _owner: OwnerLock,
    count: u64,
    digest: String,
    poisoned: bool,
    marker: PhantomData<E>,
    #[cfg(test)]
    fault: Option<Fault>,
}
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    BeforeInsert,
    AfterInsert,
    BeforeCommit,
    AfterCommit,
    Checkpoint,
    Import,
}

impl<E: Serialize + DeserializeOwned> Store<E> {
    fn lock(path: &Path) -> Result<OwnerLock, String> {
        let mut name = path.as_os_str().to_os_string();
        name.push(".owner");
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(name)
            .map_err(err)?;
        f.try_lock().map_err(|e| match e {
            std::fs::TryLockError::WouldBlock => "learning store is busy".to_string(),
            std::fs::TryLockError::Error(e) => format!("learning owner lock: {e}"),
        })?;
        Ok(OwnerLock(f))
    }

    fn connect(path: &Path, read_only: bool) -> Result<Connection, String> {
        let flags = if read_only {
            OpenFlags::SQLITE_OPEN_READ_ONLY
        } else {
            OpenFlags::SQLITE_OPEN_READ_WRITE
        };
        let conn = Connection::open_with_flags(path, flags).map_err(err)?;
        conn.busy_timeout(std::time::Duration::from_secs(2))
            .map_err(err)?;
        Ok(conn)
    }

    fn configure(conn: &Connection) -> Result<(), String> {
        let mode: String = conn
            .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))
            .map_err(err)?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err("WAL unavailable".into());
        }
        conn.execute_batch(
            "PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON; PRAGMA wal_autocheckpoint=1000; PRAGMA journal_size_limit=8388608;",
        )
        .map_err(err)
    }

    pub fn create(path: &Path) -> Result<Self, String> {
        let path = creation_path(path)?;
        let owner = Self::lock(&path)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(err)?;
        // Recheck the created entry before allowing SQLite to create sidecars.
        single_link_file(&path)?;
        let mut conn = Self::connect(&path, false)?;
        Self::configure(&conn)?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        tx.execute_batch(SCHEMA).map_err(err)?;
        tx.commit().map_err(err)?;
        #[cfg(unix)]
        File::open(
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )
        .map_err(err)?
        .sync_all()
        .map_err(err)?;
        Ok(Self {
            conn,
            _owner: owner,
            count: 0,
            digest: String::new(),
            poisoned: false,
            marker: PhantomData,
            #[cfg(test)]
            fault: None,
        })
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        Self::open_impl(path, true, false)
    }
    pub(crate) fn open_fast(path: &Path) -> Result<Self, String> {
        Self::open_impl(path, false, false)
    }
    pub(crate) fn open_read_only(path: &Path) -> Result<Self, String> {
        Self::open_impl(path, true, true)
    }
    fn open_impl(path: &Path, audit: bool, read_only: bool) -> Result<Self, String> {
        let path = existing_path(path)?;
        let owner = Self::lock(&path)?;
        single_link_file(&path)?;
        let conn = Self::connect(&path, read_only)?;
        let app: i64 = conn
            .query_row("PRAGMA application_id", [], |r| r.get(0))
            .map_err(err)?;
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(err)?;
        if app != APPLICATION || version != VERSION {
            return Err("unknown learning store schema; explicit migration required".into());
        }
        if audit {
            let check: String = conn
                .query_row("PRAGMA quick_check", [], |r| r.get(0))
                .map_err(err)?;
            if check != "ok" {
                return Err("SQLite integrity check failed".into());
            }
        }
        if !read_only {
            Self::configure(&conn)?;
        }
        let (count, digest) = conn
            .query_row("SELECT count,digest FROM tip WHERE singleton=1", [], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
            })
            .map_err(err)?;
        let actual: i64 = if audit {
            conn.query_row("SELECT count(*) FROM events", [], |r| r.get(0))
                .map_err(err)?
        } else {
            conn.query_row("SELECT coalesce(max(seq)+1,0) FROM events", [], |r| {
                r.get(0)
            })
            .map_err(err)?
        };
        if count != actual {
            return Err("event extent mismatch".into());
        }
        Ok(Self {
            conn,
            _owner: owner,
            count: nonnegative(count)?,
            digest,
            poisoned: false,
            marker: PhantomData,
            #[cfg(test)]
            fault: None,
        })
    }

    pub fn count(&self) -> u64 {
        self.count
    }

    /// Stream and verify the hash chain, with bounded per-record allocation.
    /// start/previous must be obtained from a verified checkpoint or genesis.
    pub fn replay(
        &self,
        start: u64,
        previous: &str,
        mut apply: impl FnMut(E) -> Result<(), String>,
    ) -> Result<(), String> {
        if start > self.count {
            return Err("checkpoint beyond store tip".into());
        }
        let mut stmt = self
            .conn
            .prepare(
                "SELECT seq,request,payload,previous,digest FROM events WHERE seq>=?1 ORDER BY seq",
            )
            .map_err(err)?;
        let mut rows = stmt.query([sql_int(start)?]).map_err(err)?;
        let mut expected = start;
        let mut prev = previous.to_owned();
        while let Some(row) = rows.next().map_err(err)? {
            let seq = nonnegative(row.get::<_, i64>(0).map_err(err)?)?;
            let id: String = row.get(1).map_err(err)?;
            let payload: String = row.get(2).map_err(err)?;
            let stored_prev: String = row.get(3).map_err(err)?;
            let stored_digest: String = row.get(4).map_err(err)?;
            if seq != expected
                || !valid_id(&id)
                || payload.len() > MAX_PAYLOAD
                || stored_prev != prev
                || digest(seq, &id, &payload, &prev) != stored_digest
            {
                return Err("event chain corrupt".into());
            }
            apply(serde_json::from_str(&payload).map_err(err)?)?;
            expected += 1;
            prev = stored_digest;
        }
        if expected != self.count || prev != self.digest {
            return Err("event tip mismatch".into());
        }
        Ok(())
    }

    pub fn event_by_id(&self, id: &str) -> Result<Option<(u64, E)>, String> {
        if self.poisoned {
            return Err("store poisoned; reopen".into());
        }
        if !valid_id(id) {
            return Err("invalid request id".into());
        }
        let row = self
            .conn
            .query_row(
                "SELECT seq,payload,previous,digest FROM events WHERE request=?1",
                [id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(err)?;
        row.map(|(seq, payload, previous, stored)| {
            let seq = nonnegative(seq)?;
            if payload.len() > MAX_PAYLOAD || stored != digest(seq, id, &payload, &previous) {
                return Err("receipt corrupt".into());
            }
            Ok((seq, serde_json::from_str(&payload).map_err(err)?))
        })
        .transpose()
    }

    pub fn duplicate(&self, id: &str, event: &E) -> Result<Option<u64>, String> {
        match self.event_by_id(id)? {
            Some((seq, old))
                if serde_json::to_string(&old).map_err(err)?
                    == serde_json::to_string(event).map_err(err)? =>
            {
                Ok(Some(seq))
            }
            Some(_) => Err("conflicting idempotency key".into()),
            None => Ok(None),
        }
    }

    pub fn append(&mut self, id: &str, event: &E) -> Result<Commit, String> {
        if let Some(seq) = self.duplicate(id, event)? {
            return Ok(Commit::Duplicate(seq));
        }
        #[cfg(test)]
        if self.fault == Some(Fault::BeforeInsert) {
            return Err("injected before insert".into());
        }
        let payload = serde_json::to_string(event).map_err(err)?;
        if payload.len() > MAX_PAYLOAD {
            return Err("event extent exceeded".into());
        }
        let next = digest(self.count, id, &payload, &self.digest);
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        tx.execute(
            "INSERT INTO events VALUES(?1,?2,?3,?4,?5)",
            params![sql_int(self.count)?, id, payload, self.digest, next],
        )
        .map_err(err)?;
        #[cfg(test)]
        if self.fault == Some(Fault::AfterInsert) {
            return Err("injected after insert".into());
        }
        let changed = tx.execute("UPDATE tip SET count=count+1,digest=?1 WHERE singleton=1 AND count=?2 AND digest=?3", params![next,sql_int(self.count)?,self.digest]).map_err(err)?;
        if changed != 1 {
            return Err("stale writer".into());
        }
        #[cfg(test)]
        if self.fault == Some(Fault::BeforeCommit) {
            return Err("injected before commit".into());
        }
        self.poisoned = true;
        tx.commit().map_err(err)?;
        #[cfg(test)]
        if self.fault == Some(Fault::AfterCommit) {
            return Err("injected after durable commit".into());
        }
        self.poisoned = false;
        let seq = self.count;
        self.count += 1;
        self.digest = next;
        Ok(Commit::Appended(seq))
    }

    /// Import an already validated, immutable v1 sequence in one transaction.
    /// An interrupted migration never exposes a valid partial learner history.
    pub fn import(&mut self, records: &[(&str, &E)]) -> Result<(), String> {
        self.import_payloads(
            records
                .iter()
                .map(|(id, e)| Ok(((*id).to_owned(), serde_json::to_string(e).map_err(err)?))),
        )
    }
    #[cfg(feature = "engineering-fixtures")]
    pub(crate) fn import_fixture(
        &mut self,
        records: impl Iterator<Item = Result<(String, E), String>>,
    ) -> Result<(), String> {
        self.import_payloads(records.map(|r| {
            let (id, e) = r?;
            Ok((id, serde_json::to_string(&e).map_err(err)?))
        }))
    }
    fn import_payloads(
        &mut self,
        records: impl Iterator<Item = Result<(String, String), String>>,
    ) -> Result<(), String> {
        if self.count != 0 || self.poisoned {
            return Err("migration destination must be empty".into());
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let mut previous = String::new();
        let mut count = 0u64;
        for record in records {
            let (id, payload) = record?;
            if !valid_id(&id) || payload.len() > MAX_PAYLOAD {
                return Err("invalid migration record".into());
            }
            let next = digest(count, &id, &payload, &previous);
            tx.execute(
                "INSERT INTO events VALUES(?1,?2,?3,?4,?5)",
                params![sql_int(count)?, id, payload, previous, next],
            )
            .map_err(err)?;
            previous = next;
            count += 1;
            #[cfg(test)]
            if self.fault == Some(Fault::Import) {
                return Err("injected interrupted migration".into());
            }
        }
        if count == 0 {
            return Err("empty migration".into());
        }
        tx.execute(
            "UPDATE tip SET count=?1,digest=?2 WHERE singleton=1",
            params![sql_int(count)?, previous],
        )
        .map_err(err)?;
        self.poisoned = true;
        tx.commit().map_err(err)?;
        self.poisoned = false;
        self.count = count;
        self.digest = previous;
        Ok(())
    }

    /// Copy the verified original frames, not a regenerated history. The
    /// destination is new and its entire imported sequence is one transaction.
    pub(crate) fn copy_history_to(&self, path: &Path) -> Result<Self, String> {
        if self.poisoned {
            return Err("store poisoned; reopen".into());
        }
        let mut dest = Self::create(path)?;
        let tx = dest
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let mut stmt = self
            .conn
            .prepare("SELECT seq,request,payload,previous,digest FROM events ORDER BY seq")
            .map_err(err)?;
        let mut rows = stmt.query([]).map_err(err)?;
        let mut count = 0u64;
        let mut previous = String::new();
        while let Some(row) = rows.next().map_err(err)? {
            let seq = nonnegative(row.get(0).map_err(err)?)?;
            let id: String = row.get(1).map_err(err)?;
            let payload: String = row.get(2).map_err(err)?;
            let prior: String = row.get(3).map_err(err)?;
            let hash: String = row.get(4).map_err(err)?;
            if seq != count
                || !valid_id(&id)
                || payload.len() > MAX_PAYLOAD
                || prior != previous
                || digest(seq, &id, &payload, &prior) != hash
            {
                return Err("event chain corrupt".into());
            }
            tx.execute(
                "INSERT INTO events VALUES(?1,?2,?3,?4,?5)",
                params![sql_int(seq)?, id, payload, prior, hash],
            )
            .map_err(err)?;
            count += 1;
            previous = hash;
        }
        if count != self.count || previous != self.digest {
            return Err("event tip mismatch".into());
        }
        tx.execute(
            "UPDATE tip SET count=?1,digest=?2 WHERE singleton=1",
            params![sql_int(count)?, previous],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        dest.count = count;
        dest.digest = previous;
        Ok(dest)
    }

    /// Snapshot is useful only with an independently retained receipt. An
    /// untrusted snapshot is never used to skip audit/replay.
    pub fn checkpoint(&mut self, projection: &[u8]) -> Result<Anchor, String> {
        if self.poisoned || projection.len() > MAX_PAYLOAD {
            return Err("checkpoint unavailable".into());
        }
        // A receipt may already refer to this count. Never overwrite its
        // projection (including after upgrading the projection encoder).
        let existing: Option<(String, Vec<u8>, String)> = self
            .conn
            .query_row(
                "SELECT digest,projection,checksum FROM checkpoints WHERE count=?1",
                [sql_int(self.count)?],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()
            .map_err(err)?;
        if let Some((digest, bytes, hash)) = existing {
            if digest != self.digest || bytes.len() > MAX_PAYLOAD || checksum(&bytes) != hash {
                return Err("existing checkpoint corrupt".into());
            }
            return Ok(Anchor {
                count: self.count,
                digest,
                checkpoint_sha256: hash,
            });
        }
        let anchor = Anchor {
            count: self.count,
            digest: self.digest.clone(),
            checkpoint_sha256: checksum(projection),
        };
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        tx.execute(
            "INSERT INTO checkpoints VALUES(?1,?2,?3,?4)",
            params![
                sql_int(anchor.count)?,
                anchor.digest,
                projection,
                anchor.checkpoint_sha256
            ],
        )
        .map_err(err)?;
        #[cfg(test)]
        if self.fault == Some(Fault::Checkpoint) {
            return Err("injected interrupted checkpoint".into());
        }
        tx.commit().map_err(err)?;
        Ok(anchor)
    }

    pub(crate) fn tip(&self) -> (u64, String) {
        (self.count, self.digest.clone())
    }

    pub(crate) fn verify_tip(&self, count: u64, digest: &str) -> Result<(), String> {
        if count > self.count {
            return Err("acknowledged tip missing".into());
        }
        let found: String = if count == 0 {
            String::new()
        } else {
            self.conn
                .query_row(
                    "SELECT digest FROM events WHERE seq=?1",
                    [sql_int(count - 1)?],
                    |r| r.get(0),
                )
                .map_err(err)?
        };
        if found != digest {
            return Err("acknowledged tip mismatch".into());
        }
        Ok(())
    }

    /// Only discard obsolete derived checkpoints after the replacement receipt
    /// has been published by its custodian. Original event rows are never removed.
    pub(crate) fn retain_checkpoint(&mut self, count: u64) -> Result<(), String> {
        self.conn
            .execute(
                "DELETE FROM checkpoints WHERE count < ?1",
                [sql_int(count)?],
            )
            .map_err(err)?;
        Ok(())
    }

    /// Recovery may ignore damaged derived projection bytes, but must still
    /// corroborate the external snapshot digest with the original checkpoint
    /// metadata or bytes. An unrelated well-formed checksum is not admission.
    pub(crate) fn verify_recovery_anchor(&self, anchor: &Anchor) -> Result<(), String> {
        self.verify_tip(anchor.count, &anchor.digest)?;
        let (stored_hash, bytes): (String, Vec<u8>) = self.conn.query_row(
            "SELECT checksum,projection FROM checkpoints WHERE count=?1 AND length(projection)<=?2",
            params![sql_int(anchor.count)?, MAX_PAYLOAD as i64],
            |r| Ok((r.get(0)?,r.get(1)?)),
        ).map_err(err)?;
        if stored_hash != anchor.checkpoint_sha256 && checksum(&bytes) != anchor.checkpoint_sha256 {
            return Err("trusted recovery checksum cannot be corroborated".into());
        }
        Ok(())
    }

    pub fn anchored_projection(&self, anchor: &Anchor) -> Result<Vec<u8>, String> {
        if anchor.count > self.count {
            return Err("trusted checkpoint is newer than store".into());
        }
        let prefix: String = if anchor.count == 0 {
            String::new()
        } else {
            self.conn
                .query_row(
                    "SELECT digest FROM events WHERE seq=?1",
                    [sql_int(anchor.count - 1)?],
                    |r| r.get(0),
                )
                .map_err(err)?
        };
        if prefix != anchor.digest {
            return Err("trusted prefix mismatch".into());
        }
        let (stored, bytes, hash): (String, Vec<u8>, String) = self
            .conn
            .query_row(
                "SELECT digest,projection,checksum FROM checkpoints WHERE count=?1",
                [sql_int(anchor.count)?],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(err)?;
        if bytes.len() > MAX_PAYLOAD
            || stored != anchor.digest
            || hash != anchor.checkpoint_sha256
            || checksum(&bytes) != hash
        {
            return Err("trusted checkpoint mismatch".into());
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static SERIAL: AtomicU64 = AtomicU64::new(0);
    struct Temp(std::path::PathBuf);
    impl Temp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "plyrecall-store-{}-{}",
                std::process::id(),
                SERIAL.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn owner_release_even_with_retained_descriptor() {
        let t = Temp::new();
        let path = t.0.join("store");
        let mut s = Store::<u32>::create(&path).unwrap();
        s.append("first", &1).unwrap();
        let inherited = s._owner.0.try_clone().unwrap();
        assert!(matches!(Store::<u32>::open(&path),Err(e) if e=="learning store is busy"));
        drop(s);
        let s = Store::<u32>::open(&path).unwrap();
        assert_eq!(s.count(), 1);
        drop(s);
        drop(inherited);
    }

    #[test]
    fn actual_transaction_fault_boundaries() {
        for f in [
            Fault::BeforeInsert,
            Fault::AfterInsert,
            Fault::BeforeCommit,
            Fault::AfterCommit,
        ] {
            let t = Temp::new();
            let path = t.0.join("store");
            let mut s = Store::<u32>::create(&path).unwrap();
            s.append("first", &1).unwrap();
            s.fault = Some(f);
            assert!(s.append("second", &2).is_err());
            drop(s);
            let mut s = Store::<u32>::open(&path).unwrap();
            let committed = f == Fault::AfterCommit;
            assert_eq!(s.count(), if committed { 2 } else { 1 });
            assert_eq!(
                s.append("second", &2).unwrap(),
                if committed {
                    Commit::Duplicate(1)
                } else {
                    Commit::Appended(1)
                }
            );
            assert!(s.append("second", &3).is_err());
            let mut events = Vec::new();
            s.replay(0, "", |e| {
                events.push(e);
                Ok(())
            })
            .unwrap();
            assert_eq!(events, [1, 2]);
        }
    }

    #[test]
    fn checkpoint_and_import_failures_are_atomic() {
        let t = Temp::new();
        let path = t.0.join("store");
        let mut s = Store::<u32>::create(&path).unwrap();
        s.fault = Some(Fault::Import);
        assert!(s.import(&[("one", &1), ("two", &2)]).is_err());
        drop(s);
        let mut s = Store::<u32>::open(&path).unwrap();
        assert_eq!(s.count(), 0);
        s.import(&[("one", &1), ("two", &2)]).unwrap();
        let a = s.checkpoint(b"first").unwrap();
        assert_eq!(a, s.checkpoint(b"new encoder").unwrap());
        assert_eq!(s.anchored_projection(&a).unwrap(), b"first");
        s.append("three", &3).unwrap();
        s.fault = Some(Fault::Checkpoint);
        assert!(s.checkpoint(b"second").is_err());
        drop(s);
        let mut s = Store::<u32>::open(&path).unwrap();
        assert_eq!(s.anchored_projection(&a).unwrap(), b"first");
        let b = s.checkpoint(b"second").unwrap();
        assert_eq!(s.anchored_projection(&b).unwrap(), b"second");
    }

    #[test]
    fn sqlite_full_does_not_publish_partial_event() {
        let t = Temp::new();
        let path = t.0.join("store");
        let mut s = Store::<String>::create(&path).unwrap();
        s.append("one", &"short".to_string()).unwrap();
        let pages: i64 = s
            .conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .unwrap();
        s.conn.pragma_update(None, "max_page_count", pages).unwrap();
        let large = "x".repeat(1024 * 1024);
        let error = s.append("full", &large).unwrap_err();
        assert!(error.to_lowercase().contains("full"), "{error}");
        drop(s);
        let s = Store::<String>::open(&path).unwrap();
        assert_eq!(s.count(), 1);
        assert!(s.event_by_id("full").unwrap().is_none());
    }
}
