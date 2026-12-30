//! The staged `.glb` is the exporter's glTF with its buffer inside. It names no image.
use super::super::stage::hook::{self, Step};
use super::super::{glb, relative_to_cwd, stage, Converted, Dependency, Staging};
use crate::gltf::uri;
use crate::ImportError;
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(super) const GLTF: &str = "model.gltf";
const REPORT: &str = "rusty.json";

#[derive(Deserialize)]
struct Report {
    libraries: Vec<PathBuf>,
}

pub(super) fn pack(dir: &Path, to: &Staging) -> Result<Converted, ImportError> {
    let report: Report = serde_json::from_slice(&read(&dir.join(REPORT))?)
        .map_err(|e| failed(&dir.join(REPORT), &e.to_string()))?;
    let mut converted = Converted::default();
    for library in &report.libraries {
        converted
            .depends_on
            .push(Dependency::look(&local(library))?);
    }
    let gltf_path = dir.join(GLTF);
    let mut doc: Value = serde_json::from_slice(&read(&gltf_path)?)
        .map_err(|e| failed(&gltf_path, &e.to_string()))?;
    let bin = buffer(dir, &mut doc)?;
    let json = serde_json::to_vec(&doc).map_err(|e| failed(&gltf_path, &e.to_string()))?;
    hook::io(Step::WriteGltf)
        .and_then(|()| stage::write(&to.glb, &glb::container(json, bin)))
        .map_err(|e| failed(&to.glb, &e.to_string()))?;
    Ok(converted)
}

fn buffer(dir: &Path, doc: &mut Value) -> Result<Vec<u8>, ImportError> {
    let Some(buffers) = doc.get_mut("buffers").and_then(Value::as_array_mut) else {
        return Ok(Vec::new());
    };
    let [buffer] = buffers.as_mut_slice() else {
        let why = format!("{} buffers, where one is expected", buffers.len());
        return Err(failed(&dir.join(GLTF), &why));
    };
    let Some(Value::String(name)) = buffer.as_object_mut().and_then(|b| b.remove("uri")) else {
        return Err(failed(&dir.join(GLTF), "its buffer names no file"));
    };
    let decoded = uri::decode(&name).ok_or_else(|| failed(&dir.join(GLTF), "a bad buffer URI"))?;
    read(&dir.join(decoded))
}

/// `path` relative to the working directory when it lies in it, so a stamp holds on every clone
/// of the project.
fn local(path: &Path) -> PathBuf {
    match relative_to_cwd(path) {
        Some(rel) if !rel.as_os_str().is_empty() => rel,
        _ => path.to_path_buf(),
    }
}

fn read(path: &Path) -> Result<Vec<u8>, ImportError> {
    std::fs::read(path).map_err(|e| failed(path, &e.to_string()))
}

fn failed(path: &Path, why: &str) -> ImportError {
    ImportError::Parse(format!("{}: {why}", path.display()))
}
