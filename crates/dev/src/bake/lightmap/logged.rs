use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use super::backend::{Plan, Ran};
use super::scenes::{encode_split, Targets};
use super::{lend_denoiser, EncodedPages};
use crate::bake::progress::{BakeLog, MeshClocks, Progress, Step};
use crate::bake::report::lightmaps::Measured;
use rusty_lighting::lightmap::{
    bake_with_progress, BakeProgress, BakeScene, Lightmap, Pass, PassSink,
};
use rusty_scene::lighting::settings::BakeSettings;

/// How often the calling thread reads the counters; the log decides what prints.
pub(in crate::bake) const POLL: Duration = Duration::from_millis(200);

pub(super) struct Run {
    /// One per target scene, in its order.
    pub pages: Vec<EncodedPages>,
    pub trace: Duration,
    pub encode: Duration,
    pub measured: Measured,
}

pub(super) fn bake_logged(
    (input, settings): (&BakeScene, &BakeSettings),
    plan: &Plan,
    log: &mut BakeLog,
    targets: &Targets,
) -> Result<Run, String> {
    let run = |progress: &BakeProgress| {
        timed((input, settings), plan, progress, targets)?
            .ok_or_else(|| "never cancelled".to_string())
    };
    log.say(format!("[Lighting] {}", plan.ran()));
    let clocks = Arc::new(MeshClocks::default());
    let observed = BakeProgress::observed(clocks.clone());
    let (progress, oidn) = lend_denoiser(observed, settings, plan.ran());
    let (pages, trace, encode, ran) = match log.is_on() {
        true => watch(&progress, read, log, run)?,
        false => run(&progress)?,
    };
    let denoiser = oidn.as_ref().map(|o| o.used());
    let denoised = oidn.map(|o| o.spent());
    if let Some(((charts, busy), used)) = denoised.zip(denoiser.as_ref()) {
        log.denoised(charts, busy, used.gpu);
    }
    let peak_memory = crate::memory::rss_peak_bytes();
    if let Some(bytes) = peak_memory {
        log.peak_memory(bytes);
    }
    let measured = Measured {
        times: clocks.times(),
        denoised,
        denoiser,
        peak_memory,
        ran,
    };
    Ok(Run {
        pages,
        trace,
        encode,
        measured,
    })
}

/// The pages, the trace's time, the encode's, and the tracer.
type Timed = (Vec<EncodedPages>, Duration, Duration, Ran);

/// A script's bake shows no pass.
struct Unseen;

impl PassSink for Unseen {
    fn wants(&self) -> bool {
        false
    }

    fn pass(&mut self, _: Pass, _: Vec<Lightmap>) {}
}

fn timed(
    (input, settings): (&BakeScene, &BakeSettings),
    plan: &Plan,
    progress: &BakeProgress,
    targets: &Targets,
) -> Result<Option<Timed>, String> {
    let started = Instant::now();
    let one_shot = |_: &mut dyn PassSink| bake_with_progress(input, settings, progress);
    let (maps, ran) = plan.run((input, settings), progress, (None, &mut Unseen), one_shot)?;
    let Some(maps) = maps else {
        return Ok(None);
    };
    let traced = Instant::now();
    let pages = encode_split(maps, targets, settings.page(), progress)?;
    Ok(pages.map(|pages| (pages, traced - started, traced.elapsed(), ran)))
}

pub(in crate::bake) fn watch<P: Sync, T: Send>(
    progress: &P,
    read: fn(&P) -> Progress,
    log: &mut BakeLog,
    work: impl FnOnce(&P) -> Result<T, String> + Send,
) -> Result<T, String> {
    // Before the worker exists: a trace done before the first poll still says it started.
    log.observe(read(progress));
    let (sent, result) = mpsc::channel();
    let done = thread::scope(|scope| {
        let worker = scope.spawn(move || {
            let _ = sent.send(work(progress));
        });
        loop {
            match result.recv_timeout(POLL) {
                Ok(done) => break done,
                Err(mpsc::RecvTimeoutError::Timeout) => log.observe(read(progress)),
                Err(mpsc::RecvTimeoutError::Disconnected) => match worker.join() {
                    Ok(()) => break Err("the bake worker stopped".into()),
                    Err(panic) => std::panic::resume_unwind(panic),
                },
            }
        }
    });
    log.observe(read(progress));
    done
}

pub(super) fn read(progress: &BakeProgress) -> Progress {
    if let Some((done, total)) = progress.pages() {
        return Progress {
            step: Step::LightmapPages,
            done,
            total,
            meshes: None,
        };
    }
    // A pass counts every texel again.
    let passes = progress.passes().map_or(1, |p| u64::from(p.passes));
    Progress {
        step: Step::Lightmaps,
        done: progress.done() / passes,
        total: progress.total() / passes,
        meshes: Some((progress.meshes_done(), progress.meshes_total())),
    }
}
