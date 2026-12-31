use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

use super::frame::FrameClock;
use super::{settings, Shell};
use rusty_app::GameWorld;
use rusty_core::input::keymap::{Keymap, KEYBINDINGS_KEY, KEYBINDINGS_NAMESPACE};
use rusty_core::input::InputState;
use rusty_core::project::{self, BootPlan};
use rusty_core::settings::video::VideoSettings;
use rusty_navigation::NavigationGraph;
use rusty_render::{PixelSize, Renderer};
use rusty_scene::Scene;
use rusty_script::scripting::ConsoleLogs;

/// The project tree an asset refresh sweeps (Unity's `Assets/`).
pub const ASSET_ROOT: &str = rusty_core::project::ASSETS_DIR;

pub fn refresh_assets() -> rusty_asset::audio::Refresh {
    rusty_asset::audio::refresh(std::path::Path::new(ASSET_ROOT))
}

/// `maximized` fills the screen (winit maximizes; never native fullscreen); `size` is then
/// what the window returns to.
fn window_attributes(
    title: &str,
    app_id: Option<&str>,
    (width, height): (u32, u32),
    maximized: bool,
) -> winit::window::WindowAttributes {
    let attributes = Window::default_attributes()
        .with_title(title)
        .with_inner_size(winit::dpi::PhysicalSize::new(width, height))
        .with_maximized(maximized);
    #[cfg(target_os = "linux")]
    let attributes = match app_id {
        // One name sets both Wayland's `app_id` and X11's `WM_CLASS`.
        Some(id) => {
            winit::platform::wayland::WindowAttributesExtWayland::with_name(attributes, id, id)
        }
        None => attributes,
    };
    #[cfg(not(target_os = "linux"))]
    let _ = app_id;
    attributes
}

pub fn create_window(
    event_loop: &ActiveEventLoop,
    title: &str,
    app_id: Option<&str>,
    size: (u32, u32),
    maximized: bool,
) -> Arc<Window> {
    Arc::new(
        event_loop
            .create_window(window_attributes(title, app_id, size, maximized))
            .expect("the OS refused to create a window"),
    )
}

/// The player writes nothing into its install.
pub(crate) fn pipelines_folder(host: super::frame::Host, title: &str) -> Option<PathBuf> {
    match host {
        super::frame::Host::Player => project::game_pipelines_folder(Some(title)),
        super::frame::Host::Editor => project::pipelines_folder(),
    }
}

pub fn init_renderer(window: &Arc<winit::window::Window>, pipelines: Option<PathBuf>) -> Renderer {
    let size = pixel_size(window.inner_size());
    match pollster::block_on(Renderer::new(Arc::clone(window), size, pipelines)) {
        Ok(r) => r,
        Err(err) => {
            eprintln!("[Engine] Could not initialize the renderer: {err}");
            eprintln!("[Engine] No compatible GPU is available — exiting.");
            std::process::exit(1);
        }
    }
}

/// winit's physical size as the renderer's own [`PixelSize`]: render never names
/// winit, so the shell converts at the boundary.
pub fn pixel_size(size: winit::dpi::PhysicalSize<u32>) -> PixelSize {
    PixelSize::new(size.width, size.height)
}

pub fn load_game(plan: &BootPlan) -> GameWorld {
    let scene = Rc::new(RefCell::new(Scene::new()));
    let console = Rc::new(RefCell::new(ConsoleLogs::new()));
    let loaded = rusty_app::load_boot_scene(
        &mut scene.borrow_mut(),
        &mut console.borrow_mut(),
        plan,
        true,
    );
    // Baked over the scene's own bounds — the same path the headless harness takes.
    let nav = Rc::new(RefCell::new(NavigationGraph::from_scene(&scene.borrow())));
    let input = Rc::new(RefCell::new(InputState::new()));
    let mut game = GameWorld::new(scene, input, nav, console);
    game.set_scene_loader(Box::new(super::frame::load::worker::Threaded::warming()));
    game.read_skies_ahead();
    #[cfg(feature = "dev")]
    {
        rusty_dev::stats::install(&mut game);
        rusty_dev::lua_surface::install_api();
        rusty_dev::demo::record_project(&mut game);
    }
    // Only a scene that parsed names the file, so a Save of the empty fallback never
    // overwrites an unparsable one.
    if let Some(path) = loaded {
        *game.script_manager().scene_path_cell().borrow_mut() = Some(path);
    }

    let opened = game
        .resources
        .storage
        .borrow_mut()
        .open(rusty_core::storage::DEFAULT_STORAGE_PATH);
    if let Err(err) = opened {
        game.console()
            .borrow_mut()
            .error(format!("Failed to load storage: {err}"));
    }
    game
}

fn init_audio(game: &GameWorld) {
    match rusty_audio::KiraBackend::open() {
        Some(backend) => game
            .resources
            .audio
            .borrow_mut()
            .set_backend(Box::new(backend)),
        None => game
            .console()
            .borrow_mut()
            .info("No audio device available — running silent.".to_string()),
    }
}

fn load_keymap(game: &GameWorld) -> Keymap {
    let storage = game.resources.storage.borrow();
    match storage.get(KEYBINDINGS_NAMESPACE, KEYBINDINGS_KEY) {
        Some(blob) => Keymap::from_json(&blob),
        None => Keymap::new(),
    }
}

impl Shell {
    pub fn new(
        window: Arc<winit::window::Window>,
        renderer: Renderer,
        game: &GameWorld,
        video_defaults: VideoSettings,
    ) -> Self {
        init_audio(game);
        let mut shell = Self {
            clipboard: super::input::clipboard_source::OsClipboard::open(&window),
            window,
            renderer,
            clock: FrameClock::new(Instant::now()),
            ticks: Default::default(),
            pacer: Default::default(),
            keymap: load_keymap(game),
            applied_video: VideoSettings::default(),
            cursor: super::input::CursorPolicy::default(),
            pad_source: super::input::pad_source::GilrsSource::open(),
            pads: super::input::pads::PadPump::default(),
            modifiers: winit::keyboard::ModifiersState::empty(),
            window_focused: true,
            #[cfg(feature = "dev")]
            cmd_channel: rusty_dev::command_channel::CommandChannel::start(game.console()),
            #[cfg(feature = "dev")]
            frame_log: None,
        };
        settings::load(&mut shell, game, video_defaults);
        shell
    }
}

#[cfg(test)]
mod tests {
    use super::{pipelines_folder, window_attributes};
    use crate::frame::Host;

    #[test]
    fn a_game_keeps_its_pipelines_out_of_its_install_and_the_editor_in_its_project() {
        let game = pipelines_folder(Host::Player, "Arena");
        assert_eq!(
            game,
            rusty_core::project::game_pipelines_folder(Some("Arena"))
        );
        let project = rusty_core::project::pipelines_folder();
        assert_eq!(pipelines_folder(Host::Editor, "Arena"), project);
        assert_ne!(game, project);
    }

    #[test]
    fn only_a_maximized_request_maximizes_the_window() {
        assert!(window_attributes("editor", None, (1280, 720), true).maximized);
        assert!(!window_attributes("player", None, (1280, 720), false).maximized);
    }
}
