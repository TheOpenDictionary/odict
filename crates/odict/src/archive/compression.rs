use std::io::Write;

use rkyv::util::AlignedVec;

use crate::Result;

#[derive(Debug)]
pub struct CompressOptions {
    pub quality: u32,
    pub window_size: u32,
}

impl AsRef<CompressOptions> for CompressOptions {
    fn as_ref(&self) -> &Self {
        self
    }
}

impl CompressOptions {
    pub fn quality(mut self, quality: u32) -> Self {
        self.quality = quality;
        self
    }

    pub fn window_size(mut self, window_size: u32) -> Self {
        self.window_size = window_size;
        self
    }
}

impl Default for CompressOptions {
    fn default() -> Self {
        Self {
            quality: 8,
            window_size: 22,
        }
    }
}

pub(super) fn compress(bytes: &[u8], options: &CompressOptions) -> Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut writer =
        brotli::CompressorWriter::new(&mut buf, 4096, options.quality, options.window_size);

    writer.write_all(bytes).expect("Failed to write data");
    writer.flush().expect("Failed to flush data");

    drop(writer);

    Ok(buf)
}

pub(super) fn decompress(bytes: &[u8]) -> Result<AlignedVec> {
    let mut buf = AlignedVec::new();
    let mut reader = brotli::Decompressor::new(bytes, 4096);

    std::io::copy(&mut reader, &mut buf)?;

    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_content_is_an_error() {
        let content = b"some content to compress".repeat(100);
        let compressed = compress(&content, &CompressOptions::default()).unwrap();
        assert_eq!(decompress(&compressed).unwrap().as_slice(), content);

        let truncated = &compressed[..compressed.len() / 2];
        assert!(decompress(truncated).is_err());
        assert!(decompress(&[0xff; 64]).is_err());
    }
}
