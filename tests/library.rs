use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};
use steam_sort_fix::{FILES, platform, restore, scan, strip};
use tempfile::{TempDir, tempdir};

fn fixture(version: u8, count: usize) -> (TempDir, Option<Value>) {
    let dir = tempdir().unwrap();
    let mut cmd = Command::new(if cfg!(windows) { "python" } else { "python3" });
    cmd.arg("tests/fixtures.py")
        .arg(dir.path())
        .arg(version.to_string())
        .arg(count.to_string());
    if count == 16
        && let Some(path) = std::env::var_os("V3_REFERENCE")
    {
        cmd.arg(path);
    }
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result =
        (!output.stdout.is_empty()).then(|| serde_json::from_slice(&output.stdout).unwrap());
    (dir, result)
}
fn snapshot(p: &Path) -> [Vec<u8>; 3] {
    FILES.map(|n| fs::read(p.join(n)).unwrap())
}

#[test]
fn articles() {
    for word in
        "A An The Der Die Das Den Dem Des Ein Eine Einen Einem Eines Einer".split_whitespace()
    {
        assert_eq!(
            strip(&format!("{}  \tThe End ", word.to_uppercase())),
            Some(("The End ", matches!(word, "Die" | "Den" | "An")))
        );
    }
    for s in ["The", "Die   ", " An Game", "Other", "Theory", ""] {
        assert!(strip(s).is_none())
    }
}
#[test]
fn formats_and_parity() {
    for version in 39..=42 {
        let (dir, reference) = fixture(version, 16);
        let s = scan(dir.path(), "101").unwrap();
        assert_eq!(s.counts, [10, 2, 1, 1, 1]);
        assert_eq!(s.rows().len(), 13);
        assert_eq!(s.rows().iter().filter(|r| r.ambiguous).count(), 4);
        let actual: Vec<_> = s
            .rows()
            .iter()
            .filter(|r| !r.custom)
            .map(|r| json!([r.id.to_string(), r.name, r.sort]))
            .collect();
        if let Some(reference) = reference {
            assert_eq!(json!([actual, s.counts, 1]), reference)
        }
    }
}
#[test]
fn apply_verify_restore() {
    let (dir, _) = fixture(42, 16);
    let root = dir.path();
    let cloud = root.join("userdata/101/config/cloudstorage");
    let other = root.join("userdata/202/config/cloudstorage");
    let orig = snapshot(&cloud);
    assert_eq!(platform::accounts(root).unwrap(), ["101", "202"]);
    assert!(scan(root, "../101").is_err());
    let s = scan(root, "101").unwrap();
    assert!(s.prepare(&[2].into(), &Default::default()).is_err());
    assert!(s.prepare(&[3].into(), &[3].into()).is_err());
    let prep = s.prepare(&[1, 2, 4].into(), &[2].into()).unwrap();
    assert_eq!(snapshot(prep.backup()), orig);
    let backup = prep.commit().unwrap();
    let updated = snapshot(&cloud);
    let [data, pending, ns] = updated
        .clone()
        .map(|v| serde_json::from_slice::<Value>(&v).unwrap());
    assert_eq!(data[0][1]["extra"], true);
    let nested: Value = serde_json::from_str(data[0][1]["value"].as_str().unwrap()).unwrap();
    assert_eq!(
        nested,
        json!({"collections":["abc"],"other":7,"sa":"Long Road"})
    );
    assert_eq!(pending, json!(["1", "4", "2"]));
    assert_eq!(ns, json!([["3", "11"], ["4", "32"]]));
    assert_eq!(data[0][1]["version"], "11");
    assert!(data[0][1]["timestamp"].as_u64().unwrap() > 0);
    assert_eq!(snapshot(&other), orig);
    let again = scan(root, "101").unwrap();
    assert_eq!(again.rows().iter().filter(|r| r.custom).count(), 4);
    assert!(again.prepare(&[1].into(), &Default::default()).is_err());
    assert!(restore(root, "202", &backup).is_err());
    let undo = restore(root, "101", &backup).unwrap().commit().unwrap();
    assert_eq!(snapshot(&undo), updated);
    assert_eq!(snapshot(&cloud), orig);
}
#[test]
fn stale_and_invalid() {
    let (dir, _) = fixture(41, 16);
    let root = dir.path();
    let file = root.join("userdata/101/config/cloudstorage").join(FILES[1]);
    let s = scan(root, "101").unwrap();
    let stage = || s.prepare(&[1].into(), &Default::default());
    let prep = stage().unwrap();
    fs::write(&file, "[5]").unwrap();
    let error = prep.commit().unwrap_err();
    assert!(error.to_string().contains("Files changed"), "{error}");
    assert!(stage().is_err());
    assert!(scan(root, "101").is_err());
    fs::remove_file(&file).unwrap();
    assert!(scan(root, "101").is_err());
    fs::write(file, "[]").unwrap();
    let path = root.join("appcache/appinfo.vdf");
    for v in [
        vec![],
        vec![43, 68, 86, 7, 0, 0, 0, 0],
        vec![
            41, 68, 86, 7, 0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255,
        ],
    ] {
        fs::write(&path, v).unwrap();
        assert!(scan(root, "101").is_err());
    }
}
#[test]
fn large_cache() {
    let (dir, _) = fixture(42, 20000);
    let s = scan(dir.path(), "101").unwrap();
    assert_eq!(s.found, 20000);
    assert_eq!(s.rows().len(), 19997);
}
