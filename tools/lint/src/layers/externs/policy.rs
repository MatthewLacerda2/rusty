pub struct Confined {
    pub krate: &'static str,
    pub within: &'static [&'static str],
}

pub struct Policy {
    pub common: &'static [&'static str],
    pub unscoped: &'static [(&'static str, &'static str)],
    pub confined: &'static [Confined],
    pub display: &'static [&'static str],
}

impl Policy {
    pub fn is_display(&self, krate: &str) -> bool {
        self.display.iter().any(|d| {
            krate == *d
                || krate
                    .strip_prefix(d)
                    .is_some_and(|rest| rest.starts_with('_'))
        })
    }
}

pub const POLICY: Policy = Policy {
    common: &["glam", "log", "serde", "serde_json"],
    unscoped: &[(
        "getrandom",
        "a pin no code uses: names the test build's features so build and test share one graph",
    )],
    confined: &[
        egui("egui"),
        egui("egui_phosphor"),
        egui("egui_wgpu"),
        egui("egui_winit"),
    ],
    display: &["egui", "wgpu"],
};

const fn egui(krate: &'static str) -> Confined {
    Confined {
        krate,
        within: &["src/editor", "src/shell/editor"],
    }
}
