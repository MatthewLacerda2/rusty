//! A run through the device's own buffers, for a GPU, which reads no host memory.

use super::{Device, Filter, OIDN_FORMAT_FLOAT3};

impl Device {
    /// The same run over two device buffers, copied to and from the images.
    pub(super) fn run_copied(
        &self,
        filter: Filter,
        color: &[[f32; 3]],
        output: &mut [[f32; 3]],
        n: usize,
    ) -> Result<(), String> {
        let bytes = std::mem::size_of_val(color);
        // SAFETY: the device is committed and owned by `self`.
        let buffers = [(); 2].map(|()| unsafe { (self.api.new_buffer)(self.device, bytes) });
        let [from, to] = buffers;
        if !from.is_null() && !to.is_null() {
            // SAFETY: both buffers hold `bytes`, as do `color` and `output` (checked to
            // be `n`² texels by the caller); they are released after the last use, the
            // filter keeping its own reference; names are C strings.
            unsafe {
                (self.api.write_buffer)(from, 0, bytes, color.as_ptr().cast());
                for (name, buffer) in [(c"color", from), (c"output", to)] {
                    let set = self.api.set_buffer_image;
                    set(
                        filter,
                        name.as_ptr(),
                        buffer,
                        OIDN_FORMAT_FLOAT3,
                        n,
                        n,
                        0,
                        0,
                        0,
                    );
                }
                (self.api.commit_filter)(filter);
                (self.api.execute_filter)(filter);
                (self.api.read_buffer)(to, 0, bytes, output.as_mut_ptr().cast());
            }
        }
        for buffer in buffers.into_iter().filter(|b| !b.is_null()) {
            // SAFETY: a buffer made above, released once.
            unsafe { (self.api.release_buffer)(buffer) };
        }
        if from.is_null() || to.is_null() {
            self.api.error(self.device)?;
            return Err("Open Image Denoise could not allocate an image".into());
        }
        Ok(())
    }
}
