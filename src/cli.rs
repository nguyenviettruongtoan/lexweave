use crate::{compile::compile, cover::plan, scan::scan};
use std::{
    env,
    fs::File,
    io::{stdout, BufWriter, Read, Write},
    time::Instant,
};

fn load(path: &str, limit: u64) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("{path}: {e}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!("{path} exceeds {limit} bytes"));
    }
    Ok(bytes)
}

pub fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let usage =
        "usage: lexweave inspect RULES L | (scan|bench) RULES L INPUT (cover|greedy|full|plain)";
    if !matches!(args.first().map(String::as_str),Some("inspect") if args.len()==3)
        && !matches!(args.first().map(String::as_str),Some("scan"|"bench") if args.len()==5)
    {
        return Err(usage.into());
    }
    let d =
        compile(std::str::from_utf8(&load(&args[1], 65536)?).map_err(|_| "expected UTF-8 rules")?)?;
    let length = args[2]
        .parse::<usize>()
        .ok()
        .filter(|l| (2..=32).contains(l))
        .ok_or("L must be 2..32")?;
    let full: Vec<_> = d
        .accept
        .iter()
        .enumerate()
        .map(|(i, a)| i != 0 && a.is_none())
        .collect();
    let count = |m: &[bool]| m.iter().filter(|&&x| x).count();
    if args[0] == "inspect" {
        let cover = plan(&d, length, 5000);
        let ids: Vec<_> = (0..full.len()).filter(|&i| cover.marks[i]).collect();
        println!(
            "LEXWEAVE   /   {} rules   {} DFA states   L = {length}",
            d.names.len(),
            full.len()
        );
        println!(
            "columns    full {:3}   greedy {:3}   cover {:3}",
            count(&full),
            count(&cover.greedy),
            ids.len()
        );
        println!(
            "search     {} nodes   optimal = {}",
            cover.nodes, cover.optimal
        );
        println!("marked     {ids:?}");
        return Ok(());
    }
    let input = load(&args[3], 64 << 20)?;
    let marks = match args[4].as_str() {
        "cover" => plan(&d, length, 5000).marks,
        "greedy" => plan(&d, length, 0).greedy,
        "full" => full,
        "plain" => vec![false; full.len()],
        _ => return Err(usage.into()),
    };
    if args[0] == "scan" {
        let mut output = BufWriter::new(stdout().lock());
        let mut status = Ok(());
        scan(&d, &input, &marks, |a, b, r| {
            if status.is_ok() {
                status = writeln!(
                    output,
                    "{a}\t{b}\t{}",
                    r.map(|i| d.names[i].as_str()).unwrap_or("ERROR")
                );
            }
        })?;
        return status
            .and_then(|_| output.flush())
            .map_err(|e| e.to_string());
    }
    println!("trial,policy,L,columns,bytes,bitmap,steps,replay,hits,tokens,errors,digest,ns");
    for i in 0..5 {
        let t = Instant::now();
        let s = scan(&d, &input, &marks, |_, _, _| {})?;
        let nanos = t.elapsed().as_nanos();
        println!(
            "{i},{},{length},{},{},{},{},{},{},{},{},{},{nanos}",
            args[4],
            count(&marks),
            input.len(),
            s.bytes,
            s.steps,
            s.replay,
            s.hits,
            s.tokens,
            s.errors,
            s.digest
        )
    }
    Ok(())
}
