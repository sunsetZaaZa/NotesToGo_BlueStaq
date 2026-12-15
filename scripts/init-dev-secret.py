#!/usr/bin/env python3
"""Create dedicated deployment secrets once, without printing or overwriting them."""
import argparse
import getpass
import re
import sys
import os
import base64
from pathlib import Path
import secrets

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--production', action='store_true', help='Use only in a separate fresh production checkout')
args = parser.parse_args()
root = Path(__file__).resolve().parents[1]
if args.production:
    import importlib.util
    spec = importlib.util.spec_from_file_location('preflight', root/'scripts/production-preflight.py')
    module = importlib.util.module_from_spec(spec); spec.loader.exec_module(module)
    try: module.parse_env(root/'.env.production')
    except (ValueError, OSError): raise SystemExit('Fill the production environment file first.')
elif (root/'.env.production').exists():
    raise SystemExit('Use a separate development checkout without .env.production.')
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

if args.production:
    path = directory/'rauthy_smtp_password'
    if path.exists() or path.is_symlink():
        if not path.is_file() or path.is_symlink():
            raise SystemExit('Unsafe SMTP secret path.')
        print('Existing SMTP secret preserved.')
    else:
        if not sys.stdin.isatty():
            raise SystemExit('Enter SMTP secret using an interactive trusted terminal.')
        value = getpass.getpass('SMTP password (not echoed): ')
        if not re.fullmatch(r'[ -~]{1,1024}', value) or "'" in value or '$SECRETS' in value or not value.strip():
            raise SystemExit('Unsupported SMTP password format; configure a compatible SMTP credential.')
        fd = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
        with os.fdopen(fd, 'w', encoding='ascii', newline='\n') as handle:
            handle.write(value+'\n')
        print('SMTP secret created; keep it private.')
    module.check_secrets(directory)
