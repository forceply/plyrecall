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

#[derive(Clone, Debug, Serialize, Deserialize)]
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
        if path.exists() {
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
        let meta = fs::symlink_metadata(path).map_err(|e| format!("receipt unavailable: {e}"))?;
        if !meta.is_file() || meta.len() > 16384 {
            return Err("invalid receipt file".into());
        }
        let receipt: Receipt = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        if receipt.version != 1 || receipt.acknowledged_count < receipt.checkpoint.count {
            return Err("invalid receipt schema".into());
        }
        let runtime = Runtime::open_anchored(database, &receipt.checkpoint)?;
        runtime.verify_tip(receipt.acknowledged_count, &receipt.acknowledged_digest)?;
        Ok((
            Self {
                path: path.into(),
                receipt,
            },
            runtime,
        ))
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

    /// Acknowledgment boundary: if publication fails, return error and retry
    /// the original durable request after reopening. The old receipt still
    /// anchors its acknowledged prefix. A newer valid suffix is recovered.
    pub fn acknowledge(&mut self, runtime: &mut Runtime) -> Result<(), String> {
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
        let _ = runtime.retain_checkpoint(self.receipt.checkpoint.count);
        Ok(())
    }
}
