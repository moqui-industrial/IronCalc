//! Quantiles of the beta distribution, and of those that are made of it. The
//! search of `statrs` for one goes on without an end for some large parameters,
//! and nothing can stop it. This is the same search, with an end.

use statrs::distribution::{ContinuousCDF, Normal};
use statrs::function::beta::{beta_reg, checked_beta_reg, ln_beta};

/// The largest shape of the gamma distribution, and mean of the Poisson one,
/// whose sum is added up: the terms grow with its square root.
pub(super) const MAX_SHAPE: f64 = 1e12;

/// The largest shape of the beta distribution that is looked through by halves.
const MAX_HALVED: f64 = 1e10;

/// The steps of a search. One that finds a quantile takes some tens.
const MAX_STEPS: usize = 10_000;

/// The quantile `p` of the beta distribution with the shapes `a` and `b`.
pub(super) fn beta(a: f64, b: f64, p: f64) -> f64 {
    search(a, b, p).unwrap_or_else(|| halve(a, b, p))
}

/// The quantile `p` of the F distribution.
pub(super) fn fisher(df1: f64, df2: f64, p: f64) -> f64 {
    let z = beta(df1 / 2.0, df2 / 2.0, p);
    df2 / (df1 * (1.0 / z - 1.0))
}

/// The quantile `p` of Student's t distribution.
pub(super) fn student(df: f64, p: f64) -> f64 {
    let upper = p >= 0.5;
    let tail = if upper { 1.0 - p } else { p };
    let Some(y) = search(0.5 * df, 0.5, 2.0 * tail) else {
        return normal(df, p);
    };
    let t = (df * (1.0 - y) / y).sqrt();
    if upper {
        t
    } else {
        -t
    }
}

/// Newton's method as `statrs` has it in `inv_beta_reg` (MIT licence, after the
/// algorithms AS 64 and AS 109 and the remark AS R83 of the Royal Statistical
/// Society), so that it finds the same. None when it does not come to an end.
fn search(mut a: f64, mut b: f64, mut x: f64) -> Option<f64> {
    const LEAST: f64 = 1e-30;
    if x == 0.0 || x == 1.0 {
        return Some(x);
    }
    let ln_beta = ln_beta(a, b);
    let flip = 0.5 < x;
    if flip {
        std::mem::swap(&mut a, &mut b);
        x = 1.0 - x;
    }

    // Where to start
    let mut p = (-(x * x).ln()).sqrt();
    let mut q = p - (2.30753 + 0.27061 * p) / (1.0 + (0.99229 + 0.04481 * p) * p);
    if 1.0 < a && 1.0 < b {
        let r = (q * q - 3.0) / 6.0;
        let s = 1.0 / (2.0 * a - 1.0);
        let t = 1.0 / (2.0 * b - 1.0);
        let h = 2.0 / (s + t);
        let w = q * (h + r).sqrt() / h - (t - s) * (r + 5.0 / 6.0 - 2.0 / (3.0 * h));
        p = a / (a + b * (2.0 * w).exp());
    } else {
        let mut t = 1.0 / (9.0 * b);
        t = 2.0 * b * (1.0 - t + q * t.sqrt()).powf(3.0);
        if t <= 0.0 {
            p = 1.0 - ((((1.0 - x) * b).ln() + ln_beta) / b).exp();
        } else {
            t = 2.0 * (2.0 * a + b - 1.0) / t;
            if t <= 1.0 {
                p = (((x * a).ln() + ln_beta) / a).exp();
            } else {
                p = 1.0 - 2.0 / (t + 1.0);
            }
        }
    }
    p = p.clamp(0.0001, 0.9999);

    let exponent = (-5.0 / a / a - 1.0 / x.powf(0.2) - 13.0) as i32;
    let close = if exponent > -30 {
        f64::powi(10.0, exponent)
    } else {
        LEAST
    };
    let (mut q_before, mut square, mut before) = (0.0, 1.0, 1.0);
    let mut steps = 0;
    'found: loop {
        q = checked_beta_reg(a, b, p).ok()?;
        q = (q - x) * (ln_beta + (1.0 - a) * p.ln() + (1.0 - b) * (1.0 - p).ln()).exp();
        if q * q_before <= 0.0 {
            before = if square > LEAST { square } else { LEAST };
        }
        let mut part = 1.0;
        let next = loop {
            let next = loop {
                steps += 1;
                if steps > MAX_STEPS {
                    return None;
                }
                let step = part * q;
                square = step * step;
                if square < before && (0.0..=1.0).contains(&(p - step)) {
                    break p - step;
                }
                part /= 3.0;
            };
            if before <= close || q * q <= close {
                p = next;
                break 'found;
            }
            if next != 0.0 && next != 1.0 {
                break next;
            }
            part /= 3.0;
        };
        if next == p {
            break;
        }
        p = next;
        q_before = q;
    }
    Some(if flip { 1.0 - p } else { p })
}

/// The quantile by halves, until no number is left between. Not a number for
/// shapes so large that the distribution itself is not known well enough.
fn halve(a: f64, b: f64, p: f64) -> f64 {
    if a.max(b) > MAX_HALVED {
        return f64::NAN;
    }
    let (mut low, mut high) = (0.0, 1.0);
    loop {
        let middle = low + (high - low) / 2.0;
        if middle <= low || middle >= high {
            return middle;
        }
        if beta_reg(a, b, middle) < p {
            low = middle;
        } else {
            high = middle;
        }
    }
}

/// The quantile of Student's t distribution with many degrees of freedom: that
/// of the normal one and what is left of its expansion in `1 / df`.
fn normal(df: f64, p: f64) -> f64 {
    let Ok(normal) = Normal::new(0.0, 1.0) else {
        return f64::NAN;
    };
    let z = normal.inverse_cdf(p);
    let first = (z.powi(3) + z) / 4.0;
    let second = (5.0 * z.powi(5) + 16.0 * z.powi(3) + 3.0 * z) / 96.0;
    z + first / df + second / (df * df)
}

#[cfg(test)]
mod tests {
    use super::*;
    use statrs::function::beta::inv_beta_reg;

    #[test]
    fn the_search_finds_what_statrs_finds() {
        for a in [0.1, 0.5, 1.0, 1.5, 3.0, 40.0, 900.0, 5000.0] {
            for b in [0.2, 0.5, 1.0, 2.5, 70.0, 4000.0] {
                for p in [0.0, 1e-6, 0.01, 0.3, 0.5, 0.77, 0.999, 1.0] {
                    let expected = inv_beta_reg(a, b, p);
                    let found = beta(a, b, p);
                    // `statrs` may be built with other elementary functions
                    assert!((found - expected).abs() <= 1e-10 * expected, "{a} {b} {p}");
                }
            }
        }
    }

    #[test]
    fn a_search_without_an_end_gives_a_quantile_all_the_same() {
        // As another program has them
        for (a, b, p, quantile) in [
            (3.0, 1e6, 0.4, 2.285072008148943e-6),
            (2e4, 2e4, 0.975, 0.5048998229432714),
            (5e8, 5e8, 0.4, 0.4999959942302106),
        ] {
            for found in [beta(a, b, p), halve(a, b, p)] {
                assert!((found / quantile - 1.0).abs() < 1e-4, "{found} {quantile}");
            }
        }
        assert!(beta(0.999, 1e300, 0.5).is_nan());
        assert!((normal(1e18, 0.975) - 1.959963984540054).abs() < 1e-12);
        let df = 5000.0;
        assert!((normal(df, 0.975) - student(df, 0.975)).abs() < 1e-7);
    }
}
