use crate::{Row, platform};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value as V, json};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub const FILES: [&str; 3] = [
    "cloud-storage-namespace-3.json",
    "cloud-storage-namespace-3.modified.json",
    "cloud-storage-namespaces.json",
];
pub(crate) type Snapshot = [Vec<u8>; 3];
pub(crate) fn read(root: &Path) -> Result<Snapshot> {
    let mut buffers = Snapshot::default();
    for (name, buf) in FILES.iter().zip(&mut buffers) {
        let path = root.join(name);
        ensure!(
            path.symlink_metadata()
                .with_context(|| path.display().to_string())?
                .is_file(),
            "Invalid file {name}"
        );
        *buf = fs::read(path)?;
    }
    Ok(buffers)
}
fn number(v: &V) -> Result<u64> {
    if let Some(s) = v.as_str() {
        Ok(s.parse()?)
    } else {
        v.as_u64().context("Expected unsigned version")
    }
}
pub(crate) struct Cloud {
    data: Vec<V>,
    pending: Vec<V>,
    namespaces: Vec<V>,
    ns: usize,
    version: u64,
    index: HashMap<String, usize>,
}
impl Cloud {
    pub fn parse(snap: &Snapshot) -> Result<Self> {
        let decode = |raw: &Vec<u8>| {
            serde_json::from_slice::<Vec<V>>(raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw))
        };
        let data = decode(&snap[0])?;
        let pending = decode(&snap[1])?;
        let namespaces = decode(&snap[2])?;
        ensure!(pending.iter().all(V::is_string), "Invalid pending keys");
        let mut ns = None;
        for (i, row) in namespaces.iter().enumerate() {
            ensure!(
                row.as_array().is_some_and(|a| a.len() >= 2),
                "Invalid namespace row"
            );
            if row[0] == "3" || row[0] == 3 {
                ensure!(ns.replace(i).is_none(), "Duplicate namespace 3")
            }
        }
        let ns = ns.context("Missing namespace 3")?;
        let mut version = number(&namespaces[ns][1])?;
        let mut index = HashMap::new();
        for (i, row) in data.iter().enumerate() {
            ensure!(
                row.as_array().is_some_and(|a| a.len() == 2),
                "Invalid entry"
            );
            let key = row[0].as_str().context("Invalid key")?;
            ensure!(
                index.insert(key.to_owned(), i).is_none(),
                "Duplicate key {key}"
            );
            ensure!(
                row[1]["value"].is_string() && (!row[1].get("key").is_some_and(|k| k != key)),
                "Invalid entry {key}"
            );
            version = version.max(number(&row[1]["version"])?);
        }
        Ok(Self {
            data,
            pending,
            namespaces,
            ns,
            version,
            index,
        })
    }
    fn value(&self, i: usize) -> Result<V> {
        let obj: V =
            serde_json::from_str(self.data[i][1]["value"].as_str().context("Missing value")?)?;
        ensure!(obj.is_object(), "Invalid cloud value");
        Ok(obj)
    }
    pub fn custom(&self, id: u32) -> Result<Option<String>> {
        let Some(&i) = self.index.get(&id.to_string()) else {
            return Ok(None);
        };
        let obj = self.value(i)?;
        match &obj["sa"] {
            V::Null => Ok(None),
            V::String(s) => Ok((!s.is_empty()).then(|| s.clone())),
            _ => bail!("Invalid sa for {id}"),
        }
    }
    fn update(mut self, rows: &[&Row]) -> Result<Snapshot> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
        let mut keys: std::collections::HashSet<String> = self
            .pending
            .iter()
            .filter_map(V::as_str)
            .map(String::from)
            .collect();
        for row in rows {
            let key = row.id.to_string();
            ensure!(self.custom(row.id)?.is_none(), "Protected AppID {key}");
            self.version = self.version.checked_add(1).context("Version overflow")?;
            let i = if let Some(&i) = self.index.get(&key) {
                i
            } else {
                self.data.push(json!([key,{"key":key,"value":"{}"}]));
                self.data.len() - 1
            };
            let mut value = self.value(i)?;
            value["sa"] = json!(row.sort);
            let entry = &mut self.data[i][1];
            entry["value"] = json!(serde_json::to_string(&value)?);
            entry["timestamp"] = json!(now);
            entry["version"] = json!(self.version.to_string());
            if keys.insert(key.clone()) {
                self.pending.push(json!(key))
            }
        }
        self.namespaces[self.ns][1] = json!(self.version.to_string());
        Ok([
            serde_json::to_vec(&self.data)?,
            serde_json::to_vec(&self.pending)?,
            serde_json::to_vec(&self.namespaces)?,
        ])
    }
}
pub struct Prepared {
    root: PathBuf,
    before: Snapshot,
    after: Snapshot,
    backup: PathBuf,
}
pub(crate) fn prepare(root: &Path, before: &Snapshot, rows: &[&Row]) -> Result<Prepared> {
    let after = Cloud::parse(before)?.update(rows)?;
    stage(root, before, after)
}
fn stage(root: &Path, before: &Snapshot, after: Snapshot) -> Result<Prepared> {
    platform::closed()?;
    ensure!(&read(root)? == before, "Files changed. Scan again.");
    Cloud::parse(&after)?;
    let backup = root.parent().context("Missing parent")?.join(format!(
        "sort-backup-{}",
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
    ));
    #[cfg(windows)]
    fs::create_dir(&backup)?;
    #[cfg(unix)]
    use std::os::unix::fs::DirBuilderExt;
    #[cfg(unix)]
    fs::DirBuilder::new().mode(0o700).create(&backup)?;
    for (name, raw) in FILES.iter().zip(before) {
        let mut f = fs::File::create_new(backup.join(name))?;
        f.write_all(raw)?;
        f.sync_all()?;
    }
    #[cfg(unix)]
    fs::File::open(&backup)?.sync_all()?;
    #[cfg(unix)]
    fs::File::open(backup.parent().unwrap())?.sync_all()?;
    ensure!(&read(&backup)? == before, "Backup verification failed");
    Ok(Prepared {
        root: root.into(),
        before: before.clone(),
        after,
        backup,
    })
}
pub fn restore(steam: &Path, account: &str, backup: &Path) -> Result<Prepared> {
    let root = crate::account_root(steam, account)?;
    let backup = backup.canonicalize()?;
    ensure!(
        backup.parent() == root.parent()
            && backup
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("sort-backup-")),
        "Wrong backup directory"
    );
    stage(&root, &read(&root)?, read(&backup)?)
}
fn atomic(path: &Path, raw: &[u8]) -> Result<()> {
    let parent = path.parent().context("Missing parent")?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(raw)?;
    tmp.as_file()
        .set_permissions(path.metadata()?.permissions())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    #[cfg(unix)]
    fs::File::open(parent)?.sync_all()?;
    ensure!(fs::read(path)? == raw, "Write verification failed");
    Ok(())
}
impl Prepared {
    pub fn backup(&self) -> &Path {
        &self.backup
    }
    pub fn commit(self) -> Result<PathBuf> {
        self.run(atomic)
    }
    fn run(self, write: impl Fn(&Path, &[u8]) -> Result<()>) -> Result<PathBuf> {
        // Serialize writers for this account without adding files to Steam.
        let _guard = platform::writer_guard(&self.root)?;
        platform::closed()?;
        ensure!(read(&self.backup)? == self.before, "Backup changed");
        ensure!(
            read(&self.root)? == self.before,
            "Files changed. Scan again."
        );
        for (i, name) in FILES.iter().enumerate() {
            if let Err(error) = write(&self.root.join(name), &self.after[i]) {
                let mut failures = vec![];
                for j in (0..=i).rev() {
                    let path = self.root.join(FILES[j]);
                    if fs::read(&path).ok().as_ref() != Some(&self.before[j])
                        && let Err(e) = atomic(&path, &self.before[j])
                    {
                        failures.push(format!("{}: {e}", path.display()))
                    }
                }
                if !failures.is_empty() {
                    bail!(
                        "{error}; ROLLBACK FAILED: {failures:?}. Backup: {}",
                        self.backup.display()
                    )
                }
                bail!("{error}; rolled back. Backup: {}", self.backup.display())
            }
        }
        Ok(self.backup)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rollback_after_second_replace() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("cloudstorage");
        fs::create_dir(&root).unwrap();
        for file in FILES {
            fs::write(root.join(file), "[]").unwrap()
        }
        let before = read(&root).unwrap();
        let after = [b"[ ]".to_vec(), b"[ ]".to_vec(), br#"[["3","1"]]"#.to_vec()];
        let prep = stage(&root, &before, after).unwrap();
        let err = prep
            .run(|path, raw| {
                atomic(path, raw)?;
                ensure!(!path.ends_with(FILES[1]), "simulated I/O error");
                Ok(())
            })
            .unwrap_err();
        assert!(err.to_string().contains("rolled back"));
        assert_eq!(read(&root).unwrap(), before);
    }
}
