use rusty_components::particle::{CollisionSource, DepthCollision};
use rusty_components::ParticleEmitterComponent;
use rusty_scene::rules::sanitize::non_negative;

/// The thickness is clamped to `≥ 0`; a NaN or infinite one is 0, so nothing is hit.
// lint: allow(sanitize) field by field
pub fn set_depth_collision(p: &mut ParticleEmitterComponent, collision: DepthCollision) {
    p.depth_collision = DepthCollision {
        thickness: non_negative(collision.thickness),
    };
}

pub fn set_collision_source(p: &mut ParticleEmitterComponent, source: CollisionSource) {
    p.collision_source = source;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authoring::fields::{find, Skip};
    use crate::authoring::{add_component, ComponentKind};
    use serde_json::{json, Value};

    #[test]
    fn a_thickness_is_never_negative_or_not_a_number() {
        let mut p = ParticleEmitterComponent::default();
        for bad in [-1.0, f32::NAN, f32::INFINITY] {
            set_depth_collision(&mut p, DepthCollision { thickness: bad });
            assert_eq!(p.depth_collision.thickness, 0.0, "{bad}");
        }
    }

    #[test]
    fn a_partial_table_keeps_the_rest_and_refuses_a_misspelled_key() {
        let mut scene = rusty_scene::Scene::new();
        let id = scene.add_entity("Fx".to_string());
        add_component(&mut scene, id, ComponentKind::Particles);
        let kind = find("Particles").unwrap();
        let mut set = |changes: Value| {
            let changes = changes.as_object().unwrap().clone();
            let done = (kind.write)(&mut scene.world, id, &changes, Skip::Held);
            (
                done.is_ok(),
                scene.world.particles(id).unwrap().depth_collision,
            )
        };
        let (ok, held) = set(json!({"depth_collision": {"thickness": 0.2}}));
        assert!(ok && held.thickness == 0.2);
        assert_eq!(set(json!({"depth_collision": {}})), (true, held));
        let (ok, after) = set(json!({"depth_collision": {"thicknes": 1.0}}));
        assert_eq!((ok, after), (false, held));
    }
}
