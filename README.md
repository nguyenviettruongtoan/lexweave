# LexWeave

**How many failure bits does longest-match lexing need?** Compile a byte grammar, choose where to remember failed lookahead and inspect the trade between bitmap size and redundant transitions. Rust, zero external crates.

A scanner can read a whole file to look for a terminator, emit one byte when it fails, then do almost the same work at the next byte. LexWeave puts a bound on how far an unsuccessful walk can run **between memo opportunities**. One hit can terminate the entire lookahead.

![Terminal capture of the two plans and the resulting token stream](docs/run.png)

## Try it

Tested on Linux with Rust 1.100 and Python 3.10 (standard library for the study). Run at the repository root.

```sh
cargo build --release --locked --offline
cargo test --locked --offline
python3 examples/tour.py
target/release/lexweave inspect examples/chain.lex 8
target/release/lexweave scan examples/record.lex 8 examples/sample.txt cover
target/release/lexweave bench examples/json.lex 8 examples/sample.txt full
python3 study/check.py
python3 study/run.py pilot
python3 study/run.py test
```

The last two commands fetch hash-checked [Vega datasets](https://github.com/vega/vega-datasets/tree/main/data) and write under `out/`. The bench command accepts arbitrary bytes, including malformed input. The tour shows the first two plans and half-open byte offsets. Actual inspection output for the chain:

```text
LEXWEAVE   /   4 rules   53 DFA states   L = 8
columns    full  48   greedy   9   cover   6
search     129 nodes   optimal = true
marked     [2, 10, 18, 27, 36, 44]
```

## Grammar and execution

One rule per line. Separate a unique alphanumeric or underscore name from its ASCII pattern by one space. Extra spaces are literal. Blank lines and lines beginning with # are ignored. Supported operators include grouping, alternation, concatenation, single postfix * + ?, classes with ranges and leading negation, dot (all bytes), escaped punctuation, \n \r \t and \xHH. Rule order breaks longest-match ties. A missed byte becomes one ERROR token. Nullable rules fail at compile time. The JSON example groups quoted keys with the colon. It performs lexical analysis only.

```text
rules → Thompson fragments → subset DFA ──→ byte scanner → TSV spans
                                 │               ↑
                        non-final graph → walk cover → failure bits
```

**Policies.** plain resumes at the last accept and may take quadratic time. full puts one bit per input position at each non-initial non-final state. greedy repeatedly picks the midpoint of an uncovered walk. cover starts there and uses branch and bound. L (2–32) counts vertices, including repetitions. It only influences the last two policies.

**Solver.** Dynamic programming finds a walk of L unmarked non-final states or certifies there is none. A layer records a successor that can finish the remaining walk. Every valid solution must mark at least one distinct vertex on the witness. Branch over these choices and prune with a packing of vertex-disjoint witnesses. After 5,000 search nodes the feasible incumbent survives, with optimal=false if work remains. The final walk check always runs. Optimality refers to this DFA and this sufficient constraint. An acyclic chain can need marks here even though it already scans in linear time.

**Why it works.** A bit at (state, consumed offset) means no further accepting state can be reached on this fixed suffix. Stopping at such a bit preserves the last acceptance. After a dead transition, EOF or a known failure, replay just the successful transitions past the last acceptance (from start if none), setting bits for marked states. Induction on token starts proves every written bit valid. This second walk avoids an input-sized undo stack.

Across n bytes, transitions up to each last accept total at most n. For the failed tails, each complete group of L transitions contains a mark. Each fresh marked pair can occur only once before being cached, and each token can end on at most one prior hit. There are at most kn fresh pairs for k columns and at most n incomplete groups. Including replay, scan work is O(n L (k+1)) for cover and greedy, linear for a fixed grammar and L. The bitmap requests 8k ceil(n/64) bytes plus O(states) metadata. Compile and search are separate, potentially exponential costs.

## Measurements

Hypothesis: sparse columns keep the linear bound while reducing bitmap allocation against full, at the cost of extra work on some walks. We vary only cache policy with identical DFA, priority, replay where applicable and output digest. No third-party scanner was timed.

Pilot inputs were cars and three 1,024-byte runs. L=8 halved the chain bitmap versus L=4 and kept mixed moves within 11% of full. L=16 exceeded that overhead. Test uses distinct files and lengths with the same grammars. Synthetic cases use repeated lowercase a, a successfully terminated frame, or an unterminated JSON string. Five in-process trials each. Median scan milliseconds include allocation, instrumentation and digest, excluding planning, file I/O and output formatting. Fixed run order and VM noise make close timings tentative. Bitmap is logical allocation, not resident memory.

| Test | plain ms | full ms | greedy ms | cover ms | full → cover bitmap bytes |
|---|---:|---:|---:|---:|---:|
| population | 0.058 | 0.070 | 0.074 | 0.069 | 58,888 → 6,928 |
| earthquakes | 3.060 | 3.753 | 3.633 | 3.705 | 2,592,296 → 304,976 |
| chain 16,384 | 3.529 | 6.873 | 6.092 | 5.707 | 98,304 → 12,288 |
| record 16,384 | 377.820 | 0.857 | 0.762 | 0.771 | 131,072 → 28,672 |
| mixed 16,384 | 631.535 | 5.849 | 5.801 | 5.517 | 190,464 → 34,816 |
| terminated | 0.175 | 0.211 | 0.204 | 0.202 | 524,800 → 114,800 |
| broken | 0.505 | 0.786 | 0.776 | 0.780 | 212,568 → 25,008 |

Plain won on both public files. On mixed 16,384, cover required 1,358,150 moves (steps plus replay) against full's 1,227,394. Search saved two columns over greedy on record and three on chain but none on mixed or JSON. Both record and mixed hit the search cap. The benchmark compares repeated scanning costs. A short one-off invocation may spend most of its time planning.

Rust tests include exhaustive subset comparison on 240 directed graphs and a restart-loop regression. Python enumerates every nonempty prefix using fullmatch for 300 seeded grammar/input pairs and checks every emitted token for all four policies. The larger study compares counts and a rolling output fingerprint, a weaker check.

[Raw pilot](results/pilot.csv) · [All 260 test rows](results/test.csv) · [Vietnamese research report](docs/study.docx)

## Context and limits

[Reps](https://doi.org/10.1145/276393.276394) introduced linear maximal munch with memoization. [SciLex](https://github.com/RECHE23/scilex) describes whole-source DFA memoization. [Prudence](https://github.com/jwriteclub/prudence/blob/v0.2.2/internal/lexer/dfa.go) switches to caching long walks. [Munch](https://github.com/nnidhogg/munch/blob/master/docs/limits.md) documents the cost of rereading. [recheck](https://github.com/makenowjust-labs/recheck/blob/main/website/docs/internals/matching-acceleration.mdx) discusses selective caching at NFA joins and [MFN](https://arxiv.org/abs/2606.26678) targets cycles. Here the optimization explicitly covers finite walks of a chosen length in the non-accepting DFA subgraph and reports whether minimality was proved.

Batch byte input only. No modes, captures or Unicode character semantics. Limits are 64 KiB of rules, 4,096 bytes per pattern, nesting 32, 1,024 NFA nodes, 512 DFA states, 64 MiB input and 256 MiB bitmap. Subset explosion can reject compact expressions. Use plain only on bounded workloads. MIT covers the code. Downloaded data retains its source terms.
