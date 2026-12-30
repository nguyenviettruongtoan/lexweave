use crate::compile::{Dfa, DEAD};

#[derive(Default, Debug)]
pub struct Stats {
    pub bytes: usize,
    pub steps: u64,
    pub replay: u64,
    pub hits: usize,
    pub tokens: usize,
    pub errors: usize,
    pub digest: u64,
}

pub fn scan(
    d: &Dfa,
    input: &[u8],
    marks: &[bool],
    mut emit: impl FnMut(usize, usize, Option<usize>),
) -> Result<Stats, String> {
    let stride = input.len().div_ceil(64);
    let mut words = 0;
    let mut base = vec![DEAD; marks.len()];
    for (i, &mark) in marks.iter().enumerate() {
        if mark {
            base[i] = words;
            words += stride
        }
    }
    if words > 32 * 1024 * 1024 {
        return Err("bitmap exceeds 256 MiB".into());
    }
    let mut memo = vec![0u64; words];
    let mut stats = Stats {
        bytes: words * 8,
        ..Default::default()
    };
    let mut start = 0;
    while start < input.len() {
        let (mut state, mut at) = (0, start);
        let (mut saved, mut end) = (0, start);
        while at < input.len() {
            stats.steps += 1;
            let next = d.edges[state][input[at] as usize];
            if next == DEAD {
                break;
            }
            state = next;
            at += 1;
            if d.accept[state].is_some() {
                saved = state;
                end = at;
            } else if base[state] != DEAD
                && memo[base[state] + (at - 1) / 64] & (1 << ((at - 1) % 64)) != 0
            {
                stats.hits += 1;
                break;
            }
        }
        // The suffix after the last accept never reached another accept.
        // Recreate it in constant scratch space, including a possible cache hit.
        if words > 0 {
            let mut q = saved;
            for (i, &byte) in input[end..at].iter().enumerate() {
                stats.replay += 1;
                q = d.edges[q][byte as usize];
                if base[q] != DEAD {
                    let offset = end + i;
                    memo[base[q] + offset / 64] |= 1 << (offset % 64);
                }
            }
        }
        let rule = d.accept[saved];
        if rule.is_none() {
            end = start + 1;
            stats.errors += 1
        }
        stats.tokens += 1;
        stats.digest = stats
            .digest
            .wrapping_mul(1000003)
            .wrapping_add((end as u64) << 16 | rule.unwrap_or(65535) as u64);
        emit(start, end, rule);
        start = end;
    }
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{compile::compile, cover::plan};
    #[test]
    fn repeated_start_closure() {
        let d = compile("TAIL a*b").unwrap();
        let s = scan(&d, &vec![b'a'; 8192], &plan(&d, 4, 100).marks, |_, _, _| {}).unwrap();
        assert_eq!(s.errors, 8192);
        assert!(s.steps < 17000);
    }
    #[test]
    fn rollback() {
        let d = compile("PAIR ab\nLONG (ab)+c\nANY .").unwrap();
        let input = b"ab".repeat(50000);
        let marks = plan(&d, 8, 1000).marks;
        let s = scan(&d, &input, &marks, |a, b, r| {
            assert_eq!(b - a, 2);
            assert_eq!(r, Some(0))
        })
        .unwrap();
        assert!(s.steps <= 4 * input.len() as u64 && s.hits > 49000);
    }
    #[test]
    fn errors_and_ties() {
        let d = compile(
            r"X a|b
Y [a-c]
Z (abc)?\xFF",
        )
        .unwrap();
        let mut tokens = vec![];
        scan(&d, b"aaabc\xff\0c", &plan(&d, 3, 100).marks, |a, b, r| {
            tokens.push((a, b, r))
        })
        .unwrap();
        assert_eq!(
            tokens,
            vec![
                (0, 1, Some(0)),
                (1, 2, Some(0)),
                (2, 6, Some(2)),
                (6, 7, None),
                (7, 8, Some(1))
            ]
        );
    }
    #[test]
    fn rejects() {
        for s in [
            "", "A a*", "A (a|)", "B [b-a]", "A [", "E (", "A a)", "A ?", "A x\nA y", "A a**",
            "ERROR b", r"A \xgg",
        ] {
            assert!(compile(s).is_err(), "{s}")
        }
    }
}
