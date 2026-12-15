#!/usr/bin/env python3
"""Exercise the real release binary, including invalid config and signal shutdown."""
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import time
import urllib.error
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[1]
BINARY = ROOT / "target" / "release" / ("notes-service.exe" if os.name == "nt" else "notes-service")


def get(url):
    request = urllib.request.Request(url, headers={"x-request-id": "untrusted"})
    try:
        response = urllib.request.urlopen(request, timeout=2)
    except urllib.error.HTTPError as error:
        response = error
    with response:
        identifier = response.headers["x-request-id"]
        uuid.UUID(identifier)
        assert response.headers["cache-control"] == "no-store"
        return response.status, identifier, json.load(response)


def main():
    if not __debug__:
        raise SystemExit("Qualification must not run with Python assertions disabled")
    env = dict(os.environ, NOTES_ENV="production", NOTES_BIND="127.0.0.1:8080", NOTES_ALLOW_NON_LOOPBACK="false")
    for key in ("NOTES_DATABASE_URL", "NOTES_DATABASE_URL_FILE", "NOTES_DB_MAX_CONNECTIONS"):
        env.pop(key, None)
    for key in ("NOTES_OIDC_ISSUER", "NOTES_OIDC_DEV_TRANSPORT", "NOTES_OIDC_AUDIENCE", "NOTES_OIDC_CLIENT", "NOTES_OIDC_SCOPE"):
        env.pop(key, None)
    env.pop("NOTES_STORAGE_ROOT", None)
    env["NOTES_DOCS_ENABLED"] = "false"
    rejected = subprocess.run([str(BINARY)], env=env, capture_output=True, timeout=5)
    assert rejected.returncode != 0, "production without database/identity/storage must fail"
    env["NOTES_ENV"] = "development"
    env["NOTES_BIND"] = "0.0.0.0:8080"
    rejected = subprocess.run([str(BINARY)], env=env, capture_output=True, timeout=5)
    assert rejected.returncode != 0, "unapproved public bind should fail"
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env["NOTES_BIND"] = f"127.0.0.1:{port}"
    options = {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP} if os.name == "nt" else {}
    process = subprocess.Popen([str(BINARY)], env=env, **options)
    try:
        base = f"http://127.0.0.1:{port}"
        for _ in range(50):
            assert process.poll() is None, "server exited before smoke test"
            try:
                status, identifier, body = get(base + "/health/live")
                break
            except (OSError, urllib.error.URLError):
                time.sleep(0.1)
        else:
            raise RuntimeError("server did not become live")
        assert status == 200 and body == {"status": "live"}
        status, ready_id, body = get(base + "/health/ready")
        assert status == 503 and body["error"]["code"] == "DATABASE_NOT_READY"
        assert body["error"]["requestId"] == ready_id and ready_id != identifier
        status, _, body = get(base + "/api/v1/notes")
        assert status == 401 and body["error"]["code"] == "INVALID_ACCESS_TOKEN"
        status, _, body = get(base + "/api/v1/nonexistent")
        assert status == 404 and body["error"]["code"] == "NOT_FOUND"
        status, _, body = get(base + "/api/v1/identity")
        assert status == 401 and body["error"]["code"] == "INVALID_ACCESS_TOKEN"
        process.send_signal(signal.CTRL_BREAK_EVENT if os.name == "nt" else signal.SIGTERM)
        assert process.wait(timeout=10) == 0, "graceful shutdown returned nonzero"
        print("PASS: config rejection, live 200, ready 503, notes auth 401, absent route 404, graceful shutdown")
    finally:
        if process.poll() is None:
            process.kill()
            process.wait(timeout=5)


if __name__ == "__main__":
    main()
