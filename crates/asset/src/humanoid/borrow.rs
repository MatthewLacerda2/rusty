//! A model's borrowed clips: each `clips_from` model's clips, retargeted onto every
//! skinned sub-mesh of the importing model.

use std::path::Path;

use super::{retarget, BoneMap, HumanoidSettings};
use crate::anim_data::AnimationClip;
use crate::mesh_data::{ImportedAsset, SkinData};
use crate::ImportError;

pub struct Source {
    pub path: String,
    pub skin: SkinData,
    pub map: BoneMap,
    pub clips: Vec<AnimationClip>,
}

/// Named after the source file, as Unity names a take.
// sorted: a set of names, matched exactly
const GENERIC_TAKES: &[&str] = &["Animation", "Take 001", "mixamo.com"];

impl Source {
    /// `rig`: a rig-only file's skeleton.
    pub fn of(
        path: &str,
        asset: ImportedAsset,
        settings: &HumanoidSettings,
        rig: impl FnOnce() -> Option<(SkinData, Vec<AnimationClip>)>,
    ) -> Option<Self> {
        let skinned = (asset.sub_meshes.into_iter())
            .find(|s| s.skin.is_some() && !s.clips.is_empty())
            .and_then(|s| Some((s.skin?, s.clips)));
        let (skin, clips) = skinned.or_else(rig)?;
        let map = BoneMap::resolve(&skin, settings);
        warn_problems(path, &map);
        if let Some(lost) = root_travel_lost(&skin, &map, &clips) {
            log::warn!("[Asset] {path}: {lost}");
        }
        let clips = clips.into_iter().map(|c| named_for(c, path)).collect();
        Some(Self {
            path: path.to_string(),
            skin,
            map,
            clips,
        })
    }
}

fn named_for(mut clip: AnimationClip, path: &str) -> AnimationClip {
    if GENERIC_TAKES.contains(&clip.name.as_str()) {
        if let Some(stem) = Path::new(path).file_stem() {
            clip.name = stem.to_string_lossy().into_owned();
        }
    }
    clip
}

/// `load` reads a source model with its own settings, never its own borrowed clips, so two
/// models borrowing from each other end there. A clip name the sub-mesh already has is
/// skipped: its own clips and earlier sources win.
pub fn borrow_clips(
    path: &Path,
    asset: &mut ImportedAsset,
    settings: &HumanoidSettings,
    load: impl Fn(&str) -> Result<Option<Source>, ImportError>,
) {
    if settings.clips_from.is_empty() {
        return;
    }
    let shown = path.display().to_string();
    let sources: Vec<Source> = (settings.clips_from.iter())
        .filter_map(|from| match load(from) {
            Ok(Some(source)) => Some(source),
            Ok(None) => {
                log::warn!(
                    "[Asset] {shown}: '{from}' has no animated skeleton to borrow clips from"
                );
                None
            }
            Err(e) => {
                log::warn!("[Asset] {shown}: cannot borrow clips from '{from}': {e}");
                None
            }
        })
        .collect();
    let mut warned = false;
    for sub in &mut asset.sub_meshes {
        let Some(skin) = &sub.skin else { continue };
        let map = BoneMap::resolve(skin, settings);
        if !warned {
            warn_problems(&shown, &map);
            warned = true;
        }
        for source in &sources {
            if !source.map.shares_any(&map) {
                log::warn!(
                    "[Asset] {shown}: no humanoid bone of '{}' maps onto this rig; its clips are left out",
                    source.path
                );
                continue;
            }
            for clip in &source.clips {
                if sub.clips.iter().any(|c| c.name == clip.name) {
                    log::warn!(
                        "[Asset] {shown}: clip '{}' from '{}' skipped: the model already has one of that name",
                        clip.name,
                        source.path
                    );
                    continue;
                }
                let moved = retarget(clip, (&source.skin, &source.map), (skin, &map));
                sub.clips.push(moved);
            }
        }
    }
}

/// A joint above the hips (a UE-style `root`) carrying travel is lost: the retarget moves
/// only the hips.
pub(crate) fn root_travel_lost(
    skin: &SkinData,
    map: &BoneMap,
    clips: &[AnimationClip],
) -> Option<String> {
    let mut up = skin.parents.get(map.slot("Hips")?).copied().flatten();
    // Bounded by the joint count, so a malformed parent loop ends.
    for _ in 0..skin.parents.len() {
        let joint = up?;
        let moving = clips.iter().find(|c| {
            (c.tracks.get(joint))
                .is_some_and(|t| t.translation.values.windows(2).any(|w| w[0] != w[1]))
        });
        if let Some(clip) = moving {
            return Some(format!(
                "'{}' above the hips moves in clip '{}': a borrowed clip carries only the hips' travel, so it plays in place (key the travel on the hips)",
                skin.name(joint),
                clip.name
            ));
        }
        up = skin.parents.get(joint).copied().flatten();
    }
    None
}

fn warn_problems(path: &str, map: &BoneMap) {
    if !map.problems.is_empty() {
        log::warn!("[Asset] {path}: humanoid map: {}", map.problems.join("; "));
    }
}
