// System keyring holds the data. The only disk marker is a random commit ID.
// Invalidate before a rotation so that a partial write can never activate stale routes.
use super::*;
use keyring::{Entry, Error};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};
// keyring's macOS backend uses the legacy SecKeychain APIs. Suppress UI for
// automatic access only. A locked or untrusted item must fail, never bypass ACLs.
#[cfg(all(target_os = "macos", not(test)))]
mod interaction {
    use super::*;
    #[link(name = "Security", kind = "framework")]
    extern "C" {
        fn SecKeychainSetUserInteractionAllowed(state: u8) -> i32;
        fn SecKeychainGetUserInteractionAllowed(state: *mut u8) -> i32;
    }
    pub(super) struct Quiet(u8);
    impl Drop for Quiet {
        fn drop(&mut self) {
            unsafe {
                SecKeychainSetUserInteractionAllowed(self.0);
            }
        }
    }
    pub(super) fn quiet() -> Result<Quiet> {
        let mut prior = 0;
        // SAFETY: Security.framework takes a Boolean byte, and prior is writable.
        unsafe {
            if SecKeychainGetUserInteractionAllowed(&mut prior) != 0
                || SecKeychainSetUserInteractionAllowed(0) != 0
            {
                return Err(FAILURE.into());
            }
        }
        Ok(Quiet(prior))
    }
}
#[cfg(any(not(target_os = "macos"), test))]
mod interaction {
    pub(super) fn quiet() -> super::Result<Option<()>> {
        Ok(None)
    }
}
pub(crate) fn silent<T>(action: impl FnOnce() -> Result<T>) -> Result<T> {
    let _guard = interaction::quiet()?;
    action()
}
const FAILURE: &str = "无法访问系统凭据库。请检查系统权限并保留当前窗口。";
const PARTS: usize = 12;
const BUNDLE: usize = (MAX + 1) * PARTS;
const ENTRIES: usize = BUNDLE + 1;
const FORMAT: &str = "LB9:";
#[derive(Serialize, Deserialize)]
struct Bundle {
    manifest: Manifest,
    accounts: std::collections::BTreeMap<usize, serde_json::Value>,
}
#[derive(Default)]
pub struct Vault {
    pub path: Option<PathBuf>,
    pub enabled: bool,
    pub error: String,
    pub retryable: bool,
    pub restore_pending: bool,
    // Only in-memory fingerprints and layout information. Never cache a second copy of secrets.
    snapshot: Option<Snapshot>,
}
#[derive(Default)]
struct Snapshot {
    commit: String,
    meta: [u8; 32],
    slots: [Option<Record>; MAX],
    manifest_parts: usize,
}
#[derive(Clone)]
struct Record {
    version: String,
    digest: [u8; 32],
    parts: usize,
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    commit: String,
    members: Vec<usize>,
    #[serde(default)]
    versions: Option<Vec<String>>,
    work: Option<usize>,
    protected: bool,
    meeting: i64,
}
#[derive(Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    calendar: bool,
    commit: String,
    index: usize,
    user: Account,
    verified: bool,
    rule: monitor::Rule,
    room: Option<String>,
    #[serde(default)]
    room_external: bool,
    #[serde(default)]
    groups: Option<std::collections::BTreeMap<String, bool>>,
    #[serde(default)]
    filters: std::collections::BTreeMap<String, monitor::Filter>,
    #[serde(default)]
    alias: String,
    #[serde(default)]
    paused: bool,
    #[serde(default)]
    trust: work::Trust,
    #[serde(default)]
    prefs: work::Prefs,
    #[serde(default)]
    scopes: Option<Vec<String>>,
}
#[cfg(test)]
pub(crate) fn entry(i: usize) -> Result<&'static Entry> {
    static VAULT: std::sync::LazyLock<[Entry; ENTRIES]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|_| {
            Entry::new_with_credential(Box::<keyring::mock::MockCredential>::default())
        })
    });
    Ok(&VAULT[i])
}
#[cfg(not(test))]
fn entry(i: usize) -> Result<Entry> {
    if i >= ENTRIES {
        return Err(FAILURE.into());
    }
    let name = match i {
        BUNDLE => "connections-v3".into(),
        0 => "account-a".into(),
        1 => "account-b".into(),
        _ => format!("part-{i}"),
    };
    Entry::new("local.larkbridge.desktop.v2", &name).map_err(|_| FAILURE.into())
}
fn clear(i: usize) -> Result<()> {
    match entry(i)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        _ => Err(FAILURE.into()),
    }
}
fn parts(bytes: &[u8]) -> Result<usize> {
    let Some(header) = bytes.strip_prefix(b"LB6:") else {
        return Ok(0);
    };
    std::str::from_utf8(header)
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| (1..PARTS).contains(n))
        .ok_or(FAILURE.into())
}
fn read(i: usize) -> Result<Option<(Vec<u8>, usize)>> {
    let raw = match entry(i)?.get_secret() {
        Ok(raw) => raw,
        Err(Error::NoEntry) => return Ok(None),
        _ => return Err(FAILURE.into()),
    };
    let n = parts(&raw)?;
    if n == 0 {
        return Ok(Some((raw, 0)));
    }
    let mut all = vec![];
    for k in 1..=n {
        all.extend(
            entry(i + k * (MAX + 1))?
                .get_secret()
                .map_err(|_| FAILURE)?,
        )
    }
    Ok(Some((all, n)))
}
// A loaded snapshot tells us exactly which chunks to retire. Only discover the
// previous layout on first save or recovery after an interrupted write.
fn write(i: usize, bytes: Option<&[u8]>, known: Option<usize>) -> Result<usize> {
    let old = match known {
        Some(n) => n,
        None => match entry(i)?.get_secret() {
            Ok(v) => parts(&v)?,
            Err(Error::NoEntry) if bytes.is_none() => return Ok(0),
            Err(Error::NoEntry) => 0,
            _ => return Err(FAILURE.into()),
        },
    };
    let mut chunks = 0;
    if let Some(raw) = bytes {
        if raw.len() > 2300 {
            chunks = raw.len().div_ceil(2300);
            if chunks >= PARTS {
                return Err(FAILURE.into());
            }
            entry(i)?
                .set_secret(format!("LB6:{chunks}").as_bytes())
                .map_err(|_| FAILURE)?;
            for (k, c) in raw.chunks(2300).enumerate() {
                entry(i + (k + 1) * (MAX + 1))?
                    .set_secret(c)
                    .map_err(|_| FAILURE)?
            }
        } else {
            entry(i)?.set_secret(raw).map_err(|_| FAILURE)?
        }
    } else {
        clear(i)?
    }
    for k in (chunks + 1)..=old {
        clear(i + k * (MAX + 1))?
    }
    Ok(chunks)
}
fn fingerprint<T: Serialize>(value: &T) -> Result<[u8; 32]> {
    Ok(Sha256::digest(serde_json::to_vec(value).map_err(|_| FAILURE)?).into())
}
impl Bridge {
    fn stored_slot(&self, i: usize) -> Option<serde_json::Value> {
        let x = self.slots[i].as_ref().filter(|x| x.confirmed)?;
        let r = &self.routes[i];
        Some(serde_json::json!({
            "index":i, "user":&x.user, "verified":x.trusted(), "trust":x.trust,
            "calendar":x.calendar, "rule":r.rule, "groups":r.groups, "filters":r.filters,
            "alias":r.alias, "paused":r.paused, "prefs":self.extras[i], "scopes":x.scopes
        }))
    }
    fn meta_digest(&self) -> Result<[u8; 32]> {
        fingerprint(&(self.work, self.protected, self.meeting))
    }
    pub fn load(&mut self, path: PathBuf) -> Result<()> {
        self.vault.path = Some(path.clone());
        silent(|| self.load_inner(path))
    }
    pub fn restore_saved(&mut self) -> Result<()> {
        if !self.vault.restore_pending || self.slots.iter().any(Option::is_some) {
            return Err("当前状态无法恢复旧连接。".into());
        }
        let path = self.vault.path.clone().ok_or(FAILURE)?;
        if !path.is_file() {
            return Err("缺少完整的保存记录，请重新连接。".into());
        }
        if let Err(e) = self.load_inner(path) {
            self.incident(None, "手动恢复", &e);
            return Err(e);
        }
        Ok(())
    }
    fn load_inner(&mut self, path: PathBuf) -> Result<()> {
        if !path.try_exists().map_err(|_| FAILURE)? {
            return Ok(());
        }
        let commit = fs::read_to_string(&path).map_err(|_| FAILURE)?;
        // The marker selects exactly one representation. A missing or corrupt
        // bundle must never fall back to stale per-account entries.
        let mut bundled = None;
        let (meta, manifest_parts): (Manifest, usize) = if commit.starts_with(FORMAT) {
            let raw = entry(BUNDLE)?.get_secret().map_err(|_| FAILURE)?;
            let data: Bundle = serde_json::from_slice(&raw).map_err(|_| FAILURE)?;
            if data.accounts.len() != data.manifest.members.len()
                || data.manifest.versions.is_some()
            {
                return Err(FAILURE.into());
            }
            bundled = Some(data.accounts);
            (data.manifest, 0)
        } else {
            match read(MAX)? {
                Some((bytes, n)) => (serde_json::from_slice(&bytes).map_err(|_| FAILURE)?, n),
                None => (
                    Manifest {
                        versions: None,
                        commit: commit.clone(),
                        members: vec![0, 1],
                        work: None,
                        protected: false,
                        meeting: 0,
                    },
                    0,
                ),
            }
        };
        if commit.is_empty()
            || commit != meta.commit
            || meta.members.len() > MAX
            || meta
                .versions
                .as_ref()
                .is_some_and(|v| v.len() != meta.members.len() || v.iter().any(String::is_empty))
            || meta
                .work
                .is_some_and(|k| k >= MAX || !meta.members.contains(&k))
        {
            return Err(FAILURE.into());
        }
        let mut loaded = Bridge {
            work: meta.work,
            protected: meta.protected,
            meeting: meta.meeting,
            ..Default::default()
        };
        let mut snapshot = Snapshot {
            commit: commit.clone(),
            meta: loaded.meta_digest()?,
            manifest_parts,
            ..Default::default()
        };
        for (pos, i) in meta.members.into_iter().enumerate() {
            if i >= MAX || snapshot.slots[i].is_some() {
                return Err(FAILURE.into());
            }
            let version = meta.versions.as_ref().map_or(&commit, |v| &v[pos]);
            let (bytes, n) = if let Some(rows) = &mut bundled {
                (
                    serde_json::to_vec(&rows.remove(&i).ok_or(FAILURE)?).map_err(|_| FAILURE)?,
                    0,
                )
            } else {
                read(i)?.ok_or(FAILURE)?
            };
            let s: Saved = serde_json::from_slice(&bytes).map_err(|_| FAILURE)?;
            if s.index != i
                || &s.commit != version
                || !s.rule.valid()
                || !(-1..=3650).contains(&s.trust.days)
                || s.rule.target.is_some_and(|j| j >= MAX || j == i)
                || s.rule.also >= (1 << MAX)
                || s.rule.also & (1 << i) != 0
                || s.paused && s.rule.enabled
            {
                return Err(FAILURE.into());
            }
            // Compare against what was stored, before expiration and safety checks
            // can suspend a route or clear verification.
            let mut original: serde_json::Value =
                serde_json::from_slice(&bytes).map_err(|_| FAILURE)?;
            original.as_object_mut().ok_or(FAILURE)?.remove("commit");
            snapshot.slots[i] = Some(Record {
                version: s.commit,
                digest: fingerprint(&original)?,
                parts: n,
            });
            loaded.bind(i, s.user)?;
            let x = loaded.slots[i].as_mut().unwrap();
            x.confirmed = true;
            x.verified = s.verified && s.trust.days != -1;
            x.trust = s.trust;
            x.calendar = s.calendar;
            x.scopes = s.scopes;
            loaded.extras[i] = s.prefs;
            let r = &mut loaded.routes[i];
            r.groups = s
                .groups
                .unwrap_or_else(|| s.room.into_iter().map(|id| (id, s.room_external)).collect());
            if r.groups.len() > 20
                || r.groups
                    .keys()
                    .any(|id| !id.starts_with("oc_") || id.len() > 128 || id.len() < 4)
            {
                return Err(FAILURE.into());
            }
            if s.filters
                .iter()
                .any(|(id, f)| !r.groups.contains_key(id) || !f.valid())
            {
                return Err(FAILURE.into());
            }
            r.filters = s.filters;
            r.alias = s.alias;
            r.set(s.rule, Utc::now().timestamp_millis());
            if s.rule.external && !r.groups.values().any(|outside| *outside) {
                r.pause();
                r.stats.warning = true;
                r.stats.message = "旧版外部群规则已关闭，请重新测试并确认外部范围。".into();
                r.mark();
            } else if s.paused {
                r.paused = true;
                r.stats.message = "已暂停，恢复后仅检查新消息".into()
            }
        }
        // A route cannot carry approval to a missing slot that may later be reused.
        for (i, route) in loaded.routes.iter().enumerate() {
            if (route.rule.enabled || route.paused)
                && (0..MAX).any(|j| work::allowed(i, route.rule, j) && loaded.slots[j].is_none())
            {
                return Err(FAILURE.into());
            }
        }
        loaded.expire();
        for i in 0..MAX {
            if loaded.selected(i) && loaded.validate(i, loaded.routes[i].rule).is_err() {
                loaded.routes[i].suspend()
            }
        }
        loaded.vault.path = Some(path);
        loaded.vault.enabled = true;
        loaded.vault.snapshot = Some(snapshot);
        loaded.incidents = std::mem::take(&mut self.incidents);
        *self = loaded;
        Ok(())
    }
    fn invalidate(&self) -> Result<()> {
        match fs::remove_file(self.vault.path.as_ref().ok_or(FAILURE)?) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(FAILURE.into()),
        }
    }
    fn write_pair(&mut self) -> Result<()> {
        self.write_storage(cfg!(all(target_os = "macos", not(test))))
    }
    pub(crate) fn write_storage(&mut self, compact: bool) -> Result<()> {
        let path = self.vault.path.as_ref().ok_or(FAILURE)?;
        let previous = self.vault.snapshot.as_ref();
        if let Some(old) = previous {
            if fs::read_to_string(path).map_err(|_| FAILURE)? != old.commit {
                return Err(FAILURE.into());
            }
        }
        let mut next = Snapshot {
            commit: feishu::uuid(),
            meta: self.meta_digest()?,
            ..Default::default()
        };
        let mut changes = Vec::new();
        let mut members = Vec::new();
        let mut versions = Vec::new();
        for i in 0..MAX {
            let old = previous.and_then(|p| p.slots[i].as_ref());
            let Some(mut data) = self.stored_slot(i) else {
                if previous.is_none() || old.is_some() {
                    changes.push((i, None));
                }
                continue;
            };
            let digest = fingerprint(&data)?;
            let record = if let Some(same) = old.filter(|r| r.digest == digest) {
                same.clone()
            } else {
                let version = if previous.is_none() {
                    next.commit.clone()
                } else {
                    feishu::uuid()
                };
                data["commit"] = version.clone().into();
                let bytes = serde_json::to_vec(&data).map_err(|_| FAILURE)?;
                changes.push((i, Some(bytes)));
                Record {
                    version,
                    digest,
                    parts: 0,
                }
            };
            members.push(i);
            versions.push(record.version.clone());
            next.slots[i] = Some(record);
        }
        if changes.is_empty() && previous.is_some_and(|p| p.meta == next.meta) {
            return Ok(());
        }
        if compact {
            next.commit.insert_str(0, FORMAT);
            let mut accounts = std::collections::BTreeMap::new();
            for &i in &members {
                let mut data = self.stored_slot(i).ok_or(FAILURE)?;
                data["commit"] = next.commit.clone().into();
                accounts.insert(i, data);
                let record = next.slots[i].as_mut().ok_or(FAILURE)?;
                record.version.clone_from(&next.commit);
                record.parts = 0;
            }
            let manifest = Manifest {
                members,
                versions: None,
                work: self.work,
                protected: self.protected,
                meeting: self.meeting,
                commit: next.commit.clone(),
            };
            let bytes = serde_json::to_vec(&Bundle { manifest, accounts }).map_err(|_| FAILURE)?;
            fs::create_dir_all(path.parent().ok_or(FAILURE)?).map_err(|_| FAILURE)?;
            self.invalidate()?;
            entry(BUNDLE)?.set_secret(&bytes).map_err(|_| FAILURE)?;
            // On first save or retry, retire old records before activating the
            // bundle. A partial failure leaves no marker to restart old routes.
            match previous {
                Some(old) if !old.commit.starts_with(FORMAT) => {
                    for (i, record) in old.slots.iter().enumerate() {
                        if let Some(r) = record {
                            write(i, None, Some(r.parts))?;
                        }
                    }
                    write(MAX, None, Some(old.manifest_parts))?;
                }
                None => {
                    for i in 0..BUNDLE {
                        clear(i)?;
                    }
                }
                _ => (),
            }
            fs::write(path, &next.commit).map_err(|_| FAILURE)?;
            self.vault.snapshot = Some(next);
            return Ok(());
        }
        let meta = Manifest {
            members,
            versions: Some(versions),
            work: self.work,
            protected: self.protected,
            meeting: self.meeting,
            commit: next.commit.clone(),
        };
        let bytes = serde_json::to_vec(&meta).map_err(|_| FAILURE)?;
        fs::create_dir_all(path.parent().ok_or(FAILURE)?).map_err(|_| FAILURE)?;
        self.invalidate()?;
        for (i, value) in changes {
            let known = previous.map(|p| p.slots[i].as_ref().map_or(0, |r| r.parts));
            let n = write(i, value.as_deref(), known)?;
            if let Some(record) = &mut next.slots[i] {
                record.parts = n;
            }
        }
        next.manifest_parts = write(MAX, Some(&bytes), previous.map(|p| p.manifest_parts))?;
        fs::write(path, &next.commit).map_err(|_| FAILURE)?;
        self.vault.snapshot = Some(next);
        Ok(())
    }
    pub fn save(&mut self) -> Result<()> {
        let result = silent(|| self.write_pair());
        self.finish_save(result)
    }
    pub fn save_manual(&mut self) -> Result<()> {
        let result = self.write_pair();
        self.finish_save(result)
    }
    fn finish_save(&mut self, result: Result<()>) -> Result<()> {
        if let Err(e) = result {
            self.incident(None, "保存本机连接", &e);
            self.vault.retryable = true;
            self.vault.snapshot = None;
            self.vault.enabled = false;
            for r in &mut self.routes {
                r.pause()
            }
            self.vault.error = format!("保存失败，已停止转发。{e}请到「本机设置」重试保存。");
            return Err(self.vault.error.clone());
        }
        self.vault.enabled = true;
        self.vault.retryable = false;
        self.vault.restore_pending = false;
        self.vault.error.clear();
        Ok(())
    }
    pub fn forget(&mut self) -> Result<()> {
        self.invalidate()?;
        self.vault.snapshot = None;
        self.vault.retryable = false;
        self.vault.enabled = false;
        self.vault.restore_pending = false;
        let mut failed = false;
        for i in (0..ENTRIES).rev() {
            if clear(i).is_err() {
                failed = true;
                break;
            }
        }
        if failed {
            self.vault.error = "自动恢复已关闭，但系统中可能仍有凭据，请重试清除。".into();
            return Err(self.vault.error.clone());
        }
        self.vault.error.clear();
        Ok(())
    }
}
