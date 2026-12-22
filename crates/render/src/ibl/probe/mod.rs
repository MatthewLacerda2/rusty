//! A capture's L2 SH, which a reflection probe stores beside its cube. The light probes are
//! traced (`rusty_lighting::lightmap::bake_probes`).

pub(crate) mod bake;
pub(crate) mod capture;
