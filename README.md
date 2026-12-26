# perceptual-core

Borrowed RGB8 frames, image resampling, bit packing, transforms and optional text normalization for perceptual hashes in Rust.

## Usage

The text feature enables Unicode 16 normalization and word splitting. To select the exact 0.1.1 revision used by MinHash and SimHash, run the following command.

```sh
cargo add --git https://github.com/3esmit/perceptual-core.git --rev af263ec2d75f7cc13195be66c73bb2b6fdaedf9e --features text perceptual-core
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

Text preparation uses Unicode 16.0 for NFKC, case folding and word categories, matching Python 3.14. Changing Unicode versions may change word boundaries and previously stored fingerprints.

## Implementation notes

For small Lanczos outputs, each thread caches up to four weight tables keyed by the source and target lengths. Rounding still happens between the horizontal and vertical passes.

Text preparation preserves the Unicode 16 order of operations. It applies NFKC to the full input, performs default case folding and then splits on characters other than letters, numbers and underscores. The callback receives borrowed slices in order, including duplicates, and runs only when there are at least three words.

ASCII is already in NFKC. The helper borrows lowercase ASCII directly and allocates a lowercase copy only when it finds an uppercase letter. For other input, the Unicode quick check skips normalization only on a definite `Yes`. Both `No` and `Maybe` run full NFKC before folding, so a combining mark can still compose with an ASCII letter. ASCII letters and digits use direct checks. Other characters retain the pinned Unicode case-folding and category tables.

**Compatibility.** The v6 and v7 builds matched the references on 105,494 text cases per API, including 99,825 cases built by placing the five columns of the Unicode 16 normalization test file in a word context. Checks covered the complete word sequence, all 128 MinHash values, all 64 SimHash bits and the absence of a result for short inputs. A separate sweep exercised every Unicode scalar in four contexts for word preparation, with 4,448,256 checks per version.

## Performance and resource use

The v7 run checked all 8 cases below against freshly executed references and the v6 outputs. The v6 column gives the earlier Rust median for the same input. The two runs were independent, so changes between releases also reflect machine load.

Tests used Rust 1.90.0 in release mode on Linux x86-64 with an Intel Xeon Platinum 8370C. Each process ran on one logical CPU. Different cases could run concurrently. Times are per call. The image comparison includes all 1,024 grayscale bytes. The text comparison covers the complete sequence of words joined by spaces. Text sizes count UTF-8 bytes before normalization.

The v7 benchmark loaded the pinned 0.1.1 Git revision directly. Both releases used identical Rust source for text processing.

The reference applies NFKC, default case folding and Unicode word extraction in Python 3.14. Both implementations join matches with a single ASCII space. The Lanczos workload uses RGB noise generated with NumPy 2.3.5 and a fresh `default_rng(51979)` per size.

CPU is mean process time per call. Peak RSS includes the input, libraries and runtime. PSS counts a proportional share of resident pages. VM includes virtual reservations. Rust used one thread.

### `gray_lanczos → 32×32` and Pillow 13.0.0

All 4 outputs matched. Rust had a lower median in 4 of 4 cases. Each row uses 51 warm Rust calls and 25 reference calls. A ratio above 1 favors Rust.

| Input | v6 µs | v7 µs | v7 p95 µs | Ref µs | Ref p95 µs | Ref / Rust | Calls/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 20.35 | 42.56 | 55.49 | 59.21 | 1527.8 | 1.391× | 23,498 |
| 512×512 noise | 734.2 | 1784.1 | 3624.0 | 5120.0 | 11,197 | 2.870× | 560.5 |
| 640×480 noise | 836.4 | 1972.3 | 2326.8 | 6085.4 | 24,282 | 3.085× | 507.0 |
| 1024×1024 noise | 2869.6 | 6959.3 | 9421.6 | 19,867 | 65,360 | 2.855× | 143.7 |

| Input | CPU µs | Ref CPU µs | Peak RSS MiB | Ref RSS MiB | End PSS MiB | Peak VM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 64×64 noise | 57.04 | 237.6 | 1.93 | 14.04 | 1.18 | 7.20 |
| 512×512 noise | 1837.2 | 5235.7 | 2.82 | 15.23 | 2.08 | 8.50 |
| 640×480 noise | 2072.8 | 6366.1 | 3.13 | 15.44 | 2.38 | 8.55 |
| 1024×1024 noise | 8008.6 | 19,854 | 5.87 | 20.00 | 5.12 | 12.24 |

<details>
<summary>Rust allocations, throughput and operating system counters</summary>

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

### `with_words + join` and Python 3.14

All 4 outputs matched. Rust had a lower median in 4 of 4 cases. Each row uses 51 warm Rust calls and 25 reference calls. A ratio above 1 favors Rust.

| Input | v6 µs | v7 µs | v7 p95 µs | Ref µs | Ref p95 µs | Ref / Rust | Calls/s |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 1.16 | 2.59 | 2.65 | 8.44 | 16.14 | 3.257× | 385,802 |
| Latin 6272 B | 49.38 | 98.85 | 382.2 | 338.2 | 1047.6 | 3.422× | 10,116 |
| Unicode 7920 B | 135.6 | 270.6 | 659.3 | 320.3 | 1786.5 | 1.184× | 3695.4 |
| Long 34788 B | 122.5 | 255.2 | 423.2 | 3139.7 | 6063.4 | 12.301× | 3917.8 |

| Input | CPU µs | Ref CPU µs | Peak RSS MiB | Ref RSS MiB | End PSS MiB | Peak VM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 2.71 | 10.32 | 1.88 | 17.73 | 1.16 | 7.20 |
| Latin 6272 B | 132.9 | 409.5 | 2.05 | 17.73 | 1.33 | 7.20 |
| Unicode 7920 B | 331.7 | 611.8 | 2.05 | 17.98 | 1.33 | 7.20 |
| Long 34788 B | 278.9 | 3046.4 | 2.15 | 17.84 | 1.42 | 7.46 |

<details>
<summary>Rust allocations, throughput and operating system counters</summary>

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

The Rust timer covers the public call on in-memory input after five warm-ups. It excludes startup, input loading, result checks and destruction. First call reports one cold measurement. A separate CPU batch includes result destruction. Calls/s is the reciprocal of the median. The p95 column uses nearest rank.

A separate Rust executable records live heap bytes above the pre-call baseline. The input, stack space and allocator overhead are excluded. All 11 warm allocation checks agreed. Exact agreement applies to the cases and reference versions shown.

</details>

<details>
<summary>Earlier optimization study · v5 and v6</summary>

The core comparison measures word preparation only. The earlier study compared v5 and v6 using 36 batches of 13 calls per implementation and input. These medians are in µs. Wins count batches with a lower median than the preceding Rust implementation.

| Input | Prior Rust µs | Optimized Rust µs | Reference µs | Time saved vs prior | Reference / optimized | Wins vs prior |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| ASCII 305 B | 9.832 | 1.105 | 8.063 | 88.8% | 7.30× | 36/36 |
| Latin 6272 B | 197.4 | 48.85 | 213.9 | 75.3% | 4.38× | 36/36 |
| Unicode 7920 B | 191.9 | 136.1 | 335.7 | 29.1% | 2.47× | 35/36 |
| Long 34788 B | 1,274.8 | 115.3 | 1,052.7 | 91.0% | 9.13× | 36/36 |

</details>

## Development

Run `cargo test --all-features` with Rust 1.90 or later.

## References

- <https://github.com/python-pillow/Pillow/blob/13.0.0/src/libImaging/Resample.c>

## Origin and license

Original Rust implementation at revision `cf2593cf24a7f5633393ce2afda87690086749eb`. See [AGPL-3.0-or-later](https://github.com/3esmit/perceptual-core/blob/995938f8dbbf4dccb1b945a9b8704f1573a644f1/LICENSE).
