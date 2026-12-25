//! Low-frequency transforms used by the visual fingerprints.
use std::f64::consts::PI;

pub fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_unstable_by(f64::total_cmp);
    (sorted[(sorted.len() - 1) / 2] + sorted[sorted.len() / 2]) / 2.
}

/// First nine DCT-II coefficients. When a frequency is even, summing
/// opposite samples halves both the frequency and input length. Their
/// ratio stays fixed, so all four stages can use the same cosine table.
pub fn low_dct(mut row: [f64; 32]) -> [f64; 9] {
    static COSINES: std::sync::LazyLock<[[f64; 16]; 9]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|k| {
            let step = PI * k as f64 / 32.;
            std::array::from_fn(|i| (step * (i as f64 + 0.5)).cos())
        })
    });
    let cosines = &*COSINES;
    let mut out = [0.; 9];
    out[0] = row.iter().sum();
    for step in [1, 2, 4, 8] {
        let half = 16 / step;
        for i in 0..half {
            let other = row[2 * half - 1 - i];
            let diff = row[i] - other;
            row[i] += other;
            for k in (step..9).step_by(2 * step) {
                out[k] += diff * cosines[k][i];
            }
        }
    }
    out.map(|x| 2. * x)
}

/// Top-left 8×8 coefficients of a 32×32 image. Transform columns first
/// to keep the same rounding on symmetric inputs as the reference.
pub fn dct2(input: &[u8]) -> [f64; 64] {
    let mut rows = [[0.; 32]; 8];
    for x in 0..32 {
        let col = std::array::from_fn(|y| f64::from(input[y * 32 + x]));
        for (row, value) in rows.iter_mut().zip(low_dct(col)) {
            row[x] = value;
        }
    }
    let mut out = [0.; 64];
    for (coeffs, row) in out.chunks_exact_mut(8).zip(rows) {
        coeffs.copy_from_slice(&low_dct(row)[..8]);
    }
    out
}

#[test]
fn dct_of_constant_row_has_no_ac_terms() {
    let result = low_dct([7.; 32]);
    assert_eq!(result[0], 448.);
    assert_eq!(result[1..], [0.; 8]);
}
