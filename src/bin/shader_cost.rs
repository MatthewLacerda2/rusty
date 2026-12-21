use std::process::exit;

const USAGE: &str = "usage: shader-cost [--shaders <dir>]

Prints one tab-separated row per shader entry point: shader, entry point, SPIR-V
instructions, and the entry function's instructions with its calls inlined.
A shader that fails to compose or write is a `failed` line on stderr.";

fn main() {
    rusty::init();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    rusty::core::project::answer_help(&args, USAGE);
    let dir = rusty::core::project::take_value(&mut args, "--shaders")
        .unwrap_or_else(|e| usage(&e))
        .unwrap_or_else(|| rusty::shadergen::engine_shader_dir().to_string());
    rusty::core::project::positionals(&args, 0).unwrap_or_else(|e| usage(&e));
    match rusty::render::gpu::shader_cost::costs(&dir) {
        Ok((rows, failed)) => {
            for row in rows {
                println!(
                    "{}\t{}\t{}\t{}",
                    row.shader, row.entry, row.instructions, row.inlined
                );
            }
            for line in failed {
                eprintln!("failed\t{line}");
            }
        }
        Err(e) => {
            eprintln!("shader-cost: {dir}: {e}");
            exit(1);
        }
    }
}

fn usage(error: &str) -> ! {
    eprintln!("shader-cost: {error}\n{USAGE}");
    exit(2);
}
