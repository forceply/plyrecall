//! Owner-held receipt. The database and receipt are separate files, not separate
//! security principals. A same-user adversary replacing both defeats rollback
//! detection. Ordinary open verifies the trusted projection and its suffix;
//! full audit independently validates the retained historical prefix.
use super::{session::Runtime, store::Anchor};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    version: u32,
    checkpoint: Anchor,
    acknowledged_count: u64,
    acknowledged_digest: String,
}

pub struct Custody {
    path: PathBuf,
    receipt: Receipt,
}

impl Custody {
    /// Explicit admission of a fully audited existing/new store. No overwrite.
    pub fn enroll(path: &Path, runtime: &mut Runtime) -> Result<Self, String> {
        if path.symlink_metadata().is_ok() {
            return Err("receipt already exists".into());
        }
        let checkpoint = runtime.checkpoint()?;
        let (acknowledged_count, acknowledged_digest) = runtime.tip();
        let result = Self {
            path: path.into(),
            receipt: Receipt {
                version: 1,
                checkpoint,
                acknowledged_count,
                acknowledged_digest,
            },
        };
        result.publish()?;
        Ok(result)
    }

    pub fn open(path: &Path, database: &Path) -> Result<(Self, Runtime), String> {
        let (runtime, receipt) = Runtime::open_anchored_with(database, || {
            let receipt = Self::read(path)?;
            Ok((receipt.checkpoint.clone(), receipt))
        })?;
        runtime.verify_tip(receipt.acknowledged_count, &receipt.acknowledged_digest)?;
        Ok((
            Self {
                path: path.into(),
                receipt,
            },
            runtime,
        ))
    }

    /// Complete original-event audit, including the independently held
    /// acknowledgment and checkpoint bytes. Does not adopt or write progress.
    pub fn audit(path: &Path, database: &Path) -> Result<(u64, String), String> {
        let runtime = Runtime::open_read_only(database)?;
        let receipt = Self::read(path)?;
        runtime.verify_tip(receipt.acknowledged_count, &receipt.acknowledged_digest)?;
        runtime.verify_checkpoint(&receipt.checkpoint)?;
        Ok(runtime.tip())
    }

    /// Explicit non-destructive recovery from a damaged derived checkpoint.
    /// The original database and receipt remain intact. A valid, independently
    /// retained receipt and a complete, valid original event chain are required.
    pub fn recover_to(
        path: &Path,
        database: &Path,
        new_database: &Path,
        new_receipt: &Path,
    ) -> Result<(u64, String), String> {
        let receipt = Self::read(path)?;
        let runtime = Runtime::open_read_only(database)?;
        if Self::read(path)? != receipt {
            return Err("receipt changed during recovery admission".into());
        }
        runtime.verify_recovery_anchor(&receipt.checkpoint)?;
        runtime.verify_tip(receipt.acknowledged_count, &receipt.acknowledged_digest)?;
        if new_receipt.symlink_metadata().is_ok() {
            return Err("recovery receipt already exists".into());
        }
        let mut restored = runtime.copy_history_to(new_database)?;
        let tip = restored.tip();
        if tip != runtime.tip() {
            return Err("recovered history differs".into());
        }
        Self::enroll(new_receipt, &mut restored)?;
        Ok(tip)
    }

    fn read(path: &Path) -> Result<Receipt, String> {
        let meta = fs::symlink_metadata(path).map_err(|e| format!("receipt unavailable: {e}"))?;
        if !meta.is_file() || meta.len() > 16384 {
            return Err("invalid receipt file".into());
        }
        let receipt: Receipt = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        // All issued digests use canonical lowercase SHA-256 hex. A live
        // learner receipt always refers to a nonempty history (Create).
        let valid_digest = |s: &str| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        };
        if receipt.version != 1
            || receipt.checkpoint.count == 0
            || receipt.acknowledged_count < receipt.checkpoint.count
            || receipt.acknowledged_count > i64::MAX as u64
            || !valid_digest(&receipt.checkpoint.digest)
            || !valid_digest(&receipt.checkpoint.checkpoint_sha256)
            || !valid_digest(&receipt.acknowledged_digest)
            || (receipt.acknowledged_count == receipt.checkpoint.count
                && receipt.acknowledged_digest != receipt.checkpoint.digest)
        {
            return Err("invalid receipt schema or digest".into());
        }
        Ok(receipt)
    }

    fn publish(&self) -> Result<(), String> {
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        // Only the database owner may publish. A leftover temp is unacknowledged.
        let mut temp = self.path.as_os_str().to_os_string();
        temp.push(".pending");
        let temp = PathBuf::from(temp);
        if temp.exists() {
            fs::remove_file(&temp).map_err(|e| e.to_string())?;
        }
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&temp).map_err(|e| e.to_string())?;
        f.write_all(&serde_json::to_vec(&self.receipt).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        drop(f);
        fs::rename(&temp, &self.path).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        fs::File::open(parent)
            .and_then(|f| f.sync_all())
            .map_err(|e| e.to_string())?;
        #[cfg(not(unix))]
        let _ = parent;
        Ok(())
    }

    /// Admission must precede any interruption/pause event. Unlike the
    /// dispatch guard, this permits a valid committed, unacknowledged suffix.
    pub(crate) fn verify_attachment(&self, runtime: &Runtime) -> Result<(), String> {
        runtime.check_ready()?;
        if Self::read(&self.path)? != self.receipt {
            return Err("receipt changed; reopen required".into());
        }
        runtime.verify_tip(
            self.receipt.acknowledged_count,
            &self.receipt.acknowledged_digest,
        )?;
        runtime.verify_checkpoint(&self.receipt.checkpoint)
    }

    pub(crate) fn verify_current(&self, runtime: &Runtime) -> Result<(), String> {
        runtime.check_ready()?;
        if Self::read(&self.path)? != self.receipt {
            return Err("receipt changed; reopen required".into());
        }
        if runtime.tip()
            != (
                self.receipt.acknowledged_count,
                self.receipt.acknowledged_digest.clone(),
            )
        {
            return Err("unacknowledged progress; retry original request".into());
        }
        Ok(())
    }

    /// Acknowledgment boundary: if publication fails, return error and retry
    /// the original durable request after reopening. The old receipt still
    /// anchors its acknowledged prefix. A newer valid suffix is recovered.
    pub fn acknowledge(&mut self, runtime: &mut Runtime) -> Result<(), String> {
        runtime.check_ready()?;
        if Self::read(&self.path)? != self.receipt {
            return Err("receipt changed; reopen required".into());
        }
        let (count, digest) = runtime.tip();
        if count < self.receipt.acknowledged_count {
            return Err("receipt rollback".into());
        }
        if count == self.receipt.acknowledged_count && digest == self.receipt.acknowledged_digest {
            return Ok(());
        }
        runtime.verify_tip(
            self.receipt.acknowledged_count,
            &self.receipt.acknowledged_digest,
        )?;
        let mut next = self.receipt.clone();
        if count.saturating_sub(next.checkpoint.count) >= 1024 {
            next.checkpoint = runtime.checkpoint()?;
        }
        next.acknowledged_count = count;
        next.acknowledged_digest = digest;
        let prior = std::mem::replace(&mut self.receipt, next);
        if let Err(e) = self.publish() {
            self.receipt = prior;
            return Err(e);
        }
        // Receipt already durable; cleanup is best effort, not an ack condition.
        if prior.checkpoint.count != self.receipt.checkpoint.count {
            let _ = runtime.retain_checkpoint(self.receipt.checkpoint.count);
        }
        Ok(())
    }
}
