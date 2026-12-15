#!/usr/bin/env python3
"""Create a local PostgreSQL bootstrap secret once, without printing it."""
import os
from pathlib import Path
import secrets

root = Path(__file__).resolve().parents[1]
directory = root / "secrets"
directory.mkdir(mode=0o700, exist_ok=True)
path = directory / "postgres_bootstrap_password"
try:
    fd = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
except FileExistsError:
    if not path.is_file() or path.is_symlink() or path.stat().st_size == 0:
        raise SystemExit("Existing secret is not a nonempty regular file; inspect it manually.")
    print("Existing bootstrap secret preserved.")
else:
    with os.fdopen(fd, "w", encoding="ascii") as handle:
        handle.write(secrets.token_hex(32) + "\n")
    print("Created local bootstrap secret; keep it private.")
