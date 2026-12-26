//! Which items of a buffer are taken. A range never moves while it is held, so what is written
//! there once stays, and only its owner frees it.

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Arena {
    /// Start to length, no two touching, none at the end.
    free: BTreeMap<u32, u32>,
    end: u32,
}

impl Arena {
    /// The first hole that holds `n`, else the end.
    pub fn take(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        let hole = self.free.iter().find(|(_, &len)| len >= n);
        let Some((&at, &len)) = hole else {
            self.end += n;
            return self.end - n;
        };
        self.free.remove(&at);
        if len > n {
            self.free.insert(at + n, len - n);
        }
        at
    }

    pub fn give(&mut self, (mut at, mut n): (u32, u32)) {
        if n == 0 {
            return;
        }
        if let Some((&before, &len)) = self.free.range(..at).next_back() {
            if before + len == at {
                self.free.remove(&before);
                (at, n) = (before, len + n);
            }
        }
        n += self.free.remove(&(at + n)).unwrap_or(0);
        if at + n == self.end {
            self.end = at;
        } else {
            self.free.insert(at, n);
        }
    }

    /// Past the last item held.
    pub fn end(&self) -> u32 {
        self.end
    }

    pub fn held(&self) -> u32 {
        self.end - self.free.values().sum::<u32>()
    }
}

#[cfg(test)]
#[path = "arena_tests.rs"]
mod tests;
