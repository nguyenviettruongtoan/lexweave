//! Place memo columns so no run of L consecutive non-accepting states escapes them.
use crate::compile::{Dfa, DEAD};
type Graph = Vec<Vec<usize>>;

pub struct Cover {
    pub marks: Vec<bool>,
    pub nodes: usize,
    pub optimal: bool,
    pub greedy: Vec<bool>,
}

fn graph(d: &Dfa) -> Graph {
    d.edges
        .iter()
        .enumerate()
        .map(|(i, row)| {
            if i == 0 || d.accept[i].is_some() {
                return vec![];
            }
            let mut neighbors: Vec<_> = row
                .iter()
                .copied()
                .filter(|&j| j != DEAD && d.accept[j].is_none())
                .collect();
            neighbors.sort_unstable();
            neighbors.dedup();
            neighbors
        })
        .collect()
}

// Find a length-L vertex walk. Paths with repeated states count too.
fn witness(g: &Graph, marked: &[bool], length: usize) -> Option<Vec<usize>> {
    let mut layers = vec![vec![DEAD; g.len()]; length];
    for (i, &m) in marked.iter().enumerate() {
        if !m {
            layers[0][i] = i
        }
    }
    for level in 1..length {
        for (i, edges) in g.iter().enumerate() {
            if marked[i] {
                continue;
            }
            if let Some(&j) = edges.iter().find(|&&j| layers[level - 1][j] != DEAD) {
                layers[level][i] = j;
            }
        }
    }
    let mut i = layers[length - 1].iter().position(|&j| j != DEAD)?;
    let mut path = Vec::new();
    for level in (0..length).rev() {
        path.push(i);
        i = layers[level][i];
    }
    Some(path)
}

fn size(m: &[bool]) -> usize {
    m.iter().filter(|&&v| v).count()
}

struct Search<'a> {
    g: &'a Graph,
    length: usize,
    best: Vec<bool>,
    nodes: usize,
    budget: usize,
    exhausted: bool,
}

impl Search<'_> {
    fn branch(&mut self, chosen: &mut [bool], count: usize) {
        if count >= size(&self.best) {
            return;
        }
        if self.nodes >= self.budget {
            self.exhausted = true;
            return;
        }
        self.nodes += 1;
        let Some(mut path) = witness(self.g, chosen, self.length) else {
            self.best = chosen.to_vec();
            return;
        };
        // Each disjoint witness needs a distinct extra column.
        let mut blocked = chosen.to_vec();
        let mut lower = count + 1;
        for &v in &path {
            blocked[v] = true
        }
        while lower < size(&self.best) {
            let Some(next) = witness(self.g, &blocked, self.length) else {
                break;
            };
            for v in next {
                blocked[v] = true
            }
            lower += 1;
        }
        if lower >= size(&self.best) {
            return;
        }
        path.sort_unstable();
        path.dedup();
        for v in path {
            chosen[v] = true;
            self.branch(chosen, count + 1);
            chosen[v] = false;
            if self.exhausted {
                break;
            }
        }
    }
}

pub fn plan(d: &Dfa, length: usize, budget: usize) -> Cover {
    let g = graph(d);
    solve(&g, length, budget)
}

fn solve(g: &Graph, length: usize, budget: usize) -> Cover {
    let mut greedy = vec![false; g.len()];
    while let Some(path) = witness(g, &greedy, length) {
        let v = path[length / 2];
        greedy[v] = true;
    }
    let mut search = Search {
        g,
        length,
        best: greedy.clone(),
        nodes: 0,
        budget,
        exhausted: false,
    };
    search.branch(&mut vec![false; g.len()], 0);
    assert!(witness(g, &search.best, length).is_none());
    Cover {
        marks: search.best,
        optimal: !search.exhausted,
        nodes: search.nodes,
        greedy,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn longest(g: &Graph, mask: usize, v: usize, left: usize) -> bool {
        if mask >> v & 1 != 0 {
            return false;
        }
        left == 1 || g[v].iter().any(|&w| longest(g, mask, w, left - 1))
    }
    #[test]
    fn exhaustive() {
        let mut seed = 733u64;
        for case in 0..240 {
            let n = 2 + case % 7;
            let length = 2 + case % 5;
            let mut g = vec![vec![]; n];
            for row in &mut g {
                for v in 0..n {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    if seed >> 62 == 0 {
                        row.push(v)
                    }
                }
            }
            let optimum = (0..1usize << n)
                .filter(|&mask| !(0..n).any(|v| longest(&g, mask, v, length)))
                .map(|x| x.count_ones() as usize)
                .min()
                .unwrap();
            let result = solve(&g, length, 100000);
            assert!(result.optimal);
            assert_eq!(size(&result.marks), optimum);
        }
    }
    #[test]
    fn fallback() {
        let graph = vec![vec![1], vec![0]];
        let c = solve(&graph, 4, 0);
        assert!(!c.optimal && size(&c.marks) == 1);
    }
}
