#!/usr/bin/env python3
"""Authorization-code + S256 PKCE browser helper (Python stdlib)."""
import argparse
import base64
import hashlib
import http.server
import json
import secrets
import sys
import time
import urllib.parse
import urllib.request
import webbrowser

ISSUER = "http://localhost:8081/auth/v1/"
CLIENT = "notes-cli"
REDIRECT = "http://127.0.0.1:8765/callback"


def b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--no-browser", action="store_true")
    parser.add_argument("--issuer", default=ISSUER, help="Canonical HTTPS Rauthy /auth/v1/ URL (development default is loopback)")
    args = parser.parse_args()
    issuer = args.issuer
    try:
        u = urllib.parse.urlsplit(issuer)
        if issuer != ISSUER and (u.scheme != "https" or not u.hostname or u.username is not None or u.password is not None or u.query or u.fragment or u.path != "/auth/v1/" or u.port not in (None,443) or any(c.isspace() or ord(c) < 32 for c in issuer) or u.netloc != u.hostname):
            raise ValueError("invalid HTTPS issuer")
    except ValueError:
        parser.error("Use canonical HTTPS issuer ending /auth/v1/ or the development default")
    # No proxy or redirected requests, including the token exchange.
    class NoRedirect(urllib.request.HTTPRedirectHandler):
        def redirect_request(self, req, fp, code, msg, headers, newurl):
            return None

    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
    def fetch(url, data=None):
        request = urllib.request.Request(url, data=data, headers={"Accept": "application/json"})
        with opener.open(request, timeout=10) as response:
            return json.loads(response.read(262145))

    try:
        doc = fetch(issuer + ".well-known/openid-configuration")
        if doc["issuer"] != issuer:
            raise ValueError("issuer mismatch")
        for name in ("authorization_endpoint", "token_endpoint"):
            if doc[name] != issuer + "oidc/" + ("authorize" if name == "authorization_endpoint" else "token"):
                raise ValueError("unexpected endpoint")
        verifier = b64(secrets.token_bytes(48))
        state = secrets.token_urlsafe(32)
        result = {}
        class Callback(http.server.BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass
            def do_GET(self):
                parts = urllib.parse.urlsplit(self.path)
                values = urllib.parse.parse_qs(parts.query)
                valid = parts.path == "/callback" and self.headers.get("Host") == "127.0.0.1:8765" and len(values.get("state", [])) == 1 and secrets.compare_digest(values["state"][0], state)
                if valid and len(values.get("code", [])) == 1 and "error" not in values:
                    result["code"] = values["code"][0]
                    message = b"Authorization received. Return to your terminal."
                    self.send_response(200)
                elif valid and "error" in values:
                    result["error"] = True
                    message = b"Authorization denied."
                    self.send_response(400)
                else:
                    message = b"Invalid callback."
                    self.send_response(400)
                self.send_header("Content-Type", "text/plain; charset=utf-8")
                self.send_header("Cache-Control", "no-store")
                self.send_header("Referrer-Policy", "no-referrer")
                self.end_headers()
                self.wfile.write(message)
        with http.server.HTTPServer(("127.0.0.1", 8765), Callback) as server:
            server.timeout = 1
            url = doc["authorization_endpoint"] + "?" + urllib.parse.urlencode({
                "client_id": CLIENT, "redirect_uri": REDIRECT, "response_type": "code", "scope": "openid email",
                "state": state, "code_challenge": b64(hashlib.sha256(verifier.encode()).digest()), "code_challenge_method": "S256"})
            print("Open the following local login URL in your browser:", url, file=sys.stderr)
            if not args.no_browser:
                webbrowser.open(url)
            deadline = time.monotonic() + 180
            while not result and time.monotonic() < deadline:
                server.handle_request()
        if "code" not in result:
            raise ValueError("authorization not completed")
        token = fetch(doc["token_endpoint"], urllib.parse.urlencode({"grant_type": "authorization_code", "client_id": CLIENT, "redirect_uri": REDIRECT, "code": result["code"], "code_verifier": verifier}).encode())
        if token.get("token_type", "").lower() != "bearer" or not isinstance(token.get("access_token"), str):
            raise ValueError("unexpected token response")
        # stdout is the access token only, for capture into a shell variable. No disk storage.
        print(token["access_token"])
    except (OSError, ValueError, KeyError, TypeError):
        print("OIDC login failed. Check provider configuration and browser login; no token printed.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
