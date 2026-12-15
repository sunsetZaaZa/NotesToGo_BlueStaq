#!/usr/bin/env python3
"""Create a local PostgreSQL bootstrap secret once, without printing it."""
import os
import base64
from pathlib import Path
import secrets

root = Path(__file__).resolve().parents[1]
directory = root / "secrets"
directory.mkdir(mode=0o700, exist_ok=True)
if directory.is_symlink():
    raise SystemExit("Secret directory must not be a symlink.")
for name in ("postgres_bootstrap_password", "notes_runtime_password", "notes_migrator_password", "rauthy_db_password", "rauthy_raft_secret", "rauthy_api_secret", "rauthy_encryption_key"):
    path = directory / name
    try:
        fd = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
    except FileExistsError:
        if not path.is_file() or path.is_symlink() or path.stat().st_size == 0:
            raise SystemExit("Existing secret is not a nonempty regular file; inspect it manually.")
        print(f"Existing {name} preserved.")
    else:
        with os.fdopen(fd, "w", encoding="ascii", newline="\n") as handle:
            handle.write((base64.b64encode(secrets.token_bytes(32)).decode("ascii") if name == "rauthy_encryption_key" else secrets.token_hex(32)) + "\n")
        print(f"Created {name}; keep it private.")
