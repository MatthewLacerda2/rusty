//! A backup folder is its scene's path with `%` and `/` escaped; `untitled` for none.

const UNTITLED: &str = "untitled";

pub fn folder_name(scene: Option<&str>) -> String {
    let Some(scene) = scene else {
        return UNTITLED.to_string();
    };
    let scene = scene.strip_prefix("./").unwrap_or(scene);
    scene.replace('%', "%25").replace('/', "%2F")
}

pub fn scene_of(folder: &str) -> Option<Option<String>> {
    if folder == UNTITLED {
        return Some(None);
    }
    let mut scene = String::new();
    let mut rest = folder;
    while let Some(at) = rest.find('%') {
        scene.push_str(&rest[..at]);
        let code = rest.get(at..at + 3)?;
        scene.push(match code {
            "%2F" => '/',
            "%25" => '%',
            _ => return None,
        });
        rest = &rest[at + 3..];
    }
    scene.push_str(rest);
    (!scene.is_empty()).then_some(Some(scene))
}
