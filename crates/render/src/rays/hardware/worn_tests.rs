use super::Worn;
use crate::rays::mesh::{face, Runs};
use crate::scene::MeshHandle;

#[test]
fn a_structure_holds_each_triangle_once_for_each_side_it_is_drawn_from() {
    let runs = Runs {
        spans: vec![(1, 1), (1, 0), (1, 2)],
        count: 3,
    };
    let of = |faces: &[u32]| Worn::of(MeshHandle(0), &runs, faces);
    let corners = |faces: &[u32]| of(faces).corners(&runs);
    let (f, k, b, s) = (face::FRONT, face::BACK, face::BOTH, face::SKIP);
    let record = 5 << face::RECORD_SHIFT;
    assert_eq!(of(&[f, f, f]), of(&[f | record, f, f, b]), "one structure");
    assert_ne!(
        of(&[f, f, f]),
        of(&[f, f]),
        "a run past the slots is hidden"
    );
    assert_eq!(
        corners(&[b, f, s]),
        [vec![0, 1, 2, 3, 4, 5], vec![0, 0, 0, 3, 5, 4]]
    );
    assert_eq!(
        corners(&[s, k, k]),
        [vec![0, 0, 0], vec![0, 2, 1, 3, 3, 3, 6, 8, 7]]
    );
    assert_eq!(corners(&[f, s]), [vec![0, 0, 0, 3, 4, 5], vec![]]);
}
