//! Single-writer, checksummed, append-only event journal.
//! The owner must explicitly handle corruption; opening never truncates evidence.
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, SeekFrom, Write},
    path::Path,
};

const HEADER: &str = "plyrecall-ledger-v1\n";
const MAX_RECORD: usize = 8 * 1024 * 1024;
const MAX_FILE: u64 = 128 * 1024 * 1024;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Encoding(serde_json::Error),
    UnsupportedVersion,
    Corrupt,
    ConflictingId,
    Limit,
    Poisoned,
    Busy,
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Self::Encoding(e)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    sequence: u64,
    previous: String,
    id: String,
    payload: String,
    digest: String,
}
impl Frame {
    fn digest(&self) -> String {
        let mut h = Sha256::new();
        h.update(b"plyrecall-ledger-v1\0");
        h.update(self.sequence.to_le_bytes());
        for s in [&self.previous, &self.id, &self.payload] {
            h.update((s.len() as u64).to_le_bytes());
            h.update(s.as_bytes());
        }
        format!("{:x}", h.finalize())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Commit {
    Appended(u64),
    Duplicate(u64),
}

pub struct Ledger<E> {
    file: File,
    events: Vec<E>,
    ids: BTreeMap<String, (u64, String)>,
    previous: String,
    bytes: u64,
    poisoned: bool,
}

impl<E> Drop for Ledger<E> {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}
impl<E: Serialize + DeserializeOwned> Ledger<E> {
    /// Explicit creation only. Never replaces an existing journal.
    pub fn create(path: &Path) -> Result<Self, Error> {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)?;
        file.try_lock().map_err(|_| Error::Busy)?;
        file.write_all(HEADER.as_bytes())?;
        file.sync_all()?;
        #[cfg(unix)]
        File::open(
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?
        .sync_all()?;
        Ok(Self::empty(file))
    }

    fn empty(file: File) -> Self {
        Self {
            file,
            events: Vec::new(),
            ids: BTreeMap::new(),
            previous: String::new(),
            bytes: HEADER.len() as u64,
            poisoned: false,
        }
    }

    /// Exclusive writer ownership for the lifetime of this handle.
    /// A torn record is a hard error, not permission to discard history.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let file = OpenOptions::new().read(true).write(true).open(path)?;
        file.try_lock().map_err(|_| Error::Busy)?;
        let size = file.metadata()?.len();
        if size > MAX_FILE {
            return Err(Error::Limit);
        }
        let mut ledger = Self::empty(file);
        let mut reader = BufReader::new(&mut ledger.file);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        if line != HEADER {
            return Err(Error::UnsupportedVersion);
        }
        loop {
            line.clear();
            let n = reader.read_line(&mut line)?;
            if n == 0 {
                break;
            }
            if n > MAX_RECORD || !line.ends_with('\n') {
                return Err(Error::Corrupt);
            }
            let frame: Frame = serde_json::from_str(&line).map_err(|_| Error::Corrupt)?;
            let sequence = ledger.events.len() as u64;
            if frame.sequence != sequence
                || frame.previous != ledger.previous
                || frame.digest != frame.digest()
                || !valid_id(&frame.id)
                || ledger.ids.contains_key(&frame.id)
            {
                return Err(Error::Corrupt);
            }
            let event = serde_json::from_str(&frame.payload).map_err(|_| Error::Corrupt)?;
            ledger.events.push(event);
            ledger.ids.insert(frame.id, (sequence, frame.payload));
            ledger.previous = frame.digest;
            ledger.bytes += n as u64;
        }
        drop(reader);
        ledger.file.seek(SeekFrom::End(0))?;
        // Adopt a complete frame left by an interrupted writer before reporting duplicates.
        ledger.file.sync_all()?;
        Ok(ledger)
    }

    /// Explicit, non-destructive recovery of an unterminated final frame.
    /// Validate the entire committed prefix and write it to a *new* file.
    /// The original journal is left intact for investigation; never recover
    /// a terminated invalid frame or an unknown version by truncation.
    pub fn recover_torn_tail(source: &Path, destination: &Path) -> Result<u64, Error> {
        let mut input = OpenOptions::new().read(true).write(true).open(source)?;
        input.try_lock().map_err(|_| Error::Busy)?;
        if input.metadata()?.len() > MAX_FILE {
            return Err(Error::Limit);
        }
        let mut raw = Vec::new();
        input.read_to_end(&mut raw)?;
        if !raw.starts_with(HEADER.as_bytes()) {
            return Err(Error::UnsupportedVersion);
        }
        if raw.ends_with(b"\n") {
            return Err(Error::Corrupt);
        }
        let end = raw
            .iter()
            .rposition(|b| *b == b'\n')
            .ok_or(Error::Corrupt)?
            + 1;
        let prefix = &raw[..end];
        let mut previous = String::new();
        let mut ids = BTreeMap::new();
        let mut count = 0u64;
        for line in prefix[HEADER.len()..].split_inclusive(|b| *b == b'\n') {
            if line.len() > MAX_RECORD {
                return Err(Error::Limit);
            }
            let frame: Frame = serde_json::from_slice(line).map_err(|_| Error::Corrupt)?;
            if frame.sequence != count
                || frame.previous != previous
                || frame.digest != frame.digest()
                || !valid_id(&frame.id)
                || ids.insert(frame.id, ()).is_some()
            {
                return Err(Error::Corrupt);
            }
            let _: E = serde_json::from_str(&frame.payload).map_err(|_| Error::Corrupt)?;
            previous = frame.digest;
            count += 1;
        }
        let mut output = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(destination)?;
        output.try_lock().map_err(|_| Error::Busy)?;
        output.write_all(prefix)?;
        output.sync_all()?;
        #[cfg(unix)]
        File::open(
            destination
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new(".")),
        )?
        .sync_all()?;
        Ok(count)
    }

