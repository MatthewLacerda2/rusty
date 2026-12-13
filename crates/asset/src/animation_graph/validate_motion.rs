//! Positions are finite and distinct: two children on one point would split the weight arbitrarily.
//! No cycle check is needed: a tree holds its children by value.

use super::event::check_events;
use super::sync::check_markers;
use super::warp::check_warps;
use super::{AnimationGraph, BlendTree, GraphNode, ParameterDeclaration, MAX_TREE_DEPTH};

impl AnimationGraph {
    pub(super) fn check_motion(&self, node: &GraphNode, problems: &mut Vec<String>) {
        let name = &node.name;
        match (&node.blend_tree, node.clip.is_empty()) {
            (None, true) => problems.push(format!("node '{name}' has an empty clip name")),
            (Some(_), false) => {
                problems.push(format!("node '{name}' has both a clip and a blend tree"))
            }
            _ => {}
        }
        if let Some(tree) = &node.blend_tree {
            let label = format!("node '{name}' blend tree");
            self.check_tree(&label, name, tree, 1, problems);
        }
        let label = format!("node '{name}'");
        if node.blend_tree.is_some() && !node.events.is_empty() {
            problems.push(format!(
                "{label} is a blend tree with events of its own; put them on its children"
            ));
        }
        check_events(&label, &node.events, problems);
        if node.blend_tree.is_some() && !node.sync_markers.is_empty() {
            problems.push(format!(
                "{label} is a blend tree with sync markers of its own; put them on its children"
            ));
        }
        check_markers(&label, &node.sync_markers, problems);
        if node.blend_tree.is_some() && !node.warps.is_empty() {
            problems.push(format!(
                "{label} is a blend tree with warp windows; a warp follows one clip's root"
            ));
        }
        check_warps(&label, &node.warps, problems);
        if node.sync_group.as_deref() == Some("") {
            problems.push(format!("{label} has an empty sync group name"));
        }
    }

    fn check_tree(
        &self,
        label: &str,
        path: &str,
        tree: &BlendTree,
        depth: usize,
        problems: &mut Vec<String>,
    ) {
        for parameter in tree.parameters() {
            if !matches!(
                self.parameters.get(parameter),
                Some(ParameterDeclaration::Float(_))
            ) {
                problems.push(format!(
                    "{label} reads '{parameter}', which is not a declared Float parameter"
                ));
            }
        }
        if tree.is_empty() {
            problems.push(format!("{label} has no children"));
        }
        let points: Vec<[f32; 2]> = tree.children().map(|(_, p)| p).collect();
        if points.iter().flatten().any(|v| !v.is_finite()) {
            problems.push(format!("{label} has a non-finite child position"));
        }
        let duplicated = points
            .iter()
            .enumerate()
            .any(|(i, p)| points[..i].contains(p));
        if duplicated {
            problems.push(format!("{label} has two children at the same position"));
        }
        self.check_children(label, path, tree, depth, problems);
    }

    fn check_children(
        &self,
        label: &str,
        path: &str,
        tree: &BlendTree,
        depth: usize,
        problems: &mut Vec<String>,
    ) {
        for (i, (motion, _)) in tree.children().enumerate() {
            let child = format!("{path}/children[{i}]");
            let has_clip = !motion.clip.is_empty();
            match (&motion.blend_tree, has_clip) {
                (None, false) => problems.push(format!(
                    "{label} child '{child}' has neither a clip nor a blend tree"
                )),
                (Some(_), true) => problems.push(format!(
                    "{label} child '{child}' has both a clip and a blend tree"
                )),
                _ => {}
            }
            if let Some(nested) = &motion.blend_tree {
                let nested_label = format!("blend tree '{child}'");
                if depth >= MAX_TREE_DEPTH {
                    problems.push(format!(
                        "{label} child '{child}' nests trees deeper than {MAX_TREE_DEPTH}"
                    ));
                } else {
                    self.check_tree(&nested_label, &child, nested, depth + 1, problems);
                }
                if !motion.events.is_empty() {
                    problems.push(format!(
                        "{nested_label} has events of its own; put them on its children"
                    ));
                }
                if !motion.sync_markers.is_empty() {
                    problems.push(format!(
                        "{nested_label} has sync markers of its own; put them on its children"
                    ));
                }
            }
            let named = if has_clip { &motion.clip } else { &child };
            let child_label = format!("{label} child '{named}'");
            check_events(&child_label, &motion.events, problems);
            check_markers(&child_label, &motion.sync_markers, problems);
        }
    }
}
