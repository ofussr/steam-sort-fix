#![cfg(target_os = "linux")]
// Separate integration-test process so the simulated client cannot interfere with
// concurrent tests in library.rs when cargo runs its executables sequentially.
#[test]
fn steam_and_helper_block_writes() {
    use std::{fs, process::Command};
    let dir = tempfile::tempdir().unwrap();
    assert!(
        Command::new("python3")
            .arg("tests/fixtures.py")
            .arg(dir.path())
            .args(["39", "16"])
            .status()
            .unwrap()
            .success()
    );
    let s = steam_sort_fix::scan(dir.path(), "101").unwrap();
    let original = fs::read_to_string("/proc/self/comm").unwrap();
    for name in ["steam", "steamwebhelper"] {
        fs::write("/proc/self/comm", name).unwrap();
        let result = s.prepare(&[1].into(), &Default::default());
        fs::write("/proc/self/comm", original.trim()).unwrap();
        assert!(result.err().unwrap().to_string().contains("Close Steam"));
    }
}
