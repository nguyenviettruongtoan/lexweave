//! Thompson fragments and epsilon-closed subset construction over bytes.
use std::collections::{HashMap, HashSet};

const MAX_NFA: usize = 1024;
pub const DEAD: usize = usize::MAX;
pub struct Dfa {
    pub names: Vec<String>,
    pub accept: Vec<Option<usize>>,
    pub edges: Vec<[usize; 256]>,
}

#[derive(Default)]
struct Node {
    eps: Vec<usize>,
    edge: Option<(Box<[bool; 256]>, usize)>,
    accept: Option<usize>,
}

struct Parser<'a> {
    input: &'a [u8],
    nodes: &'a mut Vec<Node>,
}

type Fragment = (usize, usize);
impl Parser<'_> {
    fn take(&mut self) -> Result<u8, String> {
        let (&b, rest) = self
            .input
            .split_first()
            .ok_or("unexpected end of pattern")?;
        self.input = rest;
        Ok(b)
    }

    fn eat(&mut self, c: u8) -> bool {
        if self.input.first() == Some(&c) {
            self.input = &self.input[1..];
            true
        } else {
            false
        }
    }

    fn node(&mut self) -> Result<usize, String> {
        if self.nodes.len() >= MAX_NFA {
            return Err("NFA exceeds 1024 nodes".into());
        }
        self.nodes.push(Node::default());
        Ok(self.nodes.len() - 1)
    }

    fn literal(&mut self) -> Result<u8, String> {
        if !self.eat(b'\\') {
            return self.take();
        }
        match self.take()? {
            b'n' => Ok(b'\n'),
            b't' => Ok(b'\t'),
            b'r' => Ok(b'\r'),
            b'x' => {
                let a = self.take()? as char;
                let b = self.take()? as char;
                Ok((16 * a.to_digit(16).ok_or("bad hex escape")?
                    + b.to_digit(16).ok_or("bad hex escape")?) as u8)
            }
            x if x.is_ascii_alphanumeric() => Err("unsupported escape".into()),
            x => Ok(x),
        }
    }

    fn atom(&mut self, depth: usize) -> Result<Fragment, String> {
        if self.eat(b'(') {
            if depth >= 32 {
                return Err("nesting exceeds 32".into());
            }
            let pair = self.alt(depth + 1)?;
            if !self.eat(b')') {
                return Err("unclosed group".into());
            }
            return Ok(pair);
        }
        let mut mask = Box::new([false; 256]);
        if self.eat(b'[') {
            let inverse = self.eat(b'^');
            if self.input.first() == Some(&b']') {
                return Err("empty class".into());
            }
            while !self.eat(b']') {
                let lo = self.literal()?;
                let hi = if self.input.starts_with(b"-") && !self.input.starts_with(b"-]") {
                    self.take()?;
                    self.literal()?
                } else {
                    lo
                };
                if hi < lo {
                    return Err("reversed range".into());
                }
                mask[lo as usize..=hi as usize].fill(true);
            }
            if inverse {
                for bit in mask.iter_mut() {
                    *bit = !*bit
                }
            }
        } else if self.eat(b'.') {
            mask.fill(true);
        } else {
            if matches!(
                self.input.first(),
                Some(b'*' | b'+' | b'?' | b']' | b'^' | b'$' | b'{' | b'}')
            ) {
                return Err("unexpected metacharacter".into());
            }
            mask[self.literal()? as usize] = true;
        }
        let a = self.node()?;
        let b = self.node()?;
        self.nodes[a].edge = Some((mask, b));
        Ok((a, b))
    }

    fn seq(&mut self, depth: usize) -> Result<Fragment, String> {
        let mut result: Option<Fragment> = None;
        while !matches!(self.input.first(), None | Some(b'|' | b')')) {
            let (a, b) = self.atom(depth)?;
            let (start, end) = if let Some(&op @ (b'?' | b'+' | b'*')) = self.input.first() {
                self.take()?;
                let start = self.node()?;
                let end = self.node()?;
                self.nodes[start].eps.push(a);
                self.nodes[b].eps.push(end);
                if op != b'+' {
                    self.nodes[start].eps.push(end)
                }
                if op != b'?' {
                    self.nodes[b].eps.push(a)
                }
                (start, end)
            } else {
                (a, b)
            };
            result = Some(if let Some((head, tail)) = result {
                self.nodes[tail].eps.push(start);
                (head, end)
            } else {
                (start, end)
            });
        }
        result.ok_or_else(|| "empty alternative".into())
    }

    fn alt(&mut self, depth: usize) -> Result<Fragment, String> {
        let mut pair = self.seq(depth)?;
        while self.eat(b'|') {
            let rhs = self.seq(depth)?;
            let head = self.node()?;
            let tail = self.node()?;
            self.nodes[head].eps.extend([pair.0, rhs.0]);
            self.nodes[pair.1].eps.push(tail);
            self.nodes[rhs.1].eps.push(tail);
            pair = (head, tail);
        }
        Ok(pair)
    }
}

