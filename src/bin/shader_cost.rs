use std::process::exit;

const USAGE: &str = "usage: shader-cost [--shaders <dir>]

Prints one tab-separated row per shader entry point: shader, entry point, SPIR-V
instructions, and the entry function's instructions with its calls inlined.
A shader that fails to compose or write is a `failed<TAB>shader<TAB>reason` line on stdout
(the exit status stays 0: the caller decides whether a failure matters).";

fn main() {
    rusty::init();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    rusty::core::project::answer_help(&args, USAGE);
    let dir = rusty::core::project::take_value(&mut args, "--shaders")
        .unwrap_or_else(|e| usage(&e))
        .unwrap_or_else(|| rusty::shadergen::engine_shader_dir().to_string());
    rusty::core::project::positionals(&args, 0).unwrap_or_else(|e| usage(&e));
    let (rows, failed) = rusty::render::gpu::shader_cost::costs(&dir);
    for row in rows {
        println!(
            "{}\t{}\t{}\t{}",
            row.shader, row.entry, row.instructions, row.inlined
        );
    }
    for (shader, why) in failed {
        println!(
            "failed\t{shader}\t{}",
            why.split_whitespace().collect::<Vec<_>>().join(" ")
        );
    }
}

fn usage(error: &str) -> ! {
    eprintln!("shader-cost: {error}\n{USAGE}");
    exit(2);
}
