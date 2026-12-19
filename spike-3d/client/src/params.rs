//! Start-up options: from the page URL on the web, from `--key=value` arguments natively.
//! `?capture=coder` freezes the world at a named viewpoint for CI screenshots.

use bevy::prelude::*;

#[derive(Resource, Clone, Debug)]
pub struct Params {
    pub scenario: String,
    pub seed: u64,
    /// Ticks to run before the first frame (so screenshots show a busy factory).
    pub warmup_ticks: u64,
    /// Viewpoint name when in capture mode.
    pub capture: Option<String>,
    /// `?demo=1`: plays the scripted demo flight, one frame at a time for video recording.
    pub demo: bool,
}

impl Params {
    pub fn read() -> Params {
        let get = |key: &str| lookup(key);
        let capture = get("capture");
        let demo = get("demo").is_some();
        Params {
            scenario: get("scenario").unwrap_or_else(|| "sample".into()),
            seed: get("seed").and_then(|s| s.parse().ok()).unwrap_or(1),
            warmup_ticks: get("ticks")
                .and_then(|s| s.parse().ok())
                .unwrap_or(if capture.is_some() || demo { 1200 } else { 200 }),
            capture,
            demo,
        }
    }
}

impl Params {
    /// True for screenshots and demo videos: no cursor, ghost, help or FPS on screen.
    pub fn recording(&self) -> bool {
        self.capture.is_some() || self.demo
    }
}

#[cfg(target_arch = "wasm32")]
fn lookup(key: &str) -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search).ok()?.get(key)
}

#[cfg(not(target_arch = "wasm32"))]
fn lookup(key: &str) -> Option<String> {
    let prefix = format!("--{key}=");
    std::env::args().find_map(|a| a.strip_prefix(&prefix).map(str::to_string))
}

/// Tells the capture script the frame is ready (web: the page title).
pub fn signal_ready(view: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
        doc.set_title(&format!("ready:{view}"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    info!("ready:{view}");
}
