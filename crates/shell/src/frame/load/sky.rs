use rusty_app::GameWorld;
use rusty_render::Renderer;

/// Reads the sky a script fades to while the old one is drawn: the frame that begins the fade
/// loads nothing.
pub fn load_sky(renderer: &mut Renderer, game: &GameWorld) {
    let mut scene = game.scene().borrow_mut();
    let Some(path) = scene.coming_sky() else {
        return renderer.forget_sky_load();
    };
    if let Some(read) = renderer.load_sky_ahead(path) {
        scene.sky_loaded(read);
    }
}
