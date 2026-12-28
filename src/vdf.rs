//! Read only the fields used by the v3 sorter. All offsets are relative to
//! bounded slices, including record bodies and the shard's string table.
use anyhow::{Context, Result, bail, ensure};
use std::collections::{HashMap, HashSet};

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (head, tail) = self.0.split_at_checked(n).context("Truncated appinfo")?;
        self.0 = tail;
        Ok(head)
    }
    fn number(&mut self) -> Result<usize> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into()?) as usize)
    }
    fn string(&mut self) -> Result<&'a [u8]> {
        let len = self.0.iter().position(|&c| c == 0).context("Missing NUL")?;
        Ok(&self.take(len + 1)?[..len])
    }
    fn keys(&mut self, count: usize) -> Result<Vec<&'a [u8]>> {
        ensure!(count <= self.0.len(), "Invalid key count");
        (0..count).map(|_| self.string()).collect()
    }
    fn object(
        &mut self,
        keys: Option<&[&[u8]]>,
        depth: u8,
        section: Section,
        out: &mut Info,
    ) -> Result<()> {
        ensure!(depth < 100, "Excessive KeyValues nesting");
        loop {
            let t = self.take(1)?[0];
            if matches!(t, 8 | 11) {
                return Ok(());
            }
            let key = match keys {
                None => self.string()?,
                Some(table) => *table.get(self.number()?).context("Invalid key index")?,
            };
            match t {
                0 => {
                    let next = match section {
                        Section::Root if key.eq_ignore_ascii_case(b"appinfo") => Section::App,
                        Section::Root | Section::App if key.eq_ignore_ascii_case(b"common") => {
                            Section::Common
                        }
                        _ => Section::Other,
                    };
                    self.object(keys, depth + 1, next, out)?;
                }
                1 => {
                    let value = self.string()?;
                    if matches!(section, Section::Common) {
                        if key.eq_ignore_ascii_case(b"name") {
                            out.name = std::str::from_utf8(value)?.into()
                        }
                        if key.eq_ignore_ascii_case(b"type") {
                            out.kind = std::str::from_utf8(value)?.to_ascii_lowercase()
                        }
                    }
                }
                2 | 3 | 4 | 6 => {
                    self.take(4)?;
                }
                7 | 10 => {
                    self.take(8)?;
                }
                _ => bail!("Unsupported KeyValues type {t}"),
            }
        }
    }
}
enum Section {
    Root,
    App,
    Common,
    Other,
}
#[derive(Default, Debug)]
pub struct Info {
    pub name: String,
    pub kind: String,
}
fn record(body: &[u8], keys: Option<&[&[u8]]>) -> Result<Info> {
    let mut info = Info::default();
    Reader(body).object(keys, 0, Section::Root, &mut info)?;
    Ok(info)
}
pub fn parse(bytes: &[u8], wanted: &HashSet<u32>, out: &mut HashMap<u32, Info>) -> Result<()> {
    let mut r = Reader(bytes);
    let magic = r.number()?;
    ensure!(magic >> 8 == 0x075644, "Invalid appinfo magic");
    let version = magic & 255;
    r.take(4)?;
    if version == 42 {
        r.take(8)?;
        let count = r.number()?;
        let index_size = r.number()?;
        let nstrings = r.number()?;
        let table_size = r.number()?;
        let data_size = r.number()?;
        r.take(8)?;
        let mut index = Reader(r.take(index_size)?);
        let keys = Reader(r.take(table_size)?).keys(nstrings)?;
        let data = r.take(data_size)?;
        for _ in 0..count {
            let id = index.number()? as u32;
            let offset = index.number()?;
            let size = index.number()?;
            let summary = index.number()?;
            index.take(summary)?;
            if wanted.contains(&id) {
                ensure!(
                    size >= 20 && offset + size <= data.len(),
                    "Invalid shard record"
                );
                out.insert(id, record(&data[offset + 20..offset + size], Some(&keys))?);
            }
        }
        return Ok(());
    }
    ensure!(
        (39..=41).contains(&version),
        "Unsupported appinfo version {version}"
    );
    let keys = if version == 41 {
        let pos = usize::try_from(u64::from_le_bytes(r.take(8)?.try_into()?))?;
        ensure!((16..=bytes.len()).contains(&pos), "Invalid table position");
        let mut table = Reader(&bytes[pos..]);
        let count = table.number()?;
        r = Reader(&bytes[16..pos]);
        Some(table.keys(count)?)
    } else {
        None
    };
    loop {
        let id = r.number()? as u32;
        if id == 0 {
            return Ok(());
        }
        let size = r.number()?;
        let mut body = Reader(r.take(size)?);
        body.take(if version == 39 { 40 } else { 60 })?;
        if wanted.contains(&id) {
            out.insert(id, record(body.0, keys.as_deref())?);
        }
    }
}
