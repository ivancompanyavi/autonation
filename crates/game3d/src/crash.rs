//! What is left when the desktop game crashes. Everything it logs goes to `log.txt` in the player's
//! folder (`files`), the time before that to `log-before.txt`. A panic, or a graphics card that gives up,
//! leaves a report in `crashes/`: what went wrong and where, which build, system and graphics card, and the
//! last lines of the log. On Windows, where the game has no console, a message says where the report is.
//! `--crash=test` crashes on purpose, to see that all of this works.

use std::backtrace::Backtrace;
use std::fs::File;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use autonation_client::version;
use bevy::log::tracing::{Event, Subscriber};
use bevy::log::tracing_subscriber::layer::{Context, Layer};
use bevy::log::{BoxedLayer, Level, tracing_subscriber};
use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;

use crate::files::folder;

/// Reports to keep.
const KEEP: usize = 10;
/// Lines of the log in a report.
const TAIL: usize = 80;

static GPU: OnceLock<String> = OnceLock::new();
static STARTED: OnceLock<SystemTime> = OnceLock::new();
static REPORTED: AtomicBool = AtomicBool::new(false);
static ERRORS: AtomicUsize = AtomicUsize::new(0);

/// Errors logged since the start.
pub fn errors() -> usize {
    ERRORS.load(Ordering::Relaxed)
}

pub struct CrashPlugin;

impl Plugin for CrashPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, |gpu: Option<Res<RenderAdapterInfo>>| {
            if let Some(gpu) = gpu {
                let _ = GPU.set(format!("{} ({:?}, {} {})", gpu.name, gpu.backend, gpu.driver, gpu.driver_info));
            }
        });
        if crate::lookup("crash").is_some() {
            app.add_systems(Update, || panic!("crashed on purpose (--crash)"));
        }
    }
}

/// From here on, a panic leaves a report.
pub fn watch() {
    let _ = STARTED.set(SystemTime::now());
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        usual(info);
        let thread = std::thread::current();
        report(&format!("{info}\nthread: {}\n\n{}", thread.name().unwrap_or("?"), Backtrace::force_capture()));
    }));
}

/// The game ended: if not because the player wanted it to, that is a crash too.
pub fn check(exit: &AppExit) {
    if exit.is_error() {
        report("The game had to stop: the last errors in the log below say why.");
    }
}

/// The first one counts: what follows it is only the rest of the game falling over.
fn report(what: &str) {
    if REPORTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let now = SystemTime::now();
    let ran = STARTED.get().and_then(|s| now.duration_since(*s).ok()).unwrap_or_default().as_secs();
    let log = std::fs::read_to_string(folder().join("log.txt")).unwrap_or_default();
    let lines: Vec<&str> = log.lines().collect();
    let text = format!(
        "Autonation {} crashed after {ran} s, {} UTC\nsystem: {} {}\ngraphics: {}\noptions: {}\n\n{what}\n\nThe end of the log:\n{}\n",
        version(),
        stamp(now).replace('_', " "),
        std::env::consts::OS,
        std::env::consts::ARCH,
        GPU.get().map_or("not known yet", String::as_str),
        std::env::args().skip(1).collect::<Vec<_>>().join(" "),
        lines[lines.len().saturating_sub(TAIL)..].join("\n"),
    );
    let reports = folder().join("crashes");
    let path = reports.join(format!("crash-{}.txt", stamp(now).replace(':', "-")));
    let written = std::fs::create_dir_all(&reports).and_then(|()| std::fs::write(&path, &text)).is_ok();
    forget_old(&reports);
    let told = if written { format!("A report is in\n{}", path.display()) } else { "A report could not be written.".into() };
    eprintln!("Autonation has crashed. {told}");
    tell(&format!("Autonation has crashed, sorry.\n\n{told}"));
}

fn forget_old(reports: &PathBuf) {
    let mut all: Vec<PathBuf> = std::fs::read_dir(reports).into_iter().flatten().flatten().map(|f| f.path()).collect();
    // their names are their dates
    all.sort();
    for old in &all[..all.len().saturating_sub(KEEP)] {
        let _ = std::fs::remove_file(old);
    }
}

/// "2026-12-22_09:15:00", in UTC.
fn stamp(t: SystemTime) -> String {
    let s = t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let (days, s) = (s / 86_400, s % 86_400);
    // counted in years that start in March, so that a leap day comes last
    let z = days + 719_468;
    let era = z / 146_097;
    let of_era = z % 146_097;
    let year = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let day = of_year - (153 * m + 2) / 5 + 1;
    let month = if m < 10 { m + 3 } else { m - 9 };
    let year = year + era * 400 + u64::from(month <= 2);
    format!("{year}-{month:02}-{day:02}_{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The log's file, and the count of its errors.
pub fn log_layer(_: &mut App) -> Option<BoxedLayer> {
    let path = folder().join("log.txt");
    let _ = std::fs::rename(&path, folder().join("log-before.txt"));
    let mut layers: Vec<BoxedLayer> = vec![Box::new(CountErrors)];
    if let Ok(file) = File::create(path) {
        layers.push(Box::new(tracing_subscriber::fmt::layer().with_ansi(false).with_writer(Mutex::new(file))));
    }
    Some(Box::new(layers))
}

struct CountErrors;

impl<S: Subscriber> Layer<S> for CountErrors {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        if *event.metadata().level() == Level::ERROR {
            ERRORS.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// The game has no console on Windows, so without this its window would just be gone.
#[cfg(windows)]
fn tell(what: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(owner: *const std::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    /// an error sign, in front of the other windows
    const KIND: u32 = 0x10 | 0x1_0000;
    // nobody is there to close it
    if std::env::var_os("CI").is_some() {
        return;
    }
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(what), wide("Autonation"));
    // SAFETY: both texts end in a zero and outlive the call; no window owns the message.
    unsafe {
        MessageBoxW(std::ptr::null(), text.as_ptr(), title.as_ptr(), KIND);
    }
}

#[cfg(not(windows))]
fn tell(_: &str) {}

#[test]
fn dates_are_right() {
    let at = |s: u64| stamp(UNIX_EPOCH + std::time::Duration::from_secs(s));
    assert_eq!(at(0), "1970-01-01_00:00:00");
    assert_eq!(at(951_782_400), "2000-02-29_00:00:00");
    assert_eq!(at(1_798_761_599), "2026-12-31_23:59:59");
}
