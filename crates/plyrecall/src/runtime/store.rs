//! Product event storage. SQLite owns atomic commits and recovery; a hash chain
//! and externally held checkpoint receipt establish the audit boundary.
use super::ledger::Commit;
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    marker::PhantomData,
    path::Path,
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

pub struct Store<E> {
    conn: Connection,
    // Separate lock file: never interfere with SQLite's own byte-range locks.
    _owner: File,
    count: u64,
    digest: String,
    poisoned: bool,
    marker: PhantomData<E>,
}

impl<E: Serialize + DeserializeOwned> Store<E> {
    fn lock(path: &Path) -> Result<File, String> {
        let mut name = path.as_os_str().to_os_string();
        name.push(".owner");
        let f = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(name)
            .map_err(err)?;
        f.try_lock()
            .map_err(|_| "learning store is busy".to_string())?;
        Ok(f)
    }

    fn connect(path: &Path) -> Result<Connection, String> {
        let conn =
            Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(err)?;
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
            "PRAGMA synchronous=FULL; PRAGMA foreign_keys=ON; PRAGMA wal_autocheckpoint=1000;",
        )
        .map_err(err)
    }

    pub fn create(path: &Path) -> Result<Self, String> {
        let owner = Self::lock(path)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(err)?;
        let mut conn = Self::connect(path)?;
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
        })
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        Self::open_impl(path, true)
    }
    pub(crate) fn open_fast(path: &Path) -> Result<Self, String> {
        Self::open_impl(path, false)
    }
    fn open_impl(path: &Path, audit: bool) -> Result<Self, String> {
        let owner = Self::lock(path)?;
        let conn = Self::connect(path)?;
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
        Self::configure(&conn)?;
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
        let changed = tx.execute("UPDATE tip SET count=count+1,digest=?1 WHERE singleton=1 AND count=?2 AND digest=?3", params![next,sql_int(self.count)?,self.digest]).map_err(err)?;
        if changed != 1 {
            return Err("stale writer".into());
        }
        self.poisoned = true;
        tx.commit().map_err(err)?;
        self.poisoned = false;
        let seq = self.count;
        self.count += 1;
        self.digest = next;
        Ok(Commit::Appended(seq))
    }

    /// Import an already validated, immutable v1 sequence in one transaction.
    /// An interrupted migration never exposes a valid partial learner history.
    pub fn import(&mut self, records: &[(&str, &E)]) -> Result<(), String> {
        if self.count != 0 || self.poisoned || records.is_empty() {
            return Err("migration destination must be empty".into());
        }
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let mut previous = String::new();
        for (index, (id, event)) in records.iter().enumerate() {
            if !valid_id(id) {
                return Err("invalid migration request".into());
            }
            let payload = serde_json::to_string(event).map_err(err)?;
            if payload.len() > MAX_PAYLOAD {
                return Err("migration event too large".into());
            }
            let next = digest(index as u64, id, &payload, &previous);
            tx.execute(
                "INSERT INTO events VALUES(?1,?2,?3,?4,?5)",
                params![sql_int(index as u64)?, id, payload, previous, next],
            )
            .map_err(err)?;
            previous = next;
        }
        tx.execute(
            "UPDATE tip SET count=?1,digest=?2 WHERE singleton=1",
            params![sql_int(records.len() as u64)?, previous],
        )
        .map_err(err)?;
        self.poisoned = true;
        tx.commit().map_err(err)?;
        self.poisoned = false;
        self.count = records.len() as u64;
        self.digest = previous;
        Ok(())
    }

    /// Snapshot is useful only with an independently retained receipt. An
    /// untrusted snapshot is never used to skip audit/replay.
    pub fn checkpoint(&mut self, projection: &[u8]) -> Result<Anchor, String> {
        if self.poisoned || projection.len() > MAX_PAYLOAD {
            return Err("checkpoint unavailable".into());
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
            "INSERT OR REPLACE INTO checkpoints VALUES(?1,?2,?3,?4)",
            params![
                sql_int(anchor.count)?,
                anchor.digest,
                projection,
                anchor.checkpoint_sha256
            ],
        )
        .map_err(err)?;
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
