use super::declared::{self, ChainStep};
use super::textures::PlacedTexture;
use super::{Composite, EffectCx, Grade, GradeCx, History, HistoryCx, Pass, PostEffect};
use super::{Redraw, ScenePass, OWN_EFFECTS};
use rusty_gpu::graph::{Access, FrameResource};

pub(crate) struct Placed<F: 'static> {
    pub effect: &'static PostEffect,
    pub function: &'static F,
    pub offset: usize,
}

/// Every post effect, this crate's and those registered from above, by name, and what the chain
/// runs and binds for them. Built once: a `PostFx` and a `GradeBake` keep it.
pub struct Effects {
    rows: Vec<&'static PostEffect>,
    composite: Vec<Placed<Composite>>,
    grade: Vec<Placed<Grade>>,
    textures: Vec<PlacedTexture>,
    scene: Vec<ScenePass>,
    ldr: Vec<&'static Pass>,
    redraws: Vec<(u16, &'static str, Redraw)>,
    chain: Vec<ChainStep>,
    reads: Vec<FrameResource>,
    writes: Vec<FrameResource>,
}

impl Effects {
    /// `above`: the effects a crate above this one draws.
    pub(crate) fn with(above: &'static [PostEffect]) -> Self {
        let mut rows: Vec<_> = OWN_EFFECTS.iter().chain(above).collect();
        rows.sort_by_key(|e| e.name);
        let composite = composite_layout(&rows);
        let scene = sorted(&rows, false);
        let chain = declared::chain(&rows);
        let (reads, writes) = declared::union(&chain);
        Self {
            grade: grade_layout(&rows),
            textures: PlacedTexture::all(&composite),
            composite,
            redraws: redraws(&scene),
            scene: scene.iter().filter_map(|(_, p)| p.scene()).collect(),
            ldr: sorted(&rows, true).into_iter().map(|(_, p)| p).collect(),
            chain,
            reads,
            writes,
            rows,
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &'static PostEffect> + '_ {
        self.rows.iter().copied()
    }

    pub(crate) fn composite(&self) -> &[Placed<Composite>] {
        &self.composite
    }

    pub(crate) fn grade(&self) -> &[Placed<Grade>] {
        &self.grade
    }

    pub(crate) fn textures(&self) -> &[PlacedTexture] {
        &self.textures
    }

    pub(crate) fn scene_passes(&self) -> &[ScenePass] {
        &self.scene
    }

    pub(crate) fn ldr_passes(&self) -> &[&'static Pass] {
        &self.ldr
    }

    /// The scene passes that redraw its colour, in their order.
    pub(crate) fn redraws(&self) -> &[(u16, &'static str, Redraw)] {
        &self.redraws
    }

    /// The chain's steps, in the order `post_fx` runs them.
    pub(crate) fn chain(&self) -> &[ChainStep] {
        &self.chain
    }

    /// Every read no earlier step of the chain wrote, and every write.
    pub(crate) fn access(&'static self) -> Access {
        Access {
            reads: &self.reads,
            writes: &self.writes,
            uploads: &[],
        }
    }

    pub(crate) fn read_history(&self, cx: &HistoryCx) -> bool {
        self.iter()
            .any(|e| matches!(e.history, History::Reads(runs) if runs(cx)))
    }

    pub(crate) fn composite_slots_len(&self) -> usize {
        span(&self.composite, |c| c.slots)
    }

    pub(crate) fn grade_slots_len(&self) -> usize {
        span(&self.grade, |g| g.slots)
    }

    pub(crate) fn composite_slots(&self, cx: &EffectCx) -> Vec<[f32; 4]> {
        let mut slots = vec![[0.0; 4]; self.composite_slots_len()];
        for p in &self.composite {
            let f = p.function;
            (f.pack)(cx, &mut slots[p.offset..p.offset + f.slots]);
        }
        slots
    }

    pub(crate) fn grade_slots(&self, cx: &GradeCx) -> Vec<[f32; 4]> {
        let mut slots = vec![[0.0; 4]; self.grade_slots_len()];
        for p in &self.grade {
            let g = p.function;
            (g.pack)(cx, &mut slots[p.offset..p.offset + g.slots]);
        }
        slots
    }
}

fn composite_layout(rows: &[&'static PostEffect]) -> Vec<Placed<Composite>> {
    let functions = |e: &'static PostEffect| e.composite.iter().map(move |c| (e, c));
    let mut all: Vec<_> = rows.iter().flat_map(|&e| functions(e)).collect();
    all.sort_by_key(|(_, c)| (c.phase, c.order));
    place(all, |c| c.slots)
}

fn grade_layout(rows: &[&'static PostEffect]) -> Vec<Placed<Grade>> {
    let functions = |e: &'static PostEffect| e.grade.iter().map(move |g| (e, g));
    let mut all: Vec<_> = rows.iter().flat_map(|&e| functions(e)).collect();
    all.sort_by_key(|(_, g)| g.order);
    place(all, |g| g.slots)
}

fn place<F>(
    sorted: Vec<(&'static PostEffect, &'static F)>,
    slots: fn(&F) -> usize,
) -> Vec<Placed<F>> {
    let mut offset = 0;
    sorted
        .into_iter()
        .map(|(effect, function)| {
            let placed = Placed {
                effect,
                function,
                offset,
            };
            offset += slots(function);
            placed
        })
        .collect()
}

/// At least one: WGSL has no empty array.
pub(super) fn span<F>(layout: &[Placed<F>], slots: fn(&F) -> usize) -> usize {
    let end = layout.last().map_or(0, |p| p.offset + slots(p.function));
    end.max(1)
}

type Passes = Vec<(&'static PostEffect, &'static Pass)>;

/// Every pass of one kind (`Pass::Ldr` when `ldr`) with its effect, in its declared order.
pub(super) fn sorted(rows: &[&'static PostEffect], ldr: bool) -> Passes {
    let mut all: Vec<_> = (rows.iter())
        .flat_map(|&e| e.passes.iter().map(move |p| (e, p)))
        .filter(|(_, p)| matches!(p, Pass::Ldr { .. }) == ldr)
        .collect();
    all.sort_by_key(|(_, p)| p.order());
    all
}

fn redraws(scene: &Passes) -> Vec<(u16, &'static str, Redraw)> {
    let redraw = |(e, p): &(&'static PostEffect, &'static Pass)| match p {
        Pass::Scene { order, redraws, .. } => Some((*order, e.name, (*redraws)?)),
        Pass::Ldr { .. } => None,
    };
    scene.iter().filter_map(redraw).collect()
}
