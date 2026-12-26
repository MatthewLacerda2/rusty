use glam::{Mat4, Vec3};

use super::{AreaTable, BirthSource, MeshSurface};
use crate::particle::{EmitShape, EmitterFrame, ParticleEmitterComponent};
use crate::MeshComponent;
use rusty_asset::Vertex;
use rusty_core::random::Random;

/// Two triangles in the XY plane facing +Z, the second three times the first's area, and a
/// degenerate one between them.
fn mesh() -> MeshComponent {
    let at = [
        [0.0, 0.0],
        [1.0, 0.0],
        [0.0, 1.0],
        [10.0, 0.0],
        [13.0, 0.0],
        [10.0, 1.0],
    ];
    let vertices: Vec<Vertex> = at
        .iter()
        .map(|p| Vertex::new(Vec3::new(p[0], p[1], 0.0), Vec3::Z, [0.0; 2]))
        .collect();
    MeshComponent::new("Asset", vertices, vec![0, 1, 2, 0, 1, 1, 3, 4, 5])
}

fn surface(mesh: &MeshComponent, scale: Vec3) -> MeshSurface {
    MeshSurface {
        vertices: mesh.vertices.clone(),
        indices: mesh.indices.clone(),
        table: AreaTable::of(None, mesh, scale),
        local_to_world: Mat4::from_scale(scale),
        palette: Vec::new(),
    }
}

#[test]
fn births_lie_on_the_surface_uniform_by_area_and_leave_along_its_normal() {
    let s = surface(&mesh(), Vec3::ONE);
    let mut rng = Random::new(7);
    let mut large = 0;
    for _ in 0..4000 {
        let (p, n) = s.sample(&mut rng).unwrap();
        assert_eq!((p.z, n), (0.0, Vec3::Z));
        let (x, width) = if p.x >= 10.0 {
            large += 1;
            (p.x - 10.0, 3.0)
        } else {
            (p.x, 1.0)
        };
        assert!(
            x >= -1e-6 && p.y >= -1e-6 && x / width + p.y <= 1.0 + 1e-5,
            "{p}"
        );
    }
    assert!((2900..3100).contains(&large), "three quarters: {large}");
}

#[test]
fn a_flattened_or_mirrored_mesh_gives_no_nan() {
    let flat = surface(&mesh(), Vec3::new(1.0, 0.0, 1.0));
    assert!(flat.table.is_empty(), "no area is left in the plane");
    assert_eq!(flat.sample(&mut Random::new(1)), None);
    let squashed = surface(&mesh(), Vec3::new(1.0, 1.0, 0.0));
    let mirrored = surface(&mesh(), Vec3::new(-1.0, 1.0, 1.0));
    for (s, up) in [(squashed, Vec3::Z), (mirrored, Vec3::Z)] {
        let (p, n) = s.sample(&mut Random::new(1)).unwrap();
        assert!(p.is_finite() && n == up, "{p} {n}");
    }
}

#[test]
fn a_table_is_kept_until_the_mesh_or_the_proportions_change() {
    let mut m = mesh();
    let table = AreaTable::of(None, &m, Vec3::ONE);
    let kept = |m: &MeshComponent, scale| {
        std::sync::Arc::ptr_eq(&table, &AreaTable::of(Some(&table), m, scale))
    };
    assert!(kept(&m, Vec3::splat(3.0)));
    assert!(!kept(&m, Vec3::new(2.0, 1.0, 1.0)));
    assert!(!kept(&m, Vec3::new(1.0, 0.999, 1.0)));
    assert!(!kept(&m, Vec3::new(1.0, 1.0, 0.0)), "flattened");
    m.vertices_mut()[0].position[0] = -1.0;
    assert!(!kept(&m, Vec3::ONE));
}

fn births(e: &mut ParticleEmitterComponent, source: &BirthSource) -> Vec<(Vec3, Vec3)> {
    e.emit_from_source(EmitterFrame::IDENTITY, 8, source);
    let live = e.runtime.particles.iter();
    live.map(|p| (p.position, p.velocity)).collect()
}

#[test]
fn another_shape_ignores_a_surface_and_a_gone_target_spends_no_draw() {
    let sphere = || ParticleEmitterComponent {
        shape: EmitShape::Sphere { radius: 1.0 },
        ..Default::default()
    };
    let source = BirthSource::Surface(surface(&mesh(), Vec3::ONE));
    assert_eq!(
        births(&mut sphere(), &source),
        births(&mut sphere(), &BirthSource::Shape)
    );
    let mut e = sphere();
    assert_eq!(births(&mut e, &BirthSource::Gone), []);
    assert_eq!(
        births(&mut e, &BirthSource::Shape),
        births(&mut sphere(), &BirthSource::Shape)
    );
}
