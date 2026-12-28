use anyhow::Result;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    collections::HashSet,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, mpsc},
    time::Duration,
};
use steam_sort_fix::{Prepared, Scan, TYPES, platform, scan};

slint::slint! { #[edition = "1.19"] export {App, Item} from "../ui/main.slint"; }

#[derive(Default)]
struct State {
    scan: Option<Arc<Scan>>,
    selected: HashSet<u32>,
    visible: Vec<usize>,
    prepared: Option<Prepared>,
}
fn lang(ui: &App, en: &str, ru: &str) -> SharedString {
    if ui.get_ru() { ru.into() } else { en.into() }
}
fn account(ui: &App) -> String {
    ui.get_accounts()
        .row_data(ui.get_account_index() as usize)
        .unwrap_or_default()
        .to_string()
}
fn reset(ui: &App, state: &mut State) {
    *state = State::default();
    ui.set_scanned(false);
    ui.set_stats("".into());
    ui.set_status("".into());
    ui.set_selected(0);
    ui.set_total(0);
    ui.set_rows(ModelRc::default());
}
fn discover(ui: &App, state: &mut State) {
    reset(ui, state);
    ui.set_accounts(ModelRc::default());
    match platform::accounts(Path::new(ui.get_folder().as_str())) {
        Ok(ids) => {
            let model = ids.into_iter().map(SharedString::from).collect::<Vec<_>>();
            ui.set_accounts(Rc::new(VecModel::from(model)).into());
            ui.set_account_index(0);
        }
        Err(e) => ui.set_status(
            format!(
                "{:#}: {e:#}",
                lang(ui, "Check Steam folder", "Проверьте папку Steam")
            )
            .into(),
        ),
    }
}
impl State {
    fn refresh(&mut self, ui: &App) {
        let Some(data) = self.scan.as_ref() else {
            return;
        };
        let rows = data.rows();
        let q = ui.get_query().to_lowercase();
        let category = ui.get_category();
        let hide_skipped = ui.get_hide_skipped();
        self.visible = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                (!hide_skipped || (!r.custom && (r.ambiguous || self.selected.contains(&r.id))))
                    && (category == 0 || TYPES.get(category as usize - 1) == Some(&r.kind.as_str()))
                    && (q.is_empty()
                        || r.name.to_lowercase().contains(&q)
                        || r.sort.to_lowercase().contains(&q)
                        || r.id.to_string().contains(&q))
            })
            .map(|(i, _)| i)
            .collect();
        let order = ui.get_order();
        match order.abs() {
            1 => self
                .visible
                .sort_by_key(|&i| self.selected.contains(&rows[i].id)),
            2 => self.visible.sort_by_key(|&i| rows[i].id),
            3 => self.visible.sort_by_key(|&i| &rows[i].kind),
            5 => self
                .visible
                .sort_by_cached_key(|&i| rows[i].sort.to_lowercase()),
            6 => self.visible.sort_by_key(|&i| {
                (
                    rows[i].custom,
                    rows[i].ambiguous,
                    self.selected.contains(&rows[i].id),
                )
            }),
            _ => {}
        }
        if order < 0 {
            self.visible.reverse()
        }
        let kinds = if ui.get_ru() {
            ["Игра", "Демо", "Программа", "Саундтрек", "Инструмент"]
        } else {
            ["Game", "Demo", "Application", "Soundtrack", "Tool"]
        };
        let items: Vec<_> = self
            .visible
            .iter()
            .map(|&i| {
                let r = &rows[i];
                Item {
                    id: r.id.to_string().into(),
                    kind: kinds[TYPES.iter().position(|&t| t == r.kind).unwrap()].into(),
                    original: r.name.as_str().into(),
                    proposed: r.sort.as_str().into(),
                    review: r.ambiguous,
                    locked: r.custom,
                    selected: self.selected.contains(&r.id),
                }
            })
            .collect();
        ui.set_rows(Rc::new(VecModel::from(items)).into());
        ui.set_selected(self.selected.len() as i32);
        let locked = rows.iter().filter(|r| r.custom).count();
        ui.set_total((rows.len() - locked) as i32);
        let names = if ui.get_ru() {
            ["Кэш", "Найдено", "В таблице", "Уже задано"]
        } else {
            ["Cached", "Matched", "Visible", "Custom"]
        };
        ui.set_stats(
            format!(
                "{}  {}     •     {}  {}     •     {}  {}     •     {}  {}",
                names[0],
                data.cached,
                names[1],
                data.found,
                names[2],
                self.visible.len(),
                names[3],
                locked
            )
            .into(),
        );
    }
    fn bulk(&mut self, ui: &App, select: bool) {
        if let Some(s) = &self.scan {
            for &i in &self.visible {
                let r = &s.rows()[i];
                if !select {
                    self.selected.remove(&r.id);
                } else if !r.ambiguous && !r.custom {
                    self.selected.insert(r.id);
                }
            }
            self.refresh(ui)
        }
    }
}
enum Event {
    Scanned(Scan),
    Prepared(Prepared),
    Written(PathBuf),
}
fn background(
    ui: &App,
    tx: mpsc::Sender<Result<Event>>,
    job: impl FnOnce() -> Result<Event> + Send + 'static,
) {
    ui.set_busy(true);
    ui.set_status(lang(ui, "Working…", "Обработка…"));
    std::thread::spawn(move || {
        let _ = tx.send(job());
    });
}
fn language_file() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from)?;
    #[cfg(unix)]
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("SteamSortFix").join("language.txt"))
}
fn save_language(ru: bool) -> Result<()> {
    let path = language_file().ok_or_else(|| anyhow::anyhow!("No config directory"))?;
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(path, if ru { "ru" } else { "en" })?;
    Ok(())
}
pub fn run(demo: bool) -> Result<()> {
    let ui = App::new()?;
    let closing = ui.as_weak();
    ui.window().on_close_requested(move || {
        if closing.upgrade().is_some_and(|u| u.get_busy()) {
            slint::CloseRequestResponse::KeepWindowShown
        } else {
            slint::CloseRequestResponse::HideWindow
        }
    });
    let state = Rc::new(RefCell::new(State::default()));
    let (tx, rx) = mpsc::channel();
    let timer = slint::Timer::default();
    ui.set_order(4);
    ui.set_demo(demo);
    let saved = language_file().and_then(|p| std::fs::read_to_string(p).ok());
    ui.set_ru(match saved.as_deref() {
        Some("ru") => true,
        Some("en") => false,
        _ => demo,
    });
    let startup = if demo {
        let exe = std::env::current_exe()?;
        // The demo must remain writable outside a signed macOS bundle.
        #[cfg(target_os = "macos")]
        let exe = exe
            .ancestors()
            .nth(3)
            .filter(|p| p.extension().is_some_and(|e| e == "app"))
            .unwrap_or(&exe);
        let sample = exe.with_file_name("SampleSteam");
        anyhow::ensure!(
            sample.is_dir() && !sample.is_symlink(),
            "Missing SampleSteam next to the program"
        );
        Some(sample)
    } else {
        platform::detect()
    };
    if let Some(path) = startup {
        ui.set_folder(path.to_string_lossy().as_ref().into());
        discover(&ui, &mut state.borrow_mut());
    }
    macro_rules! bind {
 ($on:ident,|$u:ident,$s:ident $(,$arg:ident)*|$body:block)=>{{
 let weak=ui.as_weak();let shared=state.clone();
 ui.$on(move |$($arg),*|{
 let Some(handle)=weak.upgrade() else{return};
 let $u=&handle;let $s=&mut *shared.borrow_mut();
 $body
 });
 }}
 }
    ui.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
    bind!(on_language, |u, s, ru| {
        u.set_ru(ru);
        s.refresh(u);
        if let Err(e) = save_language(ru) {
            u.set_status(
                format!(
                    "{} {e}",
                    lang(u, "Could not save language:", "Не удалось сохранить язык:")
                )
                .into(),
            );
        }
    });
    bind!(on_discover, |u, s| { discover(u, s) });
    bind!(on_clear, |u, s| { reset(u, s) });
    bind!(on_forget, |u, s| {
        reset(u, s);
        u.set_accounts(ModelRc::default())
    });
    bind!(on_filter, |u, s| { s.refresh(u) });
    bind!(on_sort, |u, s, n| {
        u.set_order(if u.get_order() == n { -n } else { n });
        s.refresh(u)
    });
    bind!(on_toggle, |u, s, i| {
        if let Some(scan) = &s.scan
            && let Some(&index) = s.visible.get(i as usize)
        {
            let row = &scan.rows()[index];
            if row.custom {
                return;
            }
            let checked = s.selected.insert(row.id);
            if !checked {
                s.selected.remove(&row.id);
            }
            if u.get_hide_skipped() && !checked && !row.ambiguous {
                s.refresh(u);
                return;
            }
            let model = u.get_rows();
            if let Some(mut item) = model.row_data(i as usize) {
                item.selected = checked;
                model.set_row_data(i as usize, item);
            }
            u.set_selected(s.selected.len() as i32);
        }
    });
    bind!(on_bulk, |u, s, b| { s.bulk(u, b) });
    let scans = tx.clone();
    bind!(on_scan, |u, s| {
        reset(u, s);
        let path = u.get_folder().to_string();
        let id = account(u);
        background(u, scans.clone(), move || {
            Ok(Event::Scanned(scan(Path::new(&path), &id)?))
        });
    });
    let prepares = tx.clone();
    bind!(on_prepare, |u, s| {
        if let Some(scan) = s.scan.clone() {
            let chosen = s.selected.clone();
            // Only individual toggles can add ambiguous rows.
            let confirmed = scan
                .rows()
                .iter()
                .filter(|r| r.ambiguous && chosen.contains(&r.id))
                .map(|r| r.id)
                .collect();
            background(u, prepares.clone(), move || {
                Ok(Event::Prepared(scan.prepare(&chosen, &confirmed)?))
            });
        }
    });
    bind!(on_commit, |u, s, yes| {
        if let Some(prep) = s.prepared.take()
            && yes
        {
            background(u, tx.clone(), move || Ok(Event::Written(prep.commit()?)));
        }
    });
    let weak = ui.as_weak();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(60),
        move || {
            let Ok(msg) = rx.try_recv() else { return };
            let Some(u) = weak.upgrade() else { return };
            let mut s = state.borrow_mut();
            u.set_busy(false);
            u.set_status("".into());
            match msg {
                Ok(Event::Scanned(data)) => {
                    s.selected = data
                        .rows()
                        .iter()
                        .filter(|r| !r.custom && !r.ambiguous)
                        .map(|r| r.id)
                        .collect();
                    s.scan = Some(Arc::new(data));
                    u.set_scanned(true);
                    s.refresh(&u);
                }
                Ok(Event::Prepared(prep)) => {
                    u.set_status(prep.backup().display().to_string().into());
                    s.prepared = Some(prep);
                    u.set_page(2);
                }
                Ok(Event::Written(path)) => {
                    reset(&u, &mut s);
                    u.set_status(
                        format!(
                            "{} {}",
                            lang(
                                &u,
                                "Changes verified. Backup saved at",
                                "Изменения проверены. Копия сохранена в"
                            ),
                            path.display()
                        )
                        .into(),
                    );
                }
                Err(e) => u.set_status(format!("{} {e:#}", lang(&u, "Error:", "Ошибка:")).into()),
            }
        },
    );
    ui.run()?;
    Ok(())
}
