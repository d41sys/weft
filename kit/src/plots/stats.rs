//! The arithmetic of samples: bins, quartiles and densities. Values that are not finite are left
//! out.

/// `values` without what is not a number, from low to high.
pub(super) fn sorted(values: &[f64]) -> Vec<f64> {
    let mut v: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    v.sort_by(f64::total_cmp);
    v
}

/// The value `q` (0 to 1) of the way through `sorted`, which runs from low to high, between two
/// of its values where it falls between them; `None` when it is empty.
pub fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
    let last = sorted.len().checked_sub(1)?;
    let at = q.clamp(0.0, 1.0) * last as f64;
    let (lo, hi) = (at.floor() as usize, at.ceil() as usize);
    Some(sorted[lo] + (sorted[hi] - sorted[lo]) * (at - lo as f64))
}

/// What a box plot draws of a sample.
#[derive(Clone, Debug, PartialEq)]
pub struct FiveNumbers {
    /// The lowest value within one and a half times the box's height below it.
    pub low: f64,
    /// A quarter of the values are under it.
    pub q1: f64,
    /// Half of the values are under it.
    pub median: f64,
    /// Three quarters of the values are under it.
    pub q3: f64,
    /// The highest value within one and a half times the box's height above it.
    pub high: f64,
    /// The values beyond the two ends.
    pub outliers: Vec<f64>,
}

/// The five numbers of `values`, or `None` when none of them is a number.
pub fn five_numbers(values: &[f64]) -> Option<FiveNumbers> {
    let v = sorted(values);
    let (q1, median, q3) = (quantile(&v, 0.25)?, quantile(&v, 0.5)?, quantile(&v, 0.75)?);
    let reach = (q3 - q1) * 1.5;
    let within = |x: &&f64| **x >= q1 - reach && **x <= q3 + reach;
    Some(FiveNumbers {
        low: *v.iter().find(within)?,
        q1,
        median,
        q3,
        high: *v.iter().rev().find(within)?,
        outliers: v.iter().copied().filter(|x| !within(&x)).collect(),
    })
}

/// How many of `values` fall in each of `count` equal steps from the lowest to the highest:
/// `(from, to, how many)`. A value on a border counts to the step above it, the highest to the
/// last. With no `count`, as many steps as the square root of the sample, 5 to 40.
pub fn bins_of(values: &[f64], count: Option<usize>) -> Vec<(f64, f64, usize)> {
    let v = sorted(values);
    let (Some(&lo), Some(&hi)) = (v.first(), v.last()) else {
        return Vec::new();
    };
    let n = count
        .unwrap_or_else(|| ((v.len() as f64).sqrt().ceil() as usize).clamp(5, 40))
        .clamp(1, 400);
    let step = (hi - lo) / n as f64;
    if step <= 0.0 {
        return vec![(lo, hi, v.len())];
    }
    let mut bins: Vec<(f64, f64, usize)> = (0..n)
        .map(|i| (lo + step * i as f64, lo + step * (i + 1) as f64, 0))
        .collect();
    for x in v {
        bins[(((x - lo) / step) as usize).min(n - 1)].2 += 1;
    }
    bins
}

/// The smoothed share of `values` at `steps` places from `lo` to `hi`: a normal curve over each
/// value, as wide as the rule of thumb for the spread says, added up. All zero for an empty
/// sample.
pub fn density(values: &[f64], lo: f64, hi: f64, steps: usize) -> Vec<f64> {
    let v = sorted(values);
    let n = v.len() as f64;
    let steps = steps.clamp(2, 512);
    if v.is_empty() {
        return vec![0.0; steps];
    }
    let mean = v.iter().sum::<f64>() / n;
    let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n).sqrt();
    let iqr = quantile(&v, 0.75).unwrap_or(0.0) - quantile(&v, 0.25).unwrap_or(0.0);
    let spread = if iqr > 0.0 { sd.min(iqr / 1.34) } else { sd };
    let wide = (0.9 * spread * n.powf(-0.2))
        .max((hi - lo).abs() * 0.01)
        .max(1e-12);
    (0..steps)
        .map(|i| {
            let x = lo + (hi - lo) * i as f64 / (steps - 1) as f64;
            // Three widths away a normal curve is nothing to the eye.
            let from = v.partition_point(|s| *s < x - 4.0 * wide);
            v[from..]
                .iter()
                .take_while(|s| **s <= x + 4.0 * wide)
                .map(|s| (-0.5 * ((x - s) / wide).powi(2)).exp())
                .sum::<f64>()
                / (n * wide * std::f64::consts::TAU.sqrt())
        })
        .collect()
}

/// The lowest and the highest finite one of `values`, a step apart when they are one, `0..1`
/// when there are none.
pub(super) fn span(values: impl IntoIterator<Item = f64>) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in values.into_iter().filter(|v| v.is_finite()) {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if lo > hi {
        (0.0, 1.0)
    } else if hi - lo < 1e-12 {
        (lo - 0.5, hi + 0.5)
    } else {
        (lo, hi)
    }
}

/// `v`, or 0 when it is not a number or under it.
pub(super) fn amount(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_numbers_put_what_is_far_away_aside() {
        let f = five_numbers(&[1.0, 2.0, 3.0, 4.0, 5.0, 100.0, f64::NAN]).unwrap();
        assert_eq!((f.low, f.median, f.high), (1.0, 3.5, 5.0));
        assert_eq!(f.outliers, vec![100.0]);
        assert_eq!(five_numbers(&[f64::NAN]), None);
    }

    #[test]
    fn every_value_is_in_one_bin() {
        let v: Vec<f64> = (0..=100).map(f64::from).collect();
        let bins = bins_of(&v, Some(10));
        assert_eq!(bins.iter().map(|b| b.2).sum::<usize>(), 101);
        assert_eq!((bins[0].2, bins[9].2), (10, 11));
        assert_eq!(bins_of(&[4.0, 4.0], Some(10)), vec![(4.0, 4.0, 2)]);
        assert!(bins_of(&[], None).is_empty());
    }

    #[test]
    fn a_density_adds_up_to_about_one() {
        let v = [1.0, 2.0, 2.5, 3.0, 7.0];
        let d = density(&v, -10.0, 20.0, 301);
        let sum: f64 = d.iter().map(|d| d * 0.1).sum();
        assert!((sum - 1.0).abs() < 0.01, "{sum}");
        assert_eq!(density(&[], 0.0, 1.0, 4), vec![0.0; 4]);
    }
}
