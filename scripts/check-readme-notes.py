#!/usr/bin/env python3
"""Compare exact user-owned README bytes with a specified Git baseline."""
import argparse
import pathlib
import subprocess

BEGIN = b"<!-- BEGIN USER NOTES -->"
END = b"<!-- END USER NOTES -->"
ROOT = pathlib.Path(__file__).resolve().parents[1]


def block(data: bytes) -> bytes:
    if data.count(BEGIN) != 1 or data.count(END) != 1:
        raise ValueError("expected exactly one pair of README notes markers")
    start = data.index(BEGIN)
    end = data.index(END)
    if end < start:
        raise ValueError("README notes markers out of order")
    return data[start:end + len(END)]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("baseline", help="Git ref before automated changes")
    args = parser.parse_args()
    before = subprocess.check_output(["git", "show", f"{args.baseline}:README.md"], cwd=ROOT)
    after = (ROOT / "README.md").read_bytes()
    if block(before) != block(after):
        raise SystemExit("FAIL: user notes changed; preserve them or review intentional user edits separately")
    print("PASS: README personal notes preserved byte-for-byte")


if __name__ == "__main__":
    main()
