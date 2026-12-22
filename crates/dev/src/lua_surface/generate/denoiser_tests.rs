use super::super::super::session::Session;
use rusty_scene::lighting::settings::{BakeSettings, Denoiser};

#[test]
fn the_denoiser_sets_by_name_and_refuses_an_unknown_one() {
    let s = Session::new("").expect("an empty session boots");
    let denoiser = || {
        s.world()
            .scene()
            .borrow()
            .lighting_settings
            .lightmaps
            .denoiser
    };
    assert_eq!(denoiser(), Denoiser::Oidn);
    s.eval("Lighting.SetSettings{ denoiser = 'filter' }")
        .unwrap();
    assert_eq!(denoiser(), Denoiser::Filter);
    let read = "return Lighting.GetSettings().denoiser";
    assert_eq!(s.eval(read).unwrap(), "Filter");
    let err = s.eval("Lighting.SetSettings{ denoiser = 'OptiX', samples = 3 }");
    assert!(err.unwrap_err().contains("OIDN, Filter or None"));
    let samples = s
        .world()
        .scene()
        .borrow()
        .lighting_settings
        .lightmaps
        .samples;
    assert_eq!(
        (denoiser(), samples),
        (Denoiser::Filter, BakeSettings::DEFAULT_SAMPLES),
        "nothing changed"
    );
}

#[test]
fn backface_tolerance_reads_back_and_clamps() {
    let s = Session::new("").expect("an empty session boots");
    let read = "return Lighting.GetSettings().backfaceTolerance";
    let default = BakeSettings::DEFAULT_BACKFACE_TOLERANCE;
    assert_eq!(s.eval(read).unwrap().parse::<f32>().unwrap(), default);
    let tolerance = |s: &Session| s.world().scene().borrow().lighting_settings.lightmaps;
    s.eval("Lighting.SetSettings{ backfaceTolerance = 0.5 }")
        .unwrap();
    assert_eq!(tolerance(&s).backface_tolerance, 0.5);
    s.eval("Lighting.SetSettings{ backfaceTolerance = 3 }")
        .unwrap();
    assert_eq!(
        tolerance(&s).backface_tolerance,
        1.0,
        "clamped to Unity's 0–1"
    );
    s.eval("Lighting.SetSettings{ backfaceTolerance = 0/0 }")
        .unwrap();
    assert_eq!(
        tolerance(&s).backface_tolerance,
        default,
        "NaN takes the default"
    );
}

#[test]
fn direct_samples_read_back_follow_samples_at_zero_and_clamp() {
    let s = Session::new("").expect("an empty session boots");
    let read = "return Lighting.GetSettings().directSamples";
    assert_eq!(s.eval(read).unwrap(), "0", "0 follows samples");
    let lightmaps = |s: &Session| s.world().scene().borrow().lighting_settings.lightmaps;
    s.eval("Lighting.SetSettings{ directSamples = 32 }")
        .unwrap();
    assert_eq!(s.eval(read).unwrap(), "32");
    assert_eq!(lightmaps(&s).direct_sample_count(), 32);
    s.eval("Lighting.SetSettings{ directSamples = 99999 }")
        .unwrap();
    assert_eq!(
        lightmaps(&s).direct_samples,
        4096,
        "clamped to samples' range"
    );
}

#[test]
fn the_light_probe_sample_multiplier_reads_back_and_clamps() {
    let s = Session::new("").expect("an empty session boots");
    let read = "return Lighting.GetSettings().lightProbeSampleMultiplier";
    assert_eq!(s.eval(read).unwrap(), "8", "the default");
    for (set, got) in [(4, "4"), (0, "1"), (1000, "64")] {
        s.eval(&format!(
            "Lighting.SetSettings{{ lightProbeSampleMultiplier = {set} }}"
        ))
        .unwrap();
        assert_eq!(s.eval(read).unwrap(), got, "set to {set}");
    }
}
