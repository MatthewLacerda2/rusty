//! A matrix cell: a fresh headless edit-mode session and its own scene files.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use rusty::dev::session::Session;
use rusty::scene::Scene;

/// What a matrix does inside each Play an event runs, before the event's own work.
pub(super) type DuringPlay = Rc<dyn Fn(&mut Cell) -> Result<(), String>>;

pub struct Cell {
    session: Session,
    dir: PathBuf,
    pub(super) during_play: Option<DuringPlay>,
}

impl Cell {
    pub(super) fn new(index: usize) -> Self {
        let dir = crate::temp::dir().join(format!("cell{index}"));
        std::fs::create_dir_all(&dir).expect("the cell's folder");
        let mut extra = Scene::new();
        extra.add_entity("lifecycle additive".to_string());
        let extra_path = dir.join("additive.scene");
        rusty::edit::save_to_file(&extra, &extra_path.to_string_lossy()).expect("additive scene");
        let session = Session::new("").expect("session boots in edit mode");
        Self {
            session,
            dir,
            during_play: None,
        }
    }

    /// The cell's own folder, for the files a setup writes.
    pub fn dir(&self) -> &std::path::Path {
        &self.dir
    }

    pub fn scene(&self) -> &Rc<RefCell<Scene>> {
        self.session.world().scene()
    }

    /// Reads without stepping the session.
    pub fn eval(&self, line: &str) -> Result<String, String> {
        self.session.eval(line)
    }

    /// As the MCP sends a command: then the paused frame that takes Play/Stop requests.
    pub fn run(&mut self, line: &str) -> Result<String, String> {
        let out = self.session.command(line);
        self.session.take_warnings();
        out.map_err(|e| format!("`{line}`: {e}"))
    }

    pub(super) fn expect(&mut self, line: &str, want: &str, what: &str) -> Result<(), String> {
        match self.run(line)? {
            got if got == want => Ok(()),
            got => Err(format!("{what}: `{line}` gave {got}, not {want}")),
        }
    }

    /// Stops whatever `during` returned.
    pub(super) fn play(
        &mut self,
        during: impl FnOnce(&mut Self) -> Result<(), String>,
    ) -> Result<(), String> {
        self.run("Time.Pause()")?;
        self.run("Editor.EnterPlay()")?;
        self.expect("Editor.IsPlaying()", "true", "Play began")?;
        let entered = match self.during_play.clone() {
            Some(run) => run(self),
            None => Ok(()),
        };
        let during = entered.and_then(|()| during(self));
        self.run("Editor.ExitPlay()")?;
        self.run("Time.Resume()")?;
        during?;
        self.expect("Editor.IsPlaying()", "false", "Play stopped")
    }

    /// Whether it was on.
    pub(super) fn floating_origin(&self, on: bool) -> bool {
        let mut app = self.session.world().resources.application.borrow_mut();
        let mut settings = app.settings();
        let was = settings.floating_origin.enabled;
        settings.floating_origin.enabled = on;
        app.run_with(settings);
        was
    }

    pub(super) fn save(&mut self) -> Result<(), String> {
        let path = self.lua_path();
        self.run(&format!("Scene.Save({path})")).map(drop)
    }

    /// As Lua string literals.
    pub(super) fn lua_path(&self) -> String {
        format!("{:?}", self.dir.join("main.scene").to_string_lossy())
    }

    pub(super) fn additive_path(&self) -> String {
        format!("{:?}", self.dir.join("additive.scene").to_string_lossy())
    }
}