fn closure(nodes: &[Node], mut stack: Vec<usize>) -> Vec<usize> {
    let mut active = vec![false; nodes.len()];
    let mut states = Vec::new();
    while let Some(i) = stack.pop() {
        if !active[i] {
            active[i] = true;
            stack.extend(&nodes[i].eps);
            if nodes[i].edge.is_some() || nodes[i].accept.is_some() {
                states.push(i)
            }
        }
    }
    states.sort_unstable();
    states
}

pub fn compile(spec: &str) -> Result<Dfa, String> {
    let mut nodes = vec![Node::default()];
    let mut names = Vec::new();
    let mut seen = HashSet::new();
    for (i, line) in spec.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, pattern) = line
            .split_once(' ')
            .ok_or_else(|| format!("line {}: expected NAME pattern", i + 1))?;
        if name.is_empty()
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || name == "ERROR"
            || !seen.insert(name)
            || !pattern.is_ascii()
            || pattern.len() > 4096
        {
            return Err(format!(
                "line {}: invalid or duplicate name, non-ASCII or oversized pattern",
                i + 1
            ));
        }
        let mut p = Parser {
            input: pattern.as_bytes(),
            nodes: &mut nodes,
        };
        let (a, b) = p.alt(0).map_err(|e| format!("line {}: {}", i + 1, e))?;
        if !p.input.is_empty() {
            return Err(format!("line {}: stray closing parenthesis", i + 1));
        }
        nodes[0].eps.push(a);
        nodes[b].accept = Some(names.len());
        names.push(name.to_owned());
    }
    if names.is_empty() {
        return Err("empty rule list".into());
    }
    let first = closure(&nodes, vec![0]);
    // Zero is exclusively the fresh start. A loop like a*b may revisit
    // the same closure after consuming input and must then be memoizable.
    let mut ids = HashMap::new();
    let mut subsets = vec![first];
    let mut dfa = Dfa {
        names,
        accept: Vec::new(),
        edges: Vec::new(),
    };
    while dfa.edges.len() < subsets.len() {
        let active = &subsets[dfa.edges.len()];
        let rule = active.iter().filter_map(|&s| nodes[s].accept).min();
        if dfa.edges.is_empty() && rule.is_some() {
            return Err("a rule accepts empty input".into());
        }
        dfa.accept.push(rule);
        let mut next = vec![Vec::new(); 256];
        for &i in active {
            if let Some((mask, target)) = &nodes[i].edge {
                for (byte, states) in next.iter_mut().enumerate() {
                    if mask[byte] {
                        states.push(*target)
                    }
                }
            }
        }
        let mut row = [DEAD; 256];
        for (byte, states) in next.into_iter().enumerate() {
            if states.is_empty() {
                continue;
            }
            let key = closure(&nodes, states);
            row[byte] = if let Some(&id) = ids.get(&key) {
                id
            } else {
                if subsets.len() >= 512 {
                    return Err("DFA exceeds 512 states".into());
                }
                let id = subsets.len();
                ids.insert(key.clone(), id);
                subsets.push(key);
                id
            };
        }
        dfa.edges.push(row);
    }
    Ok(dfa)
}
