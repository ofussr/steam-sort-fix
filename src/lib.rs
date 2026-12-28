pub mod platform;
mod storage;
mod vdf;
use anyhow::{Context, Result, ensure};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};
pub use storage::{FILES, Prepared, restore};
pub const TYPES: [&str; 5] = ["game", "demo", "application", "music", "tool"];
pub const ARTICLES: [&str; 15] = [
    "a", "an", "the", "der", "die", "das", "den", "dem", "des", "ein", "eine", "einen", "einem",
    "eines", "einer",
];
pub fn strip(name: &str) -> Option<(&str, bool)> {
    let (word, rest) = name.split_once(char::is_whitespace)?;
    let word = word.to_lowercase();
    let rest = rest.trim_start();
    if !ARTICLES.contains(&word.as_str()) || rest.is_empty() {
        return None;
    }
    Some((rest, matches!(word.as_str(), "an" | "die" | "den")))
}
#[derive(Debug)]
pub struct Row {
    pub id: u32,
    pub name: String,
    pub kind: String,
    pub sort: String,
    pub ambiguous: bool,
    pub custom: bool,
}
pub struct Scan {
    pub cached: usize,
    pub found: usize,
    pub counts: [usize; 5],
    rows: Vec<Row>,
    root: PathBuf,
    original: storage::Snapshot,
}
impl Scan {
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    pub fn prepare(&self, selected: &HashSet<u32>, confirmed: &HashSet<u32>) -> Result<Prepared> {
        let changes: Vec<_> = self
            .rows
            .iter()
            .filter(|r| selected.contains(&r.id))
            .collect();
        ensure!(
            !changes.is_empty() && changes.len() == selected.len(),
            "Invalid or empty selection"
        );
        for row in &changes {
            ensure!(
                !row.custom && (!row.ambiguous || confirmed.contains(&row.id)),
                "Unconfirmed or protected AppID {}",
                row.id
            );
        }
        storage::prepare(&self.root, &self.original, &changes)
    }
}
pub fn scan(steam: &Path, account: &str) -> Result<Scan> {
    let root = account_root(steam, account)?;
    let cache = steam.join("appcache");
    let mut wanted = HashSet::new();
    for e in fs::read_dir(cache.join("librarycache")).context("librarycache")? {
        let e = e?;
        let name = e.file_name();
        let name = name.to_string_lossy();
        let id = if e.path().is_dir() {
            Some(name.as_ref())
        } else {
            name.split_once('_').map(|(a, _)| a)
        };
        if let Some(id) = id
            .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|s| s.parse::<u32>().ok())
        {
            wanted.insert(id);
        }
    }
    ensure!(!wanted.is_empty(), "Empty library cache");
    let mut paths = vec![];
    if cache.join("appinfo").is_dir() {
        for e in fs::read_dir(cache.join("appinfo"))? {
            let e = e?;
            let n = e.file_name();
            let n = n.to_string_lossy();
            if n.starts_with("appinfo_") && n.ends_with(".vdf") {
                paths.push(e.path())
            }
        }
    }
    paths.sort();
    if paths.is_empty() {
        paths.push(cache.join("appinfo.vdf"))
    }
    let mut apps = HashMap::new();
    for path in paths {
        fs::read(&path)
            .map_err(anyhow::Error::from)
            .and_then(|bytes| vdf::parse(&bytes, &wanted, &mut apps))
            .with_context(|| path.display().to_string())?;
    }
    ensure!(!apps.is_empty(), "No matching appinfo records");
    let original = storage::read(&root)?;
    let cloud = storage::Cloud::parse(&original)?;
    let mut result = Scan {
        cached: wanted.len(),
        found: apps.len(),
        counts: [0; 5],
        rows: vec![],
        root,
        original,
    };
    for (id, app) in apps {
        let Some(i) = TYPES.iter().position(|&t| t == app.kind) else {
            continue;
        };
        result.counts[i] += 1;
        if let Some((sort, ambiguous)) = strip(&app.name) {
            let custom = cloud.custom(id)?;
            result.rows.push(Row {
                id,
                kind: app.kind,
                sort: custom.clone().unwrap_or_else(|| sort.into()),
                name: app.name,
                ambiguous,
                custom: custom.is_some(),
            });
        }
    }
    result
        .rows
        .sort_by_cached_key(|r| (r.name.to_lowercase(), r.id));
    Ok(result)
}

fn account_root(steam: &Path, account: &str) -> Result<PathBuf> {
    ensure!(
        platform::accounts(steam)?.iter().any(|s| s == account),
        "Unknown account"
    );
    let root = steam
        .join("userdata")
        .join(account)
        .join("config")
        .join("cloudstorage")
        .canonicalize()
        .context("cloudstorage")?;
    ensure!(
        root.starts_with(steam.join("userdata").join(account).canonicalize()?),
        "Unexpected account directory"
    );
    Ok(root)
}
