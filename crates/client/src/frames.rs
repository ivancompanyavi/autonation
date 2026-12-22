//! How fast the game draws, for the readout that F3 shows: frames a second, and how long the usual frame
//! and the slowest ones take. The adapter hands over the length of each frame.

use std::collections::VecDeque;

/// Seconds of frames that the numbers speak for.
const WINDOW: f32 = 3.0;
/// Seconds between new numbers, so they can be read.
const REFRESH: f32 = 0.5;

/// What the frames are drawn on.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Screen {
    /// real pixels
    pub width: u32,
    pub height: u32,
    /// the graphics card, if it has a name
    pub gpu: String,
    /// frames don't wait for the screen while the readout shows, so they can go faster than it
    pub unlimited: bool,
}

/// How much there is to draw in one frame.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Load {
    /// pieces the camera sees (one for each material of a model)
    pub in_view: usize,
    /// pieces drawn again for the shadows of the sun and the lamps: once for each light that sees them
    pub in_shadows: usize,
    /// triangles of all of those, before the graphics card leaves out what it can
    pub triangles: usize,
    /// orders sent to the graphics card; one order draws many pieces
    pub draw_calls: usize,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pace {
    pub fps: f32,
    /// milliseconds, on average
    pub frame: f32,
    /// milliseconds, the slowest one in a hundred
    pub slow: f32,
}

#[derive(Default)]
pub struct FrameMeter {
    frames: VecDeque<f32>,
    total: f32,
    since: f32,
    pace: Option<Pace>,
}

impl FrameMeter {
    /// A frame took `seconds`.
    pub fn tick(&mut self, seconds: f32) {
        self.frames.push_back(seconds);
        self.total += seconds;
        while self.frames.len() > 1 && self.total - self.frames[0] > WINDOW {
            self.total -= self.frames.pop_front().unwrap_or(0.0);
        }
        self.since += seconds;
        if self.pace.is_none() || self.since >= REFRESH {
            self.since = 0.0;
            self.pace = self.measure();
        }
    }

    /// Start over: nothing before now counts.
    pub fn reset(&mut self) {
        *self = FrameMeter::default();
    }

    fn measure(&self) -> Option<Pace> {
        let n = self.frames.len();
        let total: f32 = self.frames.iter().sum();
        if total <= 0.0 {
            return None;
        }
        let mut sorted: Vec<f32> = self.frames.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let slow = sorted[((n as f32 * 0.99).ceil() as usize).clamp(1, n) - 1];
        Some(Pace { fps: n as f32 / total, frame: total / n as f32 * 1000.0, slow: slow * 1000.0 })
    }

    /// The numbers to show: they change twice a second.
    pub fn pace(&self) -> Option<Pace> {
        self.pace
    }
}

/// The readout: the big number first, then the rest.
pub fn readout(meter: &FrameMeter, screen: &Screen, load: &Load) -> Option<(String, String)> {
    let p = meter.pace()?;
    let mut rest = format!("{:.1} ms a frame, slowest 1% {:.1} ms\n{} x {}", p.frame, p.slow, screen.width, screen.height);
    if !screen.gpu.is_empty() {
        rest += &format!(", {}", screen.gpu);
    }
    if load.in_view > 0 {
        rest += &format!(
            "\n{} pieces in view, {} in shadows, {:.1} M triangles, {} draw calls",
            load.in_view,
            load.in_shadows,
            load.triangles as f32 / 1e6,
            load.draw_calls
        );
    }
    if screen.unlimited {
        rest += "\nNo frame limit while this shows (F3)";
    }
    Some((format!("{:.0} FPS", p.fps), rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_tells_the_usual_frame_from_the_slow_ones() {
        let mut m = FrameMeter::default();
        // two in a hundred frames take five times as long
        for i in 0..400 {
            m.tick(if i % 50 == 0 { 0.05 } else { 0.01 });
        }
        let p = m.pace().unwrap();
        assert!((p.fps - 92.6).abs() < 2.0, "{p:?}");
        assert!((p.frame - 10.8).abs() < 0.3, "{p:?}");
        assert!((p.slow - 50.0).abs() < 0.1, "{p:?}");
        let screen = Screen { width: 1920, height: 1080, gpu: "Card".into(), unlimited: true };
        let load = Load { in_view: 812, in_shadows: 2310, triangles: 3_440_000, draw_calls: 96 };
        let (big, rest) = readout(&m, &screen, &load).unwrap();
        assert!(rest.contains("812 pieces in view, 2310 in shadows, 3.4 M triangles, 96 draw calls"), "{rest}");
        assert!(big.ends_with(" FPS") && rest.contains("slowest 1% 50.0 ms") && rest.contains("1920 x 1080, Card"), "{big} {rest}");
        m.reset();
        assert_eq!(readout(&m, &screen, &load), None);
    }

    #[test]
    fn old_frames_are_forgotten() {
        let mut m = FrameMeter::default();
        for _ in 0..100 {
            m.tick(0.1);
        }
        for _ in 0..1000 {
            m.tick(0.005);
        }
        assert!((m.pace().unwrap().fps - 200.0).abs() < 2.0);
    }
}
