use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{is_project, moves, root, CACHE_DIR};

const PIPELINES: &str = "pipelines";

/// The user's cache folder for rusty (`$XDG_CACHE_HOME/rusty`, else `~/.cache/rusty`).
pub fn user_cache() -> Option<PathBuf> {
    user_cache_from(|name| std::env::var_os(name))
}

fn user_cache_from(var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| var(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = set("XDG_CACHE_HOME").or_else(|| set("HOME").map(|h| h.join(".cache")))?;
    Some(base.join("rusty"))
}

/// Where the open project keeps the renderer's compiled pipelines, and the shapes it made for
/// plants; `None` with no project open.
pub fn pipelines_folder() -> Option<PathBuf> {
    pipelines_of(&root(), moves())
}

fn pipelines_of(root: &Path, moves: u64) -> Option<PathBuf> {
    (moves > 0 && is_project(root)).then(|| root.join(CACHE_DIR).join(PIPELINES))
}

/// Whether `rel`, a path in a project, is a file of that folder: what this machine's driver gave,
/// other bytes on every run, so never part of what the project holds.
pub fn in_pipelines_folder(rel: &Path) -> bool {
    rel.starts_with(Path::new(CACHE_DIR).join(PIPELINES))
}

/// Where a game keeps them on a player's machine, whose install may be read-only; `None` names
/// what runs before any project is open.
pub fn game_pipelines_folder(game: Option<&str>) -> Option<PathBuf> {
    Some(game_folder(&user_cache()?, game))
}

fn game_folder(cache: &Path, game: Option<&str>) -> PathBuf {
    let pipelines = cache.join(PIPELINES);
    let Some(game) = game else {
        return pipelines;
    };
    let kept = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.');
    let name: String = (game.chars())
        .map(|c| if kept(c) { c } else { '-' })
        .collect();
    let name = name.trim_matches(['.', ' ']);
    pipelines.join(if name.is_empty() { "game" } else { name })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_cache_follows_xdg_then_home() {
        let from = |vars: &[(&str, &str)]| {
            user_cache_from(|name| {
                let (_, value) = vars.iter().find(|(n, _)| *n == name)?;
                Some(value.into())
            })
        };
        assert_eq!(from(&[]), None);
        let home = from(&[("HOME", "/home/u"), ("XDG_CACHE_HOME", "")]);
        assert_eq!(home, Some("/home/u/.cache/rusty".into()));
        let xdg = from(&[("HOME", "/home/u"), ("XDG_CACHE_HOME", "/x")]);
        assert_eq!(xdg, Some("/x/rusty".into()));
    }

    #[test]
    fn a_games_name_stays_one_folder_under_the_cache() {
        let at = |game| game_folder(Path::new("/c"), game);
        assert_eq!(at(None), Path::new("/c/pipelines"));
        let named = at(Some("Dust: Night"));
        assert_eq!(named, Path::new("/c/pipelines/Dust- Night"));
        assert_eq!(at(Some("../../etc")), Path::new("/c/pipelines/-..-etc"));
        assert_eq!(at(Some("..")), Path::new("/c/pipelines/game"));
        assert_eq!(at(Some("")), Path::new("/c/pipelines/game"));
    }

    #[test]
    fn only_an_opened_project_keeps_its_pipelines() {
        let root = rusty_test_support::temp::dir();
        assert_eq!(pipelines_of(&root, 1), None, "no project");
        std::fs::create_dir(root.join(crate::project::ASSETS_DIR)).unwrap();
        assert_eq!(pipelines_of(&root, 0), None, "never opened");
        let kept = Some(root.join("cache/pipelines"));
        assert_eq!(pipelines_of(&root, 1), kept);
    }
}
