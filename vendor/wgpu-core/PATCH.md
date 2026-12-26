# wgpu-core, patched

`wgpu` validates and records through `wgpu-core`. This is that crate (version `30.0.2`,
as crates.io publishes it, without its `Cargo.lock` and `Cargo.toml.orig`), patched so
that a top ray tracing structure lists each mesh's structure once, however many
instances name it. The root `Cargo.toml`'s `[patch.crates-io]` points `wgpu-core` here,
`fuzz/Cargo.toml`'s too; the workspace excludes this folder.

Stock 30 pushes one entry to `TlasBuild::dependencies` for each *instance*. For each use
of the top in a submit, `validate_acceleration_structure_actions` walks them all and
`set_acceleration_structure_dependencies` walks them again, to fill a list Vulkan's
wgpu-hal ignores. A world of 50,000 objects paid over a millisecond a frame for it.

The patch is in `src/command/ray_tracing.rs` only, each change marked `rusty`:

- `build_acceleration_structures` keeps a set of the structures it has met
  (`seen_dependencies`), and pushes to `dependencies` and to the command buffer's
  tracker only the first time it meets one. What is checked an instance is still
  checked for each, and `instance_count` is counted apart, so the structure built is
  the same.
- `Trackable` joins the imports, for `tracker_index`.

**When it can go**: wgpu 31 does the same, under the same names. Move to it once
`egui-wgpu` and `naga_oil` ask for wgpu 31 (`wgpu`, `naga`, `naga_oil` and `egui-wgpu`
upgrade as a unit), then delete this folder and both `[patch.crates-io]` lines.

**On a wgpu 30 patch release**: copy the new crate's `Cargo.toml`, `build.rs`, `src/` and
licences here and re-apply the `rusty` changes. Until the version here is the one
the lock asks for, `make rules` fails (`patch-unused`). The test that fails without the
patch is `rays::hardware::submit_gpu_tests` in `crates/render`, on an adapter with ray
queries.
