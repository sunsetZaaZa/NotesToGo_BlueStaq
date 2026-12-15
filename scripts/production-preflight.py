#!/usr/bin/env python3
"""Validate candidate production inputs without displaying secrets or deploying services."""
import argparse
import base64
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
KEYS = {'NOTES_API_HOST','NOTES_IDENTITY_HOST','NOTES_ACME_EMAIL','NOTES_ADMIN_EMAIL',
        'NOTES_SMTP_HOST','NOTES_SMTP_PORT','NOTES_SMTP_TLS_MODE','NOTES_SMTP_USER','NOTES_SMTP_FROM'}
SECRETS = ('postgres_bootstrap_password','notes_runtime_password','notes_migrator_password',
           'rauthy_db_password','rauthy_raft_secret','rauthy_api_secret','rauthy_encryption_key','rauthy_smtp_password')


def require(ok, msg):
    if not ok:
        raise ValueError(msg)


def hostname(value):
    labels = value.split('.')
    return (len(value) <= 253 and len(labels) >= 2 and re.fullmatch(r'[a-z]{2,63}', labels[-1])
            and all(re.fullmatch(r'[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?', label) for label in labels)
            and not value.endswith(('.localhost','.local','.test','.invalid','.example','.onion'))
            and not any(value == x or value.endswith('.'+x) for x in ('example.com','example.net','example.org')))


def email(value):
    return bool(re.fullmatch(r'[A-Za-z0-9._%+-]+@[a-z0-9.-]+', value)) and hostname(value.rsplit('@',1)[1])


def parse_env(path):
    require(path.is_file() and not path.is_symlink(), 'Missing regular production environment file')
    require(path.stat().st_size <= 16384, 'Environment file too large')
    values = {}
    for line in path.read_text(encoding='ascii').splitlines():
        if not line.strip() or line.lstrip().startswith('#'):
            continue
        key, sep, value = line.partition('=')
        # Single unquoted, literal values only; no Compose interpolation or shell syntax.
        require(sep and key in KEYS and key not in values and bool(re.fullmatch(r'[A-Za-z0-9._@%+/-]+', value)), 'Invalid production environment line')
        values[key] = value
    require(set(values) == KEYS, 'Missing production settings')
    for key in ('NOTES_API_HOST','NOTES_IDENTITY_HOST','NOTES_SMTP_HOST'):
        require(hostname(values[key]), 'Invalid or placeholder hostname: '+key)
    require(values['NOTES_API_HOST'] != values['NOTES_IDENTITY_HOST'], 'API and identity require distinct hostnames')
    for key in ('NOTES_ACME_EMAIL','NOTES_ADMIN_EMAIL','NOTES_SMTP_FROM'):
        require(email(values[key]), 'Invalid or placeholder email: '+key)
    require((values['NOTES_SMTP_TLS_MODE'],values['NOTES_SMTP_PORT']) in {('tls','465'),('starttls','587')}, 'Authenticated SMTP TLS required')
    return values


def private_file(path):
    require(path.is_file() and not path.is_symlink(), 'Missing or unsafe secret: '+path.name)
    if os.name == 'posix':
        require(path.stat().st_mode & 0o077 == 0, 'Restrict secret permissions: '+path.name)
    require(path.stat().st_size <= 1025, 'Oversized secret: '+path.name)
    return path.read_bytes()


def check_secrets(directory):
    require(directory.is_dir() and not directory.is_symlink(), 'Missing or unsafe secret directory')
    if os.name == 'posix':
        require(directory.stat().st_mode & 0o077 == 0, 'Restrict secret directory permissions')
    for name in SECRETS:
        raw = private_file(directory/name)
        if name == 'rauthy_encryption_key':
            require(bool(re.fullmatch(rb'[A-Za-z0-9+/]{43}=\n', raw)) and len(base64.b64decode(raw.strip(), validate=True)) == 32, 'Invalid encryption key format')
        elif name == 'rauthy_smtp_password':
            require(bool(re.fullmatch(rb'[\x20-\x7e]{1,1024}\n?', raw)) and b"'" not in raw and b'$SECRETS' not in raw and bool(raw.strip()), 'Invalid SMTP secret format')
        else:
            require(bool(re.fullmatch(rb'[0-9a-f]{64}\n', raw)), 'Invalid secret format: '+name)


def compose_args(project):
    require(bool(re.fullmatch(r'notes-prod-[a-z0-9][a-z0-9-]{0,40}', project)), 'Use explicit project name notes-prod-<name>')
    return ['docker','compose','--project-directory',str(ROOT),'--env-file',str(ROOT/'.env.production'),'-f',str(ROOT/'compose.production.yaml'),'-p',project]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--project', required=True)
    p.add_argument('--inputs-only', action='store_true', help='Do not require lockfile or Docker; not a deployment qualification')
    args = p.parse_args()
    try:
        prefix = compose_args(args.project)
        values = parse_env(ROOT/'.env.production')
        check_secrets(ROOT/'secrets')
        # Compose shell variables override env files. Refuse conflicting overrides.
        require(not any(k in os.environ and os.environ[k] != v for k,v in values.items()), 'Unset conflicting shell production variables')
        if not args.inputs_only:
            require((ROOT/'Cargo.lock').is_file(), 'Missing reviewed Cargo.lock; production candidate cannot build')
            require(subprocess.run(['git','ls-files','--error-unmatch','Cargo.lock'],cwd=ROOT,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL).returncode == 0, 'Commit reviewed Cargo.lock first')
            require(subprocess.run(prefix+['config','--quiet'],cwd=ROOT,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL).returncode == 0, 'Compose validation failed; inspect locally')
    except (OSError, ValueError) as e:
        print('BLOCKED: '+(str(e) if isinstance(e,ValueError) and not isinstance(e,UnicodeError) else 'Invalid or unavailable production inputs'),file=sys.stderr)
        return 1
    print('PASS: '+('input validation only' if args.inputs_only else 'inputs and Compose configuration')+'; runtime qualification NOT established')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
