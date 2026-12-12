use super::Application;
use crate::settings::backups::BackupSettings;

impl Application {
    /// Rereads the bound file, so a hand edit is seen at the next prune.
    pub fn backup_settings(&mut self) -> BackupSettings {
        self.reread();
        self.backups
    }

    pub fn set_backup_pruning(&mut self, prune: bool) -> Result<(), String> {
        self.reread();
        self.backups.prune = prune;
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use crate::application::Application;
    use crate::project::ProjectFile;

    #[test]
    fn pruning_is_on_by_default_and_switching_it_off_is_kept_in_the_project_file() {
        let dir = rusty_test_support::temp::dir();
        let path = dir.join("project.rusty");
        let mut app = Application::new();
        app.open(&path).unwrap();
        assert!(app.backup_settings().prune);
        app.set_backup_pruning(false).unwrap();
        assert!(!app.backup_settings().prune);
        let file = ProjectFile::read(&path).unwrap().unwrap();
        assert!(!file.backups.prune);
        let mut again = Application::new();
        again.open(&path).unwrap();
        assert!(
            !again.backup_settings().prune,
            "a reopened project keeps it off"
        );
    }
}
