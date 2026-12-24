//! What grass casts, read off the sun's one cascade as a map of the ground seen from above.

use std::f32::consts::FRAC_PI_2;

use glam::{Mat4, Quat, Vec3};

use super::gpu_fixture::{grey, plates, shot};
use crate::motion::gpu_fixture::renderer;
use crate::Renderer;
use rusty_components::{CameraComponent, PostProcessingComponent, Projection, ShadowSettings};
use rusty_scene::{Camera, Scene};

const EYE: Vec3 = Vec3::new(-20.0, 1.0, 0.0);

/// `grey`'s ground under an overhead sun, clear of the roof.
fn field(density: f32) -> (Scene, u32) {
    let (mut scene, ground) = grey(density);
    plates(&mut scene, ground);
    scene.world.transform_mut(ground).unwrap().position = Vec3::new(-20.0, 0.0, 0.0);
    for sun in scene.world.ids_with_light() {
        scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-FRAC_PI_2);
    }
    let shadows = ShadowSettings {
        cascades: 1,
        distance: 18.0,
    };
    let volume = PostProcessingComponent {
        shadows,
        ..Default::default()
    };
    lens(&mut scene, Projection::Perspective);
    let cam = scene.world.ids_with_camera()[0];
    scene.world.set_post_processing(cam, Some(volume));
    (scene, ground)
}

fn lens(scene: &mut Scene, projection: Projection) {
    let cam = scene.world.ids_with_camera().first().copied();
    let cam = cam.unwrap_or_else(|| scene.add_entity("Camera".to_string()));
    let lens = CameraComponent {
        fov: 60.0,
        projection,
        ..Default::default()
    };
    scene.world.set_camera(cam, Some(lens));
}

fn ahead() -> Camera {
    Camera::new(EYE, -90.0, 0.0)
}

struct Shade {
    from_light: Mat4,
    covered: Vec<bool>,
}

impl Shade {
    /// The texels grass alone covers.
    fn of(r: &mut Renderer, scene: &mut Scene, ground: u32) -> Self {
        let [without, with] = [false, true].map(|on| {
            scene.world.grass_renderer_mut(ground).unwrap().cast_shadows = on;
            shot(r, scene, &ahead());
            r.shadow_renderer.first_cascade(&r.device, &r.queue)
        });
        let covered = with.iter().zip(&without).map(|(a, b)| a != b).collect();
        let light = r.shadow_renderer.cascades[0].light_space;
        Self {
            from_light: light.inverse(),
            covered,
        }
    }

    /// The share covered of the ground in front of the camera, `from` to `to` metres off.
    fn share(&self, (from, to): (f32, f32)) -> f32 {
        let size = self.covered.len().isqrt();
        let (mut covered, mut all) = (0, 0);
        for (i, &hit) in self.covered.iter().enumerate().step_by(3) {
            let uv = [i % size, i / size].map(|at| (at as f32 + 0.5) / size as f32 * 2.0 - 1.0);
            let at = self
                .from_light
                .project_point3(Vec3::new(uv[0], -uv[1], 0.5));
            let away = Vec3::new(at.x, 0.0, at.z) - EYE;
            let ahead = away.z < -away.x.abs();
            if ahead && (from..to).contains(&away.length()) {
                all += 1;
                covered += usize::from(hit);
            }
        }
        assert!(all > 1000, "the cascade covers the ring: {all}");
        covered as f32 / all as f32
    }

    /// Bare texels whose four neighbours are covered.
    fn pinholes(&self) -> usize {
        let (on, size) = (&self.covered, self.covered.len().isqrt());
        let inside = size..on.len() - size;
        let ringed = |i: usize| on[i - 1] && on[i + 1] && on[i - size] && on[i + size];
        inside.filter(|&i| !on[i] && ringed(i)).count()
    }
}

#[test]
fn gpu_the_ground_is_as_shaded_by_few_wide_clumps_as_by_all() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = field(4.0);
    let thinned = Shade::of(&mut r, &mut scene, ground);
    lens(&mut scene, Projection::Orthographic { size: 9.0 });
    let whole = Shade::of(&mut r, &mut scene, ground);
    // Every clump stands to about 3 m; here a third to a tenth do.
    let ring = (6.0, 11.0);
    let (whole, thinned) = (whole.share(ring), thinned.share(ring));
    assert!(whole > 0.1, "{whole}");
    let ratio = thinned / whole;
    assert!((0.7..1.4).contains(&ratio), "{thinned} of {whole}");
}

#[test]
fn gpu_a_clump_past_the_draw_distance_casts_nothing() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = field(4.0);
    scene
        .world
        .grass_renderer_mut(ground)
        .unwrap()
        .draw_distance = 6.0;
    let shade = Shade::of(&mut r, &mut scene, ground);
    assert!(shade.share((2.0, 4.0)) > 0.05);
    // A plate reaches 1 m past its foot.
    assert_eq!(shade.share((7.0, 14.0)), 0.0);
}

#[test]
fn gpu_a_clumps_shadow_goes_by_a_dither() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = field(4.0);
    let going = Shade::of(&mut r, &mut scene, ground).pinholes();
    lens(&mut scene, Projection::Orthographic { size: 9.0 });
    let whole = Shade::of(&mut r, &mut scene, ground).pinholes();
    // On lavapipe 1216 against 233, the gaps between plates; 20 with no dither.
    assert!(going > 300 && going > 3 * whole, "{going}, {whole} whole");
}
