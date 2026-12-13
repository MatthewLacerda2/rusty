//! The allocator's own count, in bytes: the bench's `heap_in_use_mb` and `heap_held_mb`
//! rows (`bench::scenes::push_host_memory`), and what a memory test's failure message
//! prints to say whether a peak was held or in use.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heap {
    pub in_use: u64,
    pub held: u64,
}

pub fn heap() -> Option<Heap> {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        #[repr(C)]
        struct Info([usize; 10]);
        unsafe extern "C" {
            fn mallinfo2() -> Info;
        }
        // SAFETY: `mallinfo2` takes nothing and returns its struct by value.
        let Info(f) = unsafe { mallinfo2() };
        // `mallinfo2`'s fields in order: arena, ordblks, smblks, hblks, hblkhd, usmblks,
        // fsmblks, uordblks, …
        let (arena, mapped, used) = (f[0] as u64, f[4] as u64, f[7] as u64);
        Some(Heap {
            in_use: used + mapped,
            held: arena + mapped,
        })
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        None
    }
}
