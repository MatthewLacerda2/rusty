use super::{choose, BakeAsk, BakeSettings, Choice, GpuFacts, Lightmapper, Needs, VramEstimate};
use rusty_render::rays::bake::backend::Vram;

pub(super) const GB: u64 = 1 << 30;
pub(super) const IGNORE: BakeAsk = BakeAsk {
    ignore_vram_warning: true,
};

pub(super) fn card(free: Option<u64>) -> GpuFacts {
    GpuFacts {
        name: "Card".into(),
        software: false,
        vram: Some(Vram {
            total: 6 * GB,
            free,
        }),
        buffer: 4 * GB,
    }
}

/// `peak` GB, most of it the tree's.
pub(super) fn needs(peak: u64) -> Needs {
    let vram = VramEstimate {
        tree: (peak - 1) * GB,
        lights: 0,
        texels: 0,
        device: GB,
        denoiser: 0,
        largest: ("triangles", GB),
    };
    Needs {
        vram,
        ram: 8 * GB,
        machine: Some(16 * GB),
    }
}

fn pick(
    lightmapper: Lightmapper,
    gpu: Option<&GpuFacts>,
    peak: u64,
    ask: BakeAsk,
) -> Result<Choice, String> {
    let settings = BakeSettings {
        lightmapper,
        ..Default::default()
    };
    choose(&settings, gpu, needs(peak), ask)
}

const NONE: BakeAsk = BakeAsk {
    ignore_vram_warning: false,
};

#[test]
fn auto_takes_a_real_gpu_alone_and_says_why_it_did_not() {
    use Lightmapper::{Auto, Cpu, Gpu};
    let real = card(Some(5 * GB));
    let software = GpuFacts {
        software: true,
        ..real.clone()
    };
    let ran = |l, gpu| pick(l, gpu, 2, NONE).unwrap().ran.to_string();
    assert_eq!(
        ran(Auto, Some(&real)),
        "lightmapper GPU, Card (Auto: a GPU was found)"
    );
    assert_eq!(
        ran(Auto, Some(&software)),
        "lightmapper CPU (Auto: only a software adapter, Card)"
    );
    assert_eq!(ran(Auto, None), "lightmapper CPU (Auto: there is no GPU)");
    assert_eq!(
        ran(Gpu, Some(&software)),
        "lightmapper GPU, Card (the scene's setting)"
    );
    assert_eq!(
        ran(Cpu, Some(&real)),
        "lightmapper CPU (the scene's setting)"
    );
    let err = pick(Gpu, None, 2, IGNORE).unwrap_err();
    assert!(err.contains("no GPU was found"), "{err}");
}

#[test]
fn past_the_free_memory_a_bake_is_refused_unless_asked_to_ignore_it() {
    let gpu = card(Some(3 * GB));
    for l in [Lightmapper::Auto, Lightmapper::Gpu] {
        let why = pick(l, Some(&gpu), 4, NONE).unwrap_err();
        for part in [
            "about 4.0 GB",
            "3.0 GB Card has free",
            "peak (the scene's ray tree 3.0 GB, the driver 1.0 GB, ",
            "a pass's texels 0 MB",
            "fewer static triangles",
            "lightmapper = \"CPU\"",
            "ignoreVramWarning = true",
        ] {
            assert!(why.contains(part), "{part}: {why}");
        }
        let anyway = pick(l, Some(&gpu), 4, IGNORE).unwrap();
        assert_eq!(anyway.ran.gpu.as_deref(), Some("Card"));
        let warning = anyway.warning.expect("still said");
        assert!(warning.contains("3.0 GB Card has free"), "{warning}");
        assert_eq!(pick(l, Some(&gpu), 3, NONE).unwrap().warning, None);
    }
}

#[test]
fn past_all_the_gpu_has_auto_bakes_on_the_cpu_and_gpu_is_refused_flag_or_not() {
    let gpu = card(Some(3 * GB));
    for ask in [NONE, IGNORE] {
        let auto = pick(Lightmapper::Auto, Some(&gpu), 7, ask).unwrap();
        assert_eq!(auto.ran.gpu, None);
        assert!(
            auto.ran.why.contains("past the 6.0 GB Card has in all"),
            "{auto:?}"
        );
        let why = pick(Lightmapper::Gpu, Some(&gpu), 7, ask).unwrap_err();
        assert!(why.contains("6.0 GB Card has in all"), "{why}");
        assert!(!why.contains("ignoreVramWarning"), "it cannot fit: {why}");
    }
}

#[test]
fn with_the_free_memory_unknown_only_the_total_refuses_and_the_line_says_so() {
    let gpu = card(None);
    let fits = pick(Lightmapper::Gpu, Some(&gpu), 6, NONE).unwrap();
    let warning = fits.warning.expect("said");
    assert!(warning.contains("free is unknown"), "{warning}");
    let why = pick(Lightmapper::Gpu, Some(&gpu), 7, NONE).unwrap_err();
    assert!(why.contains("free is unknown"), "{why}");
}
