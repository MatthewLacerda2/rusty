use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use super::scenes::Targets;
use super::{encode_pages, lend_denoiser, EncodedPages};
use crate::bake::progress::{BakeLog, MeshClocks, Progress, Step};
use crate::bake::report::lightmaps::Measured;
use rusty_lighting::lightmap::{bake_with_progress, BakeProgress, BakeScene};
use rusty_scene::lighting::settings::BakeSettings;

/// How often the calling thread reads the counters; the log decides what prints.
const POLL: Duration = Duration::from_millis(200);

pub(super) struct Run {
    /// One per target scene, in its order.
    pub pages: Vec<EncodedPages>,
    pub trace: Duration,
    pub encode: Duration,
    pub measured: Measured,
}

pub(super) fn bake_logged(
    input: &BakeScene,
    settings: &BakeSettings,
    log: &mut BakeLog,
    targets: &Targets,
) -> Result<Run, String> {
    let run = |progress: &BakeProgress| {
        timed((input, settings), progress, targets)?.ok_or_else(|| "never cancelled".to_string())
    };
    let clocks = Arc::new(MeshClocks::default());
    let (progress, oidn) = lend_denoiser(BakeProgress::observed(clocks.clone()), settings);
    let (pages, trace, encode) = match log.is_on() {
        true => watch(&progress, read, log, run)?,
        false => run(&progress)?,
    };
    let denoised = oidn.map(|o| o.spent());
    if let Some((charts, busy)) = denoised {
        log.denoised(charts, busy);
    }
    let peak_memory = crate::memory::rss_peak_bytes();
    if let Some(bytes) = peak_memory {
        log.peak_memory(bytes);
    }
    let measured = Measured {
        times: clocks.times(),
        denoised,
        peak_memory,
    };
    Ok(Run {
        pages,
        trace,
        encode,
        measured,
    })
}

pub(super) fn timed(
    (input, settings): (&BakeScene, &BakeSettings),
    progress: &BakeProgress,
    targets: &Targets,
) -> Result<Option<(Vec<EncodedPages>, Duration, Duration)>, String> {
    let started = Instant::now();
    let Some(maps) = bake_with_progress(input, settings, progress) else {
        return Ok(None);
    };
    let traced = Instant::now();
    let mut pages = Vec::with_capacity(targets.scenes.len());
    for (maps, (_, path)) in targets.split(maps).into_iter().zip(&targets.scenes) {
        match encode_pages(maps, settings.page(), progress, path)? {
            Some(encoded) => pages.push(encoded),
            None => return Ok(None),
        }
    }
    Ok(Some((pages, traced - started, traced.elapsed())))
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
    Progress {
        step: Step::Lightmaps,
        done: progress.done(),
        total: progress.total(),
        meshes: Some((progress.meshes_done(), progress.meshes_total())),
    }
}
