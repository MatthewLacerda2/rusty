use std::io::{self, BufReader};
use std::process::exit;

use rusty::dev::mcp::call_log::{CallLog, Mode};
use rusty::dev::mcp::{self, attach::SocketClient, embed::Embedded, EvalBackend};
use rusty::dev::session::{self, Session};

const USAGE: &str = "usage: session-mcp [--project <dir>] [<scene>|--empty]
       session-mcp --attach [<addr>]
  (no scene)       embed: boot the project's boot scene
  <scene>          embed: boot this scene
  --empty          embed: start from an empty scene
  --project <dir>  embed: the game project (default ./project)
  --attach [<addr>]  forward to a running window's command socket instead
  -h, --help       print this and exit
Speaks MCP (newline-delimited JSON-RPC 2.0) on stdin/stdout; see docs/mcp.md.";

fn main() {
    rusty::init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    rusty::core::project::answer_help(&args, USAGE);

    // Pick the backend: `--attach [<addr>]` forwards to a running window's socket;
    // otherwise boot an in-process headless world (honouring `--project` / scene args).
    let (backend, mode): (Box<dyn EvalBackend>, Mode) = match attach_address(&args) {
        Some(addr) => (Box::new(SocketClient::new(addr)), Mode::Attach),
        None => (
            Box::new(Embedded::new(boot_embedded(&args))),
            Mode::Headless,
        ),
    };

    let stdin = io::stdin();
    let stdout = io::stdout();
    if let Err(e) = mcp::serve(
        backend.as_ref(),
        BufReader::new(stdin.lock()),
        stdout.lock(),
        &CallLog::new(mode),
    ) {
        eprintln!("session-mcp: stdio error: {}", e);
        exit(2);
    }
}

/// Parse the `--attach [<addr>]` flag. `None` means embed mode; `Some(None)` is
/// `--attach` with no address (use the default socket); `Some(Some(addr))` is an
/// explicit override. A token starting with `--` after `--attach` is the next flag,
/// not the address, and is refused: attaching takes nothing else.
fn attach_address(args: &[String]) -> Option<Option<String>> {
    let pos = args.iter().position(|a| a == "--attach")?;
    let addr = args.get(pos + 1).filter(|a| !a.starts_with("--")).cloned();
    let taken = pos + 1 + usize::from(addr.is_some());
    let rest: Vec<String> = [&args[..pos], &args[taken..]].concat();
    if let Err(e) = rusty::core::project::positionals(&rest, 0) {
        usage(&format!("{e} (--attach takes only an address)"));
    }
    Some(addr)
}

/// Boot the in-process embed-mode session, exiting the process on failure.
fn boot_embedded(args: &[String]) -> Session {
    let (boot_scene, project) = session::boot_from_args(args).unwrap_or_else(|e| usage(&e));
    match Session::boot(&boot_scene, project) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("session-mcp: failed to start: {}", e);
            exit(2);
        }
    }
}

/// A command line it cannot read: print `error` and the usage, exit 2.
fn usage(error: &str) -> ! {
    eprintln!("session-mcp: {error}\n{USAGE}");
    exit(2);
}
