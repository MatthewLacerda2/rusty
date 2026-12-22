use super::Application;

/// For comparing the two ray paths in a running scene: never saved, and no quality setting.
impl Application {
    /// `None` until set: the renderer then keeps the switch it was started with.
    pub fn hardware_rays(&self) -> Option<bool> {
        self.hardware_rays
    }

    pub fn set_hardware_rays(&mut self, on: bool) {
        self.hardware_rays = Some(on);
    }
}
