#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Authored,
    BakeOutput,
    Entities,
    Selection,
    Runtime,
    EditRuntime,
    /// Written by the host every frame.
    Frame,
    Identity,
    /// The engine's last disk read or write.
    DiskRecord,
    /// The meshes' write-log stamp; every applied document re-stamps it.
    Follow,
    /// Whether an edit landed since the editor looked (`scene::edits`).
    Edits,
    /// Edit mode's request of the next frame; dropped by Play, Stop, any load.
    Request,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle {
    Save,
    Stop,
    Load,
    PlayLoad,
}

impl Lifecycle {
    pub const ALL: [Lifecycle; 4] = [Self::Save, Self::Stop, Self::Load, Self::PlayLoad];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Back,
    Gone,
    Left,
    Free,
}

impl Class {
    pub fn owes(self, lifecycle: Lifecycle) -> Outcome {
        use Lifecycle::{Load, PlayLoad, Save, Stop};
        use Outcome::{Back, Free, Gone, Left};
        match (self, lifecycle) {
            (Self::Authored | Self::Entities | Self::BakeOutput | Self::Selection, Save | Stop) => {
                Back
            }
            (Self::Runtime, Save | Stop) => Gone,
            (Self::Runtime, Load) => Free,
            (Self::Runtime | Self::Frame | Self::DiskRecord, PlayLoad) => Left,
            (Self::EditRuntime | Self::Identity | Self::DiskRecord, Save) => Gone,
            (Self::EditRuntime | Self::Identity | Self::DiskRecord, Stop) => Back,
            (Self::Frame, Save) => Gone,
            (Self::Frame, Stop | Load) => Left,
            (Self::Follow, Save) => Gone,
            (Self::Follow, Stop | Load | PlayLoad) => Free,
            (Self::Edits | Self::Request, Save | Stop) => Gone,
            (_, Load | PlayLoad) => Gone,
        }
    }

    pub fn saved(self) -> bool {
        self.owes(Lifecycle::Save) == Outcome::Back
    }
}

/// A load drops every entry keyed by an old entity, even of a class it leaves be: the incoming
/// scene's ids are its own, so an old id may name an unrelated incoming entity.
pub fn promise(class: Class, keyed: Keyed, lifecycle: Lifecycle) -> Outcome {
    let owed = class.owes(lifecycle);
    match (keyed, lifecycle) {
        (Keyed::Dropped, Lifecycle::PlayLoad) => Outcome::Gone,
        (Keyed::Dropped, Lifecycle::Load) if owed == Outcome::Left => Outcome::Gone,
        _ => owed,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyed {
    No,
    /// Dropped by the despawn door with its entity.
    Dropped,
    /// Checked against a fingerprint on use: a despawn or Play load leaves it.
    Checked,
}

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub name: &'static str,
    pub class: Class,
    pub keyed: Keyed,
    pub saved_as: &'static [&'static str],
}

impl Field {
    pub fn document_names(&self) -> Vec<&'static str> {
        match (self.class.saved(), self.saved_as) {
            (false, _) => Vec::new(),
            (true, []) => vec![self.name],
            (true, names) => names.to_vec(),
        }
    }
}
