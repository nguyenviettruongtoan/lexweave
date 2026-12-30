"""Independent oracle: enumerate all nonempty prefixes at each boundary."""

import random
import re
import subprocess
import tempfile
from pathlib import Path

exe = "target/release/lexweave"


def oracle(spec, data):
    rules = [
        (name, re.compile(expr.encode(), re.DOTALL))
        for name, expr in (x.split(" ", 1) for x in spec.splitlines())
    ]
    i = 0
    while i < len(data):
        j, name = next(
            (
                (j, name)
                for j in range(len(data), i, -1)
                for name, rx in rules
                if rx.fullmatch(data[i:j])
            ),
            (i + 1, "ERROR"),
        )
        yield f"{i}\t{j}\t{name}"
        i = j


def main():
    rng = random.Random(42)
    atoms = ["a", "b", "[a-c]", "[^b]", ".", r"\x00", "(ab|a)", "(a?b+)", "[bc]"]

    def expression():
        return rng.choice(atoms) + rng.choice(["", "?", "*", "+"]) + rng.choice(atoms)

    with tempfile.TemporaryDirectory() as tmp:
        rules = Path(tmp) / "rules"
        source = Path(tmp) / "source"
        for i in range(300):
            spec = "\n".join(f"T{k} {expression()}" for k in range(rng.randint(1, 5)))
            rules.write_text(spec)
            data = bytes(rng.choices(b"aaabbc\0\n\xff", k=rng.randrange(80)))
            source.write_bytes(data)
            expected = list(oracle(spec, data))
            for policy in ["plain", "cover", "full", "greedy"]:
                got = subprocess.check_output(
                    [exe, "scan", rules, str(2 + i % 9), source, policy], text=True
                ).splitlines()
                if got != expected:
                    raise AssertionError((spec, data, policy, expected, got))
        for args in [
            ["inspect", rules, "1"],
            ["scan", rules, "4", source, "bad"],
            ["bench", rules, "4", Path(tmp) / "missing", "full"],
        ]:
            if subprocess.run([exe, *args], capture_output=True).returncode != 2:
                raise AssertionError(args)
    print("300 random grammars × 4 policies matched the prefix oracle")


if __name__ == "__main__":
    main()