    pub fn events(&self) -> &[E] {
        &self.events
    }

    pub fn records(&self) -> Vec<(&str, &E)> {
        let mut records: Vec<_> = self
            .ids
            .iter()
            .map(|(id, (seq, _))| (*seq, id.as_str(), &self.events[*seq as usize]))
            .collect();
        records.sort_unstable_by_key(|r| r.0);
        records
            .into_iter()
            .map(|(_, id, event)| (id, event))
            .collect()
    }

    pub fn event_by_id(&self, id: &str) -> Option<&E> {
        self.ids
            .get(id)
            .and_then(|(sequence, _)| self.events.get(*sequence as usize))
    }

    pub fn duplicate(&self, id: &str, event: &E) -> Result<Option<u64>, Error> {
        if self.poisoned {
            return Err(Error::Poisoned);
        }
        if !valid_id(id) {
            return Err(Error::Limit);
        }
        match self.ids.get(id) {
            None => Ok(None),
            Some((sequence, original)) if *original == serde_json::to_string(event)? => {
                Ok(Some(*sequence))
            }
            Some(_) => Err(Error::ConflictingId),
        }
    }

    /// One event is one transaction. No success is returned before sync_all.
    /// After an I/O failure the handle is poisoned; callers must reopen and
    /// reconcile the idempotency key instead of blindly retrying.
    pub fn append(&mut self, id: &str, event: E) -> Result<Commit, Error> {
        if let Some(seq) = self.duplicate(id, &event)? {
            return Ok(Commit::Duplicate(seq));
        }
        let payload = serde_json::to_string(&event)?;
        let mut frame = Frame {
            sequence: self.events.len() as u64,
            previous: self.previous.clone(),
            id: id.into(),
            payload,
            digest: String::new(),
        };
        frame.digest = frame.digest();
        let mut bytes = serde_json::to_vec(&frame)?;
        bytes.push(b'\n');
        if bytes.len() > MAX_RECORD || self.bytes + bytes.len() as u64 > MAX_FILE {
            return Err(Error::Limit);
        }
        self.poisoned = true;
        self.file.write_all(&bytes)?;
        self.file.sync_all()?;
        self.events.push(event);
        self.ids.insert(frame.id, (frame.sequence, frame.payload));
        self.previous = frame.digest;
        self.bytes += bytes.len() as u64;
        self.poisoned = false;
        Ok(Commit::Appended(frame.sequence))
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
