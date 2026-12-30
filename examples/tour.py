"""Run from the project root after cargo build --release."""

import subprocess
from pathlib import Path

exe = "target/release/lexweave"


def call(*args):
    print(subprocess.check_output([exe, *args], text=True).strip())


call("inspect", "examples/chain.lex", "8")
print()
call("inspect", "examples/record.lex", "8")
print("\nTOKEN SPANS    /   examples/sample.txt\n")
call("scan", "examples/record.lex", "8", Path("examples/sample.txt"), "cover")
