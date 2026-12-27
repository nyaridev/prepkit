//! Exact Euclidean distance transform (Felzenszwalb & Huttenlocher) that says, for every pixel, which site is nearest.
//! Each row's nearest site first, then columns with those distances as costs. Of sites equally near, the topmost row's
//! wins, and in it the leftmost. Whole numbers throughout, and buffers shared by all columns: this is most of the time an
//! image takes.

/// No site in this row.
const NONE: u32 = u32::MAX;
/// Columns read and written together, so a large image isn't crossed top to bottom for each one.
const BLOCK: usize = 16;

/// For every pixel, the index (`y * width + x`) of the nearest site: a `sites` value other than 0. At least one has to
/// be there.
pub fn nearest_sites(sites: &[u8], width: usize, height: usize) -> Vec<u32> {
    let mut nearest_x = vec![NONE; width * height];
    let mut rows = Vec::new();
    for (y, (row, nearest)) in sites.chunks_exact(width).zip(nearest_x.chunks_exact_mut(width)).enumerate() {
        if nearest_in_row(row, nearest) {
            rows.push(y);
        }
    }

    let mut result = vec![0u32; width * height];
    let mut costs = vec![0i64; BLOCK * rows.len()];
    let mut owners = vec![0u32; BLOCK * height];
    let mut envelope = Vec::with_capacity(rows.len());
    for left in (0..width).step_by(BLOCK) {
        let columns = BLOCK.min(width - left);
        for (i, y) in rows.iter().enumerate() {
            let nearest = &nearest_x[y * width + left..][..columns];
            for (column, x) in nearest.iter().enumerate() {
                let distance = i64::from(*x) - (left + column) as i64;
                costs[column * rows.len() + i] = distance * distance;
            }
        }
        for column in 0..columns {
            let costs = &costs[column * rows.len()..][..rows.len()];
            nearest_rows(&rows, costs, &mut envelope, &mut owners[column * height..][..height]);
        }
        for y in 0..height {
            for (column, site) in result[y * width + left..][..columns].iter_mut().enumerate() {
                let row = owners[column * height + y] as usize * width;
                *site = row as u32 + nearest_x[row + left + column];
            }
        }
    }
    result
}

/// The nearest site of each place in one row. Returns whether the row has any.
fn nearest_in_row(row: &[u8], nearest: &mut [u32]) -> bool {
    let mut last = NONE;
    for (x, (site, nearest)) in row.iter().zip(nearest.iter_mut()).enumerate() {
        if *site != 0 {
            last = x as u32;
        }
        *nearest = last;
    }
    if last == NONE {
        return false;
    }
    let mut next = NONE;
    for (x, (site, nearest)) in row.iter().zip(nearest.iter_mut()).enumerate().rev() {
        let x = x as u32;
        if *site != 0 {
            next = x;
        }
        if next != NONE && (*nearest == NONE || next - x < x - *nearest) {
            *nearest = next;
        }
    }
    true
}

/// A parabola of the lower envelope: its row, its height there, and where it starts to be the lowest, as a fraction.
struct Parabola {
    row: i64,
    lift: i64,
    from: (i64, i64),
}

/// For each place in one column, the row whose site is nearest: `rows` have sites, `costs` far to the side.
fn nearest_rows(rows: &[usize], costs: &[i64], envelope: &mut Vec<Parabola>, owners: &mut [u32]) {
    envelope.clear();
    for (row, cost) in rows.iter().zip(costs) {
        let row = *row as i64;
        let lift = cost + row * row;
        let from = loop {
            let Some(previous) = envelope.last() else { break (0, 1) };
            let from = (lift - previous.lift, 2 * (row - previous.row));
            // Fractions with positive denominators, compared without dividing.
            if envelope.len() == 1 || from.0 * previous.from.1 > previous.from.0 * from.1 {
                break from;
            }
            envelope.pop();
        };
        envelope.push(Parabola { row, lift, from });
    }

    let height = owners.len() as i64;
    let mut end = height;
    for (i, parabola) in envelope.iter().enumerate().rev() {
        // At its start it's only as near as the one before, which wins.
        let start = if i == 0 { 0 } else { (parabola.from.0.div_euclid(parabola.from.1) + 1).clamp(0, end) };
        owners[start as usize..end as usize].fill(parabola.row as u32);
        end = start;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny deterministic generator, so the test needs no extra crate.
    fn next(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    #[test]
    fn matches_brute_force_on_random_masks() {
        let mut state = 0x9E37_79B9_7F4A_7C15;
        for _ in 0..400 {
            let width = (next(&mut state) % 40 + 1) as usize;
            let height = (next(&mut state) % 40 + 1) as usize;
            let density = next(&mut state) % 30 + 1;
            let mut sites: Vec<u8> = (0..width * height).map(|_| u8::from(next(&mut state) % 100 < density)).collect();
            let certain = next(&mut state) as usize % sites.len();
            sites[certain] = 1;

            // In reading order the first of the nearest is the one that wins.
            let found: Vec<usize> = (0..sites.len()).filter(|i| sites[*i] != 0).collect();
            for (pixel, site) in nearest_sites(&sites, width, height).into_iter().enumerate() {
                let distance = |site: &usize| {
                    let (x, y) = (pixel % width, pixel / width);
                    x.abs_diff(site % width).pow(2) + y.abs_diff(site / width).pow(2)
                };
                let best = found.iter().min_by_key(|site| distance(site)).unwrap();
                assert_eq!(site as usize, *best, "pixel {pixel} of {width} × {height}");
            }
        }
    }
}
