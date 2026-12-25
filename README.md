# perceptual-core

Borrowed RGB8 frames, image resampling, bit packing, transforms and optional text normalization for perceptual hashes in Rust.

## Usage

Add the library to a Rust project with Cargo.

```sh
cargo add --git https://github.com/3esmit/perceptual-core.git perceptual-core
```

```rust
use perceptual_core::Rgb;

let rgb = vec![127; 64 * 64 * 3];
let image = Rgb { width: 64, height: 64, pixels: &rgb };
image.validate().unwrap();
```

The RGB view borrows interleaved, row-major bytes. Call `Rgb::validate` before using the image helpers. Video algorithms validate their own frame sizes.

The optional `text` feature adds Unicode normalization and word segmentation for fingerprints of three or more words.

Image filters distinguish Pillow and OpenCV rounding and resampling. Keep the same filter when comparing existing signatures.

## Development

Run `cargo test --all-features` with Rust 1.90 or later. This library can be built and used independently of PhotoPrism.

## References

- <https://github.com/python-pillow/Pillow/blob/13.0.0/src/libImaging/Resample.c>

## Origin and license

Extracted from the Rust similarity implementation in `3esmit/photoprism` at `cf2593cf24a7f5633393ce2afda87690086749eb`. See [AGPL-3.0-or-later](LICENSE).
