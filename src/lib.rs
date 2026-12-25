#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

pub mod math;
pub mod pixels;
#[cfg(feature = "text")]
pub mod text;

/// An interleaved RGB8 frame, in row-major order without padding.
#[derive(Clone, Copy)]
pub struct Rgb<'a> {
    pub width: usize,
    pub height: usize,
    pub pixels: &'a [u8],
}
impl Rgb<'_> {
    /// Check the byte count and the 1024-pixel image limit on each axis.
    pub fn validate(&self) -> Result<(), &'static str> {
        if !(1..=1024).contains(&self.width)
            || !(1..=1024).contains(&self.height)
            || self.width * self.height * 3 != self.pixels.len()
        {
            return Err("expected an interleaved RGB8 frame up to 1024 × 1024");
        }
        Ok(())
    }
}

#[test]
fn validates_size_before_multiplying() {
    for (width, height) in [(0, 0), (1, 1), (usize::MAX, 1), (1, 1025)] {
        assert!(Rgb {
            width,
            height,
            pixels: &[]
        }
        .validate()
        .is_err());
    }
    assert!(Rgb {
        width: 1,
        height: 1,
        pixels: &[0, 1, 2]
    }
    .validate()
    .is_ok());
}
