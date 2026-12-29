# perceptual-core

Version 0.1.1

Borrowed RGB8 frames, image resampling, bit packing, transforms and optional text normalization for perceptual hashes in Rust.

| API | Reference | Median time saved | Speedup range | Rust faster | Exact matches |
| --- | --- | ---: | ---: | ---: | ---: |
| `gray_lanczos → 32×32` | Pillow 13.0.0 | **65.06%** | 1.39×–3.09× | 4/4 | 4/4 |
| `with_words + join` | Python 3.14 | **70.04%** | 1.18×–12.30× | 4/4 | 4/4 |

Each case counts equally in the median. [See per-input timings and resource use](#performance).

## Usage

Enable the optional `text` feature for Unicode 16 normalization and word splitting.

```sh
cargo add --git https://github.com/3esmit/perceptual-core.git --branch release/0.1 --features text perceptual-core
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

Text preparation uses Unicode 16.0 for NFKC, case folding and word categories, matching Python 3.14. Use the same Unicode tables for indexing and lookup to keep word boundaries consistent.

## Release builds

The [release workflow](.github/workflows/release.yml) builds and tests this package with Rust 1.90.0 on Linux and macOS (x86-64 and ARM64) and Windows (x86-64 MSVC). Pull requests and manual runs produce one archive per target in GitHub Actions.

Every target uses the same generated `Cargo.lock` for a given run. Each archive contains the source tree and lockfile in `source/`, the library and its Rust dependencies in `lib/`, and the compiler details in `rustc.txt`. Prebuilt `.rlib` files require the matching target and Rust toolchain. To rebuild from source, run `cargo build --release --locked --all-features` in `source/`.

Pushing a new tag matching the package version (for example, `v1.2.3` for version `1.2.3`) creates a draft GitHub release with all five archives and `SHA256SUMS` after all builds pass. Review the draft before publishing.

## Performance

Times are medians per call. Time saved is the difference between the reference and Rust times divided by the reference time. Speedup is the reference time divided by the Rust time. Values above 1× favor Rust.

### `gray_lanczos → 32×32` vs. Pillow 13.0.0

| Input | Time vs. reference | Speedup | Rust (µs) | Reference (µs) |
| --- | ---: | ---: | ---: | ---: |
| 64×64 noise | **28.13% less** | 1.39× | 42.557 | 59.21 |
| 512×512 noise | **65.15% less** | 2.87× | 1,784.117 | 5,120.015 |
| 640×480 noise | **67.59% less** | 3.09× | 1,972.32 | 6,085.393 |
| 1024×1024 noise | **64.97% less** | 2.85× | 6,959.256 | 19,866.897 |

### `with_words + join` vs. Python 3.14

| Input | Time vs. reference | Speedup | Rust (µs) | Reference (µs) |
| --- | ---: | ---: | ---: | ---: |
| ASCII 305 B | **69.30% less** | 3.26× | 2.592 | 8.442 |
| Latin 6272 B | **70.78% less** | 3.42× | 98.849 | 338.241 |
| Unicode 7920 B | **15.51% less** | 1.18× | 270.605 | 320.268 |
| Long 34788 B | **91.87% less** | 12.30× | 255.245 | 3,139.698 |

<details>
<summary>gray_lanczos → 32×32 — latency, throughput, CPU, memory, allocations and I/O</summary>

Each row uses 51 warm Rust calls and 25 reference calls. CPU is mean process time per call. Peak RSS includes the input, libraries and runtime. PSS counts a proportional share of resident pages. VM includes virtual reservations.

| Input | Rust p95 µs | Ref p95 µs | Rust calls/s |
| --- | ---: | ---: | ---: |
| 64×64 noise | 55.49 | 1527.8 | 23,498 |
| 512×512 noise | 3624.0 | 11,197 | 560.5 |
| 640×480 noise | 2326.8 | 24,282 | 507.0 |
| 1024×1024 noise | 9421.6 | 65,360 | 143.7 |

| Input | CPU µs | Ref CPU µs | Peak RSS MiB | Ref RSS MiB | End PSS MiB | Peak VM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 57.04 | 237.6 | 1.93 | 14.04 | 1.18 | 7.20 |
| 512×512 noise | 1837.2 | 5235.7 | 2.82 | 15.23 | 2.08 | 8.50 |
| 640×480 noise | 2072.8 | 6366.1 | 3.13 | 15.44 | 2.38 | 8.55 |
| 1024×1024 noise | 8008.6 | 19,854 | 5.87 | 20.00 | 5.12 | 12.24 |

Each heap column is in bytes. The allocation counts separate new allocations and reallocations. Growth sums requests plus positive resize increments. Output is live heap held by the returned value.

| Input | Input B | First peak | Warm peak | Alloc / realloc | Growth | Output |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 12,288 | 9,920 | 7,296 | 4 / 0 | 7,296 | 1,024 |
| 512×512 noise | 786,432 | 292,552 | 279,680 | 4 / 0 | 279,680 | 1,024 |
| 640×480 noise | 921,600 | 352,364 | 323,712 | 4 / 0 | 323,712 | 1,024 |
| 1024×1024 noise | 3,145,728 | 1,107,080 | 1,082,496 | 4 / 0 | 1,082,496 | 1,024 |

The first call includes lazy initialization. The last two columns count minor page faults and involuntary context switches across the CPU batch. The rate uses the supplied input bytes.

| Input | First µs | MiB/s | User µs | System µs | CPU use | Batch calls | Faults | Switches |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 82.96 | 275.4 | 57.04 | 0 | 99.36% | 1174 | 0 | 1 |
| 512×512 noise | 2783.5 | 420.4 | 1837.2 | 0 | 100.01% | 28 | 0 | 0 |
| 640×480 noise | 2793.4 | 445.6 | 2072.8 | 0 | 100.01% | 25 | 0 | 0 |
| 1024×1024 noise | 7977.0 | 431.1 | 8001.9 | 6.71 | 99.92% | 7 | 0 | 2 |

Initial RSS includes the input. Private memory and the mapped stack are end-of-batch values. Retained bytes count live heap after dropping the first result, including any lazy tables.

| Input | Initial RSS MiB | End RSS MiB | Private MiB | Mapped stack KiB | Retained B |
| --- | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 1.82 | 1.93 | 1.13 | 132 | 2,624 |
| 512×512 noise | 2.43 | 2.82 | 2.03 | 132 | 12,872 |
| 640×480 noise | 2.74 | 3.13 | 2.34 | 132 | 27,844 |
| 1024×1024 noise | 4.74 | 5.87 | 5.07 | 132 | 24,584 |

Disk traffic, block I/O operations and scheduling counters below cover the full CPU batch. Swap is measured at the end.

| Input | Read B | Write B | Blocks in / out | Major faults | Voluntary switches | Swap KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 512×512 noise | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 640×480 noise | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| 1024×1024 noise | 0 | 0 | 0 / 0 | 0 | 0 | 0 |

</details>

<details>
<summary>with_words + join — latency, throughput, CPU, memory, allocations and I/O</summary>

Each row uses 51 warm Rust calls and 25 reference calls. CPU is mean process time per call. Peak RSS includes the input, libraries and runtime. PSS counts a proportional share of resident pages. VM includes virtual reservations.

| Input | Rust p95 µs | Ref p95 µs | Rust calls/s |
| --- | ---: | ---: | ---: |
| ASCII 305 B | 2.65 | 16.14 | 385,802 |
| Latin 6272 B | 382.2 | 1047.6 | 10,116 |
| Unicode 7920 B | 659.3 | 1786.5 | 3695.4 |
| Long 34788 B | 423.2 | 6063.4 | 3917.8 |

| Input | CPU µs | Ref CPU µs | Peak RSS MiB | Ref RSS MiB | End PSS MiB | Peak VM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 2.71 | 10.32 | 1.88 | 17.73 | 1.16 | 7.20 |
| Latin 6272 B | 132.9 | 409.5 | 2.05 | 17.73 | 1.33 | 7.20 |
| Unicode 7920 B | 331.7 | 611.8 | 2.05 | 17.98 | 1.33 | 7.20 |
| Long 34788 B | 278.9 | 3046.4 | 2.15 | 17.84 | 1.42 | 7.46 |

Each heap column is in bytes. The allocation counts separate new allocations and reallocations. Growth sums requests plus positive resize increments. Output is live heap held by the returned value.

| Input | Input B | First peak | Warm peak | Alloc / realloc | Growth | Output |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 305 | 1,628 | 1,628 | 3 / 4 | 1,628 | 299 |
| Latin 6272 B | 6,272 | 45,312 | 45,312 | 3 / 9 | 45,312 | 6,272 |
| Unicode 7920 B | 7,920 | 47,347 | 47,347 | 3 / 9 | 47,347 | 6,659 |
| Long 34788 B | 34,788 | 165,860 | 165,860 | 2 / 11 | 165,860 | 34,788 |

The first call includes lazy initialization. The last two columns count minor page faults and involuntary context switches across the CPU batch. The rate uses the supplied input bytes.

| Input | First µs | MiB/s | User µs | System µs | CPU use | Batch calls | Faults | Switches |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 9.80 | 112.2 | 2.50 | 0.208 | 100.01% | 8192 | 0 | 0 |
| Latin 6272 B | 125.9 | 60.51 | 132.9 | 0 | 99.70% | 505 | 0 | 1 |
| Unicode 7920 B | 316.4 | 27.91 | 331.7 | 0 | 100.01% | 184 | 0 | 0 |
| Long 34788 B | 314.7 | 130.0 | 278.9 | 0 | 100.01% | 195 | 0 | 0 |

Initial RSS includes the input. Private memory and the mapped stack are end-of-batch values. Retained bytes count live heap after dropping the first result, including any lazy tables.

| Input | Initial RSS MiB | End RSS MiB | Private MiB | Mapped stack KiB | Retained B |
| --- | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 1.80 | 1.88 | 1.11 | 132 | 0 |
| Latin 6272 B | 1.80 | 2.05 | 1.29 | 132 | 0 |
| Unicode 7920 B | 1.62 | 2.05 | 1.29 | 132 | 0 |
| Long 34788 B | 1.84 | 2.15 | 1.38 | 132 | 0 |

Disk traffic, block I/O operations and scheduling counters below cover the full CPU batch. Swap is measured at the end.

| Input | Read B | Write B | Blocks in / out | Major faults | Voluntary switches | Swap KiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| Latin 6272 B | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| Unicode 7920 B | 0 | 0 | 0 / 0 | 0 | 0 | 0 |
| Long 34788 B | 0 | 0 | 0 / 0 | 0 | 0 | 0 |

</details>

<details>
<summary>Measurement method</summary>

Tests used Rust 1.90.0 in release mode on Linux x86-64 with an Intel Xeon Platinum 8370C. Each process used one logical CPU. Different inputs could run concurrently.

The image comparison includes all 1,024 grayscale bytes. The text comparison covers the complete sequence of words joined by spaces. Text sizes count UTF-8 bytes before normalization.

The Python reference applies NFKC, case folding and word extraction. Both implementations join matches with a single ASCII space. Lanczos uses RGB noise generated with NumPy 2.3.5 and a fresh default_rng(51979) per size.

The Rust timer covers the public call on in-memory input after five warm-ups. It excludes startup, input loading, result checks and destruction. The CPU batch includes result destruction. Calls/s is the reciprocal of the median. The p95 column uses nearest rank.

A separate Rust executable measures live heap bytes above the pre-call baseline. Input, stack space and allocator overhead are excluded. All 11 warm allocation checks agreed. Exact agreement applies to the inputs and reference profiles shown.

</details>

## Implementation notes

For small Lanczos outputs, each thread caches up to four weight tables keyed by the source and target lengths. Rounding happens between the horizontal and vertical passes.

Text preparation preserves the Unicode 16 order of operations. It applies NFKC to the full input, performs default case folding and then splits on characters other than letters, numbers and underscores. The callback receives borrowed slices in order, including duplicates, and runs only when there are at least three words.

ASCII is already in NFKC. The helper borrows lowercase ASCII directly and allocates a lowercase copy only when it finds an uppercase letter. For other input, the Unicode quick check skips normalization only on a definite `Yes`. Both `No` and `Maybe` run full NFKC before folding, so a combining mark can still compose with an ASCII letter. ASCII letters and digits use direct checks. Other characters retain the Unicode 16 case-folding and category tables.

**Compatibility.** The suite checks the full word sequence and the absence of a result for short inputs. All 105,494 cases match the reference. They include 99,825 sequences from the five columns of the Unicode 16 normalization suite, each embedded in a word context. A separate check covers every Unicode scalar in four contexts for a total of 4,448,256 word preparation checks.

## Development

Run `cargo test --all-features` with Rust 1.90 or later.

## References

- <https://github.com/python-pillow/Pillow/blob/13.0.0/src/libImaging/Resample.c>

## Origin and license

This Rust implementation is licensed under [AGPL-3.0-or-later](https://github.com/3esmit/perceptual-core/blob/main/LICENSE).
