use anyhow::{Context, Result, bail, ensure};
use std::{collections::HashSet, io, path::Path};
use steam_sort_fix::{restore, scan};

pub fn run() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    #[cfg(feature = "gui")]
    if args.is_empty() || args == ["--demo"] {
        return crate::gui::run(!args.is_empty());
    }
    if args == ["--version"] {
        println!("steam-sort-fix {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let usage = "steam-sort-fix scan ROOT ACCOUNT | apply ROOT ACCOUNT [--confirm=ID] [--exclude=ID] | restore ROOT ACCOUNT BACKUP";
    if args.first().is_some_and(|s| s == "--help") {
        println!("{usage}");
        return Ok(());
    }
    ensure!(args.len() >= 3, "{usage}");
    let path = Path::new(&args[1]);
    let prepared = match args[0].as_str() {
        "restore" if args.len() == 4 => restore(path, &args[2], Path::new(&args[3]))?,
        "scan" | "apply" => {
            let mut confirmed = HashSet::new();
            let mut excluded = HashSet::new();
            for arg in &args[3..] {
                let (k, v) = arg.split_once('=').context(usage)?;
                match k {
                    "--confirm" => confirmed.insert(v.parse::<u32>()?),
                    "--exclude" => excluded.insert(v.parse::<u32>()?),
                    _ => bail!("{usage}"),
                };
            }
            let data = scan(path, &args[2])?;
            println!(
                "Cached: {}  Matched: {}  Games/demos/apps/music/tools: {:?}",
                data.cached, data.found, data.counts
            );
            println!("Cache may omit titles or include old entries.");
            let mut selected = HashSet::new();
            for r in data.rows() {
                let state = if r.custom {
                    "custom"
                } else if excluded.contains(&r.id) {
                    "excluded"
                } else if r.ambiguous && !confirmed.contains(&r.id) {
                    "review"
                } else {
                    selected.insert(r.id);
                    "selected"
                };
                println!("{}\t{}\t{}\t{}\t{}", r.id, r.kind, r.name, r.sort, state);
            }
            if args[0] == "scan" || selected.is_empty() {
                return Ok(());
            }
            data.prepare(&selected, &confirmed)?
        }
        _ => bail!("{usage}"),
    };
    println!(
        "Backup: {}\nType APPLY to proceed with {} for account {}.",
        prepared.backup().display(),
        args[0],
        args[2]
    );
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    if input.trim() == "APPLY" {
        prepared.commit()?;
        println!("Verified.")
    } else {
        println!("Cancelled.")
    }
    Ok(())
}
