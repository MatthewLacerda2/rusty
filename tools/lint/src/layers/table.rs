pub struct Layer {
    pub module: &'static str,
    pub sim: bool,
    pub deps: &'static [&'static str],
    pub crates: &'static [&'static str],
}

impl Layer {
    const fn uses(self, crates: &'static [&'static str]) -> Self {
        Layer { crates, ..self }
    }
}

const fn sim(module: &'static str, deps: &'static [&'static str]) -> Layer {
    Layer {
        module,
        sim: true,
        deps,
        crates: &[],
    }
}

const fn platform(module: &'static str, deps: &'static [&'static str]) -> Layer {
    Layer {
        module,
        sim: false,
        deps,
        crates: &[],
    }
}

pub const LAYERS: &[Layer] = &[
    sim("core", &[]).uses(&["rustc_hash", "xxhash_rust"]),
    sim("time", &[]),
    // What a level's air is to sound: `audio` and `ai` both read it, so it names neither.
    sim("acoustics", &[]),
    sim("font", &["core"]).uses(&["harfrust", "skrifa"]),
    sim("asset", &["core"]).uses(&[
        "bevy_mikktspace",
        "block_compression",
        "bytemuck",
        "gltf",
        "image",
        "meshopt",
        "symphonia",
        "tobj",
        "ufbx",
    ]),
    sim("snyder", &["core", "font"]).uses(&["image"]),
    sim("shadergen", &["core"]).uses(&["naga", "naga_oil"]),
    sim("components", &["asset", "core", "snyder"]),
    sim("ecs", &["components", "core"]).uses(&["hecs"]),
    sim("audio", &["acoustics", "asset", "components", "core"]).uses(&["kira"]),
    sim(
        "scene",
        &["acoustics", "asset", "components", "core", "ecs"],
    ),
    sim(
        "edit",
        &[
            "asset",
            "components",
            "core",
            "ecs",
            "scene",
            "shadergen",
            "snyder",
        ],
    ),
    // The lightmap bake traces rays through parry (via `rapier3d`); `physics` sits above.
    sim(
        "lighting",
        &["asset", "components", "core", "scene", "snyder"],
    )
    .uses(&["rapier3d"]),
    // Sim: the in-game UI's layout runs headless, a `LateUpdate` system each tick.
    sim(
        "ui",
        &["asset", "components", "core", "ecs", "font", "scene"],
    )
    .uses(&["image"]),
    sim("physics", &["components", "core", "ecs", "scene", "time"]).uses(&["rapier3d"]),
    sim(
        "navigation",
        &["components", "core", "ecs", "physics", "scene"],
    ),
    sim(
        "ai",
        &[
            "acoustics",
            "components",
            "core",
            "navigation",
            "physics",
            "scene",
        ],
    ),
    sim("zimmer", &["core"]),
    // `scripting` and `api` name each other, so they are one module.
    sim(
        "script",
        &[
            "ai",
            "asset",
            "audio",
            "components",
            "core",
            "ecs",
            "edit",
            "lighting",
            "navigation",
            "physics",
            "scene",
            "shadergen",
            "snyder",
            "time",
            "ui",
            "zimmer",
        ],
    )
    .uses(&["mlua"]),
    sim(
        "app",
        &[
            "acoustics",
            "ai",
            "asset",
            "audio",
            "components",
            "core",
            "edit",
            "navigation",
            "physics",
            "scene",
            "script",
            "time",
            "ui",
        ],
    ),
    platform("logging", &["core", "script"]).uses(&["env_logger"]),
    platform("preview", &["asset", "components", "core", "edit", "scene"]),
    platform(
        "gpu",
        &["asset", "components", "core", "scene", "shadergen"],
    )
    .uses(&[
        "ash", "bytemuck", "image", "naga", "naga_oil", "pollster", "wgpu",
    ]),
    platform(
        "uidraw",
        &[
            "asset",
            "components",
            "core",
            "ecs",
            "font",
            "gpu",
            "scene",
            "shadergen",
            "ui",
        ],
    )
    .uses(&["bytemuck", "pollster", "wgpu"]),
    platform(
        "ibl",
        &["asset", "components", "core", "gpu", "scene", "shadergen"],
    )
    .uses(&["block_compression", "bytemuck", "wgpu"]),
    platform(
        "rays",
        &[
            "asset",
            "components",
            "core",
            "gpu",
            "lighting",
            "scene",
            "shadergen",
        ],
    )
    .uses(&["bytemuck", "pollster", "wgpu"]),
    platform(
        "postfx",
        &["asset", "components", "core", "gpu", "scene", "shadergen"],
    )
    .uses(&["bytemuck", "naga_oil", "pollster", "wgpu"]),
    platform(
        "render",
        &[
            "asset",
            "components",
            "core",
            "ecs",
            "gpu",
            "ibl",
            "lighting",
            "physics",
            "postfx",
            "rays",
            "scene",
            "shadergen",
            "ui",
            "uidraw",
        ],
    )
    .uses(&["bytemuck", "image", "naga", "pollster", "wgpu"]),
    platform(
        "dev",
        &[
            "acoustics",
            "app",
            "asset",
            "components",
            "core",
            "edit",
            "ibl",
            "lighting",
            "logging",
            "navigation",
            "physics",
            "preview",
            "rays",
            "render",
            "scene",
            "script",
            "shadergen",
            "time",
        ],
    )
    .uses(&[
        "bytemuck",
        "image",
        "libc",
        "libloading",
        "mlua",
        "pollster",
    ]),
    platform(
        "editor",
        &[
            "asset",
            "audio",
            "components",
            "core",
            "dev",
            "ecs",
            "edit",
            "lighting",
            "navigation",
            "preview",
            "scene",
            "script",
            "shadergen",
            "ui",
        ],
    )
    .uses(&["egui", "egui_phosphor"]),
    platform(
        "shell",
        &[
            "app",
            "asset",
            "audio",
            "core",
            "dev",
            "ecs",
            "edit",
            "editor",
            "logging",
            "navigation",
            "render",
            "scene",
            "script",
            "time",
        ],
    )
    .uses(&[
        "arboard",
        "egui",
        "egui_wgpu",
        "egui_winit",
        "gilrs",
        "image",
        "notify",
        "pollster",
        "smithay_clipboard",
        "wgpu",
        "winit",
    ]),
];
