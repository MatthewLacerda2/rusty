use std::path::{absolute, PathBuf};
use std::process::exit;

use rusty::core::project::Access;

const USAGE: &str = "usage: export [--project <dir>] (--out <dir> [--allow-stale-lighting] | --import-only)
       export [--project <dir>] (--bake <scene>... | --bake all [--except <scene>...] | --bake-resume)";

fn main() {
    rusty::init();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    rusty::core::project::answer_help(&args, USAGE);
    let project = rusty::core::project::take_flag(&mut args).unwrap_or_else(|e| usage(&e));
    take_bake(&args, &project);
    let allow_stale_lighting = take_switch(&mut args, rusty::dev::export::lighting::ALLOW_STALE);
    let import = take_switch(&mut args, "--import-only");
    let out = rusty::core::project::take_value(&mut args, "--out").unwrap_or_else(|e| usage(&e));
    rusty::core::project::positionals(&args, 0).unwrap_or_else(|e| usage(&e));
    let out = match (import, out) {
        (true, None) if !allow_stale_lighting => import_only(project),
        (false, Some(out)) => out,
        (true, _) => usage("--import-only takes nothing else"),
        (false, None) => usage("--out <dir>, --import-only or --bake: say which"),
    };
    // Named from the launch directory; opening the project moves it.
    let out = absolute(&out).unwrap_or_else(|_| PathBuf::from(&out));
    // Checked before opening: `open` would fill a stray folder with a skeleton.
    let dir = rusty::core::project::locate(project);
    if let Err(e) = rusty::dev::export::check(&dir, &out) {
        eprintln!("export: {e}");
        exit(1);
    }
    // `Edit`, as the editor opens it: the export needs `project.rusty`, which makes
    // the import cache project-relative and carries the build settings.
    let opened = rusty::core::project::open(&dir, Access::Edit);
    if let Err(e) = opened {
        eprintln!("export: cannot open the project: {e}");
        exit(2);
    }
    match rusty::dev::export::export(&out, allow_stale_lighting) {
        Ok(done) => {
            let sources = match done.sources.len() {
                1 => "1 source".to_string(),
                n => format!("{n} sources"),
            };
            println!(
                "export: wrote {} files to {}; converted and left behind {sources}",
                done.files.len(),
                out.display(),
            );
        }
        Err(e) => {
            eprintln!("export: {e}");
            exit(1);
        }
    }
}

fn take_switch(args: &mut Vec<String>, flag: &str) -> bool {
    let given = args.iter().any(|a| a == flag);
    args.retain(|a| a != flag);
    given
}

/// A command line it cannot read: print `error` and the usage, exit 2.
fn usage(error: &str) -> ! {
    eprintln!("export: {error}\n{USAGE}");
    exit(2);
}

/// Never returns when `args` ask for a bake.
fn take_bake(args: &[String], project: &Option<PathBuf>) {
    match rusty::dev::bake::queue::cli::parse(args) {
        Ok(Some(command)) => bake(project.clone(), command),
        Ok(None) => {}
        Err(e) => usage(&e),
    }
}

fn bake(project: Option<PathBuf>, command: rusty::dev::bake::queue::cli::Command) -> ! {
    let dir = rusty::core::project::locate(project);
    if !rusty::core::project::is_project(&dir) {
        eprintln!("export: {} is not a game project", dir.display());
        exit(2);
    }
    if let Err(e) = rusty::core::project::open(&dir, Access::Run) {
        eprintln!("export: cannot open the project: {e}");
        exit(2);
    }
    exit(rusty::dev::bake::queue::cli::run(command))
}

/// `--import-only`: the project's import cache brought up to date in place.
fn import_only(project: Option<PathBuf>) -> ! {
    let dir = rusty::core::project::locate(project);
    if !rusty::core::project::is_project(&dir) {
        eprintln!("export: {} is not a game project", dir.display());
        exit(2);
    }
    // `Run`: the import cache is the only thing written, no `project.rusty`,
    // `CLAUDE.md` or `.mcp.json`; it lands where a run of the project reads it.
    if let Err(e) = rusty::core::project::open(&dir, Access::Run) {
        eprintln!("export: cannot open the project: {e}");
        exit(2);
    }
    eprintln!("{}", rusty::asset::import::notice(&dir));
    match rusty::dev::export::import(std::path::Path::new(rusty::core::project::ASSETS_DIR)) {
        Ok(done) => {
            let t = &done.textures;
            println!(
                "import: {} model sources up to date, {} cooked models written; {} images \
                 compressed, {} failed (they draw uncompressed)",
                done.sources.len(),
                done.cooked,
                t.encoded,
                t.failed.len(),
            );
            exit(0);
        }
        Err(e) => {
            eprintln!("export: {e}");
            exit(1);
        }
    }
}
