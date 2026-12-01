//! Timing evidence for the capture driver's draw passes.

use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::{App, BorrowAppContext as _, Global};

const MILLISECONDS_PER_SECOND: f64 = 1000.0;

#[derive(Default)]
pub(super) struct Frames(Vec<(f64, Duration)>);
impl Global for Frames {}

pub(super) struct Timing {
    began: f64,
    started: Instant,
}

impl Timing {
    pub(super) fn start() -> Self {
        Self {
            began: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0.0, |since| since.as_secs_f64() * MILLISECONDS_PER_SECOND),
            started: Instant::now(),
        }
    }

    pub(super) fn finish(self, cx: &mut App) {
        let took = self.started.elapsed();
        cx.update_default_global::<Frames, _>(|frames, _| {
            frames.0.push((self.began, took));
        });
    }
}

pub(super) fn write(name: &str, dir: &Path, cx: &mut App) -> Result<(), String> {
    let frames = std::mem::take(&mut cx.global_mut::<Frames>().0);
    let path = dir.join(format!("{name}.frames"));
    let lines: String = frames
        .iter()
        .map(|(began, took)| {
            format!(
                "{began:.3}\t{:.3}\n",
                took.as_secs_f64() * MILLISECONDS_PER_SECOND
            )
        })
        .collect();
    std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    std::fs::write(&path, lines).map_err(|error| format!("{}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Frames, Timing, write};
    use crate::capture::{Step, parse_steps};

    #[test]
    fn frame_marks_are_capture_steps() {
        assert_eq!(
            parse_steps("wait:100;frames:motion;frames:empty").unwrap(),
            vec![
                Step::Wait(Duration::from_millis(100)),
                Step::Frames("motion".into()),
                Step::Frames("empty".into()),
            ]
        );
    }

    #[gpui_kit::test]
    fn frame_marks_write_milliseconds_and_drain_the_interval(cx: &mut gpui_kit::TestAppContext) {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("evidence");
        cx.update(|cx| {
            cx.set_global(Frames(vec![
                (1_700_000_000_123.125, Duration::from_micros(2_500)),
                (1_700_000_000_223.5, Duration::ZERO),
            ]));
            write("motion", &dir, cx).unwrap();
            assert_eq!(
                std::fs::read_to_string(dir.join("motion.frames")).unwrap(),
                "1700000000123.125\t2.500\n1700000000223.500\t0.000\n"
            );
            write("empty", &dir, cx).unwrap();
            assert_eq!(std::fs::read(dir.join("empty.frames")).unwrap(), b"");
            let error = write("motion", &dir.join("motion.frames"), cx).unwrap_err();
            assert!(error.contains("motion.frames"));
        });
    }

    #[gpui_kit::test]
    fn a_finished_timing_records_its_start_and_elapsed_time(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            let timing = Timing::start();
            let began = timing.began;
            let started = timing.started;
            timing.finish(cx);
            let samples = &cx.global::<Frames>().0;
            assert_eq!(samples.len(), 1);
            assert_eq!(samples[0].0, began);
            assert!(began > 0.0);
            assert!(samples[0].1 <= started.elapsed());
        });
    }
}
