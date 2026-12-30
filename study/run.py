"""Reproduce scan-only measurements, including the cost of bitmap allocation."""

import argparse
import csv
import hashlib
import statistics
import subprocess
import urllib.request
from pathlib import Path

HASHES = {
    "cars": "f686a53678b21f4231e2f6a5ba7ce5761d9d39204fccdea1caa29fb8c460e319",
    "earthquakes": "a42702a83ffbae679f95d1fa53e2cae0bae13b21e599a68cdd50a44fc52129f7",
    "population": "6fb13672c09b115c6b76322b13f43ab0a92a2813621370c355f15808be402597",
}
EXE = "target/release/lexweave"


def download(name):
    url = f"https://raw.githubusercontent.com/vega/vega-datasets/main/data/{name}.json"
    with urllib.request.urlopen(url, timeout=45) as response:
        raw = response.read()
    if hashlib.sha256(raw).hexdigest() != HASHES[name]:
        raise ValueError(f"source changed: {name}")
    return raw


def scenarios(pilot):
    for name in ["cars"] if pilot else ["population", "earthquakes"]:
        yield name, "json", download(name)
    for n in [1024] if pilot else [2048, 8192, 16384]:
        for grammar in ["chain", "record", "mixed"]:
            yield f"{grammar}-{n}", grammar, b"a" * n
    if not pilot:
        yield "terminated", "record", b"abcdefgh" * 8192 + b"!"
        yield "broken", "json", b'"' + b"xx" * 50000 + b"\\"


def run(pilot):
    rows = []
    for case, grammar, data in scenarios(pilot):
        source = Path("out/input")
        source.write_bytes(data)
        ref = None
        for policy in ["plain", "full", "greedy", "cover"]:
            for length in [4, 8, 16] if pilot and policy == "cover" else [8]:
                result = subprocess.check_output(
                    [
                        EXE,
                        "bench",
                        f"examples/{grammar}.lex",
                        str(length),
                        source,
                        policy,
                    ],
                    text=True,
                )
                trials = list(csv.DictReader(result.splitlines()))
                for row in trials:
                    signature = tuple(
                        row[key] for key in ("tokens", "errors", "digest")
                    )
                    if ref is None:
                        ref = signature
                    if signature != ref:
                        raise ValueError("different output")
                    rows.append(dict(case=case, **row))
                median = statistics.median(int(r["ns"]) for r in trials)
                work = int(row["steps"]) + int(row["replay"])
                print(
                    f"{case:16} {policy:7} {length:2} {row['bitmap']:>8} B   {work:>10} moves   {median/1e6:9.3f} ms"
                )
    with Path("out", "pilot.csv" if pilot else "test.csv").open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=rows[0], lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("split", choices=["pilot", "test"])
    Path("out").mkdir(exist_ok=True)
    run(parser.parse_args().split == "pilot")
