use super::{rehydrate_in, Imports, RehydratedScene, Which};
use rusty_components::{ColliderComponent, ColliderShape, Entity, MeshComponent, SharedMesh};
use rusty_ecs::World;

/// A live mesh is kept only when it is the doc's source, its revision and current on disk:
/// during Play (Stop) or a prefab propagation a model can change on disk unwatched.
fn keeps_mesh(doc: &MeshComponent, live: &MeshComponent, imports: &mut Imports) -> bool {
    doc.same_source(live) && doc.revision == live.revision && imports.current(live)
}

fn keeps_shared(doc: &SharedMesh, live: &SharedMesh, imports: &Imports) -> bool {
    doc.same_source(live) && imports.confirmed(live)
}

impl RehydratedScene {
    pub fn adopting(mut data: crate::serialize::SceneData, live: &mut World) -> Self {
        // Stamped before the lookups, so a model written while they ran is still followed.
        let read_at = rusty_core::fs::written::written_since(u64::MAX).0;
        let mut imports = Imports::default();
        for doc in &mut data.entities {
            adopt_or_rehydrate(live, doc, &mut imports);
        }
        Self {
            data,
            read_at,
            imports,
        }
    }
}

fn unbind(doc: &mut Entity) {
    if let Some(mesh) = &mut doc.mesh {
        mesh.pose_palette.clear();
        mesh.skeleton.bones.clear();
    }
}

/// True when the Mesh was rebuilt, unbound from its bones: the caller then runs
/// `Scene::sync_skeleton` on it.
pub fn adopt_or_rehydrate(world: &mut World, doc: &mut Entity, imports: &mut Imports) -> bool {
    if let Some(mesh) = &mut doc.mesh {
        super::hold_fields(doc.id, mesh);
    }
    if !take_live(world, doc, imports) {
        rehydrate_in(doc, imports);
        return true;
    }
    settle(doc);
    false
}

fn settle(doc: &mut Entity) {
    unbind(doc);
    let mesh_shaped = |c: &&mut ColliderComponent| matches!(c.shape, ColliderShape::Mesh { .. });
    let Some(collider) = doc.collider.as_mut().filter(mesh_shaped) else {
        return;
    };
    let own = doc
        .mesh
        .as_ref()
        .map(|m| m.vertices.iter().map(|v| v.position));
    super::refit_collider(collider, own.and_then(super::bounds_of));
}

fn take_live(world: &mut World, doc: &mut Entity, imports: &mut Imports) -> bool {
    if let Some(mesh) = &mut doc.mesh {
        let Some(mut live) = world.mesh_mut(doc.id) else {
            return false;
        };
        if !keeps_mesh(mesh, &live, imports) {
            return false;
        }
        mesh.adopt_geometry(&mut live);
    }
    restore_collider_meshes(world, doc, imports);
    true
}

fn restore_collider_meshes(world: &mut World, doc: &mut Entity, imports: &mut Imports) {
    let own = doc
        .mesh
        .as_ref()
        .map(|m| m.vertices.iter().map(|v| v.position));
    let own = own.and_then(super::bounds_of);
    let mut rebuilt = false;
    if doc.mesh.is_none() {
        rebuilt |= restore_collider_mesh(world, doc, Which::Kept, imports);
    }
    rebuilt |= restore_collider_mesh(world, doc, Which::Collision, imports);
    // Once both are back: a refit between would size the box to the kept copy alone.
    if let Some(collider) = doc.collider.as_mut().filter(|_| rebuilt) {
        super::refit_collider(collider, own);
    }
}

fn restore_collider_mesh(
    world: &mut World,
    doc: &mut Entity,
    which: Which,
    imports: &mut Imports,
) -> bool {
    let mesh_shaped = |c: &&mut ColliderComponent| matches!(c.shape, ColliderShape::Mesh { .. });
    let Some(collider) = doc.collider.as_mut().filter(mesh_shaped) else {
        return false;
    };
    let Some(shared) = which.of(collider).as_mut() else {
        return false;
    };
    if let Some(mut live) = world.collider_mut(doc.id) {
        if let Some(live) = which
            .of(&mut live)
            .as_mut()
            .filter(|l| keeps_shared(shared, l, imports))
        {
            shared.adopt_geometry(live);
            return false;
        }
    }
    super::collider::rebuild(doc.id, collider, which, imports);
    true
}
