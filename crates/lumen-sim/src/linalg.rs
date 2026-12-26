//! Linear equation solvers shared by the domain solvers.

use crate::Decimal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Singular;

/// Solve a * x = b in place (b becomes x) by Gaussian elimination with partial pivoting.
/// shortcut: dense O(n^3), fine up to ~1000 unknowns; switch to sparse LU (as SPICE does) for bigger systems.
pub fn solve(a: &mut [Vec<Decimal>], b: &mut [Decimal]) -> Result<(), Singular> {
    let n = b.len();
    let scale = a.iter().flatten().fold(0.0, |m: Decimal, v| m.max(v.abs()));
    if n == 0 { return Ok(()); }
    if scale == 0.0 || !scale.is_finite() { return Err(Singular); }
    for col in 0..n {
        let p = (col..n).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs())).unwrap();
        if a[p][col].abs() <= scale * 1e-14 { return Err(Singular); }
        a.swap(col, p);
        b.swap(col, p);
        let pivot = a[col].clone();
        for row in col + 1..n {
            let f = a[row][col] / pivot[col];
            if f == 0.0 { continue; }
            for (x, &pk) in a[row][col..].iter_mut().zip(&pivot[col..]) { *x -= f * pk; }
            b[row] -= f * b[col];
        }
    }
    for row in (0..n).rev() {
        let s: Decimal = (row + 1..n).map(|k| a[row][k] * b[k]).sum();
        b[row] = (b[row] - s) / a[row][row];
    }
    Ok(())
}

/// Solve a tridiagonal system in O(n) (Thomas algorithm). `lower[0]` and `upper[n-1]` are unused.
/// Needs a diagonally dominant matrix (true for the diffusion and wave matrices that use it).
pub fn solve_tridiagonal(lower: &[Decimal], diag: &[Decimal], upper: &[Decimal], rhs: &mut [Decimal]) {
    let n = rhs.len();
    let mut c = vec![0.0; n];
    let mut beta = diag[0];
    rhs[0] /= beta;
    for i in 1..n {
        c[i - 1] = upper[i - 1] / beta;
        beta = diag[i] - lower[i] * c[i - 1];
        rhs[i] = (rhs[i] - lower[i] * rhs[i - 1]) / beta;
    }
    for i in (0..n - 1).rev() { rhs[i] -= c[i] * rhs[i + 1]; }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_solve_with_pivoting() {
        // First pivot is 0, so this fails without row swaps.
        let mut a = vec![vec![0.0, 2.0, 1.0], vec![1.0, 1.0, 1.0], vec![2.0, 1.0, 3.0]];
        let mut b = vec![5.0, 6.0, 13.0];
        solve(&mut a, &mut b).unwrap();
        let a0 = [[0.0, 2.0, 1.0], [1.0, 1.0, 1.0], [2.0, 1.0, 3.0]];
        for (row, rhs) in a0.iter().zip([5.0, 6.0, 13.0]) {
            let lhs: Decimal = row.iter().zip(&b).map(|(r, x)| r * x).sum();
            assert!((lhs - rhs).abs() < 1e-12);
        }
    }

    #[test]
    fn singular_is_reported() {
        let mut a = vec![vec![1.0, 2.0], vec![2.0, 4.0]];
        assert_eq!(solve(&mut a, &mut [1.0, 2.0]), Err(Singular));
    }

    #[test]
    fn tridiagonal_matches_dense() {
        let (l, d, u) = (vec![0.0, -1.0, -1.0, -1.0], vec![4.0; 4], vec![-1.0, -1.0, -1.0, 0.0]);
        let mut x = vec![1.0, 2.0, 3.0, 4.0];
        solve_tridiagonal(&l, &d, &u, &mut x);
        let mut a: Vec<Vec<Decimal>> = (0..4usize).map(|i| (0..4usize).map(|j| if i == j { 4.0 } else if i.abs_diff(j) == 1 { -1.0 } else { 0.0 }).collect()).collect();
        let mut y = vec![1.0, 2.0, 3.0, 4.0];
        solve(&mut a, &mut y).unwrap();
        for (p, q) in x.iter().zip(&y) { assert!((p - q).abs() < 1e-12); }
    }
}
