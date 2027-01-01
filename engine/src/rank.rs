//! What the web thinks of a page: who points to it, and what the web thinks of those. (PageRank, once over sites and once over pages.)

use crate::crawl::store::Store;
use anyhow::Result;
use std::collections::HashMap;

/// Everybody's share after walking around at random for long enough.
fn walk(nodes: usize, from: &[u32], to: &[u32], share: &[f32]) -> Vec<f32> {
    let n = nodes as f32;
    let mut out = vec![0f32; nodes];
    for (f, s) in from.iter().zip(share) {
        out[*f as usize] += s;
    }
    let mut now = vec![1.0 / n; nodes];
    for _ in 0..30 {
        // Who points nowhere starts again anywhere.
        let lost: f32 = now.iter().zip(&out).filter(|(_, o)| **o == 0.0).map(|(r, _)| r).sum();
        let mut next = vec![0.15 / n + 0.85 * lost / n; nodes];
        for ((f, t), s) in from.iter().zip(to).zip(share) {
            next[*t as usize] += 0.85 * now[*f as usize] * s / out[*f as usize];
        }
        let moved: f32 = now.iter().zip(&next).map(|(a, b)| (a - b).abs()).sum();
        now = next;
        if moved < 1e-4 {
            break;
        }
    }
    now
}

/// 0 to 1, on a scale where each step is as many times more as the one before.
fn even_out(all: &mut [f32]) {
    let (lo, hi) = all.iter().fold((f32::MAX, 0f32), |(lo, hi), x| (lo.min(*x), hi.max(*x)));
    let wide = (hi / lo.max(1e-20)).ln().max(1.5);
    all.iter_mut().for_each(|x| *x = (*x / lo.max(1e-20)).ln() / wide);
}

pub fn weigh(store: &Store) -> Result<HashMap<u64, u8>> {
    let (mut keys, mut site_of, mut sites) = (vec![], vec![], HashMap::new());
    let mut links: Vec<(u32, u64)> = vec![];
    store.graph(|key, site, to| {
        let n = sites.len() as u32;
        site_of.push(*sites.entry(site).or_insert(n));
        links.extend(to.iter().map(|t| (keys.len() as u32, *t)));
        keys.push(key);
    })?;
    if keys.is_empty() {
        return Ok(HashMap::new());
    }
    let number: HashMap<u64, u32> = keys.iter().enumerate().map(|(i, k)| (*k, i as u32)).collect();
    let (mut from, mut to, mut share) = (vec![], vec![], vec![]);
    let mut between: HashMap<(u32, u32), f32> = HashMap::new();
    for (f, t) in links {
        let Some(&t) = number.get(&t) else { continue };
        let (a, b) = (site_of[f as usize], site_of[t as usize]);
        from.push(f);
        to.push(t);
        // Pointing at yourself is worth less than pointing at somebody else.
        share.push(if a == b { 0.25 } else { 1.0 });
        if a != b {
            *between.entry((a, b)).or_default() += 1.0;
        }
    }
    let mut pages = walk(keys.len(), &from, &to, &share);
    let (mut from, mut to, mut share) = (vec![], vec![], vec![]);
    for ((a, b), n) in between {
        from.push(a);
        to.push(b);
        // A hundred links from one site are not a hundred sites.
        share.push(1.0 + n.ln());
    }
    let mut places = walk(sites.len(), &from, &to, &share);
    even_out(&mut pages);
    even_out(&mut places);
    Ok(keys.iter().enumerate().map(|(i, k)| (*k, ((0.55 * places[site_of[i] as usize] + 0.45 * pages[i]) * 255.0) as u8)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_pointed_at_wins() {
        // 1, 2 and 3 point to 0. 0 points to 1.
        let mut r = walk(4, &[1, 2, 3, 0], &[0, 0, 0, 1], &[1.0; 4]);
        assert!((r.iter().sum::<f32>() - 1.0).abs() < 1e-3);
        assert!(r[0] > r[1] && r[1] > r[2] && r[2] == r[3]);
        even_out(&mut r);
        assert!(r[0] > 0.99 && r[3] < 0.01);
    }
}
