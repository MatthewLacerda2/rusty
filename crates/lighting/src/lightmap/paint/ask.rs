use std::borrow::Borrow;

use rusty_components::MaterialAsset;

use super::super::gather::{Draw, UnreadScene};
use super::sheet::{fit, BUDGET};
use super::{Coat, Drawn, Sheet};

impl UnreadScene {
    /// With what `draw` makes of the slots a surface shader draws, and of those layered with one;
    /// not asked where there is none. `None`: they keep their materials' averages.
    pub fn painted(mut self, draw: impl FnOnce(&[Sheet]) -> Option<Vec<Vec<Drawn>>>) -> Self {
        let (mut places, mut sheets) = (Vec::new(), Vec::new());
        for (m, (mesh, draws)) in self.scene.meshes.iter().zip(&self.draws).enumerate() {
            let mut start = 0;
            for (d, stack) in stacks(draws) {
                let end = stack[0].end;
                if stack.iter().any(Draw::shader) {
                    for (k, draw) in stack.iter().enumerate() {
                        places.push((m, d + k));
                        sheets.push(Sheet::of(mesh, start..end, draw.slot));
                    }
                }
                start = end;
            }
        }
        fit(&mut sheets, BUDGET);
        let drawn = (!sheets.is_empty()).then(|| draw(&sheets)).flatten();
        for (((m, d), sheet), drawn) in places
            .into_iter()
            .zip(sheets)
            .zip(drawn.into_iter().flatten())
        {
            let sides = sheet.sides;
            self.draws[m][d].coat = Some(Coat { sides, drawn });
        }
        self
    }
}

impl<M: Borrow<MaterialAsset>> Draw<M> {
    pub fn shader(&self) -> bool {
        (self.material.as_ref()).is_some_and(|m| m.borrow().shader.is_some())
    }
}

/// Each run's draws, the first's place ahead.
fn stacks<M>(draws: &[Draw<M>]) -> impl Iterator<Item = (usize, &[Draw<M>])> {
    let mut at = 0;
    draws.chunk_by(|_, next| next.layered).map(move |stack| {
        at += stack.len();
        (at - stack.len(), stack)
    })
}
