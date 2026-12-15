# NOTE-03 implementation report: Rauthy integration

Status: implementation candidate; **not qualified**. No production release tag or merge into main. Parent NOTE-02 candidate `5c2bb2e` is unchanged.

## Implemented source and configuration

- Rauthy 0.38.3, independent database credentials and persistent identity/config volumes; Mailpit 1.27.0 development SMTP; loopback-only published ports. Independent random encryption/cluster credentials created by existing Python bootstrap. Bootstrap refuses a changed encryption key when existing config is present. No Rauthy admin API key or credential is mounted in the Notes API.
- Dedicated `notes-cli` public authorization-code client; S256 PKCE enforced by public client; EdDSA access token signing; `openid` scope; 300-second maximum accepted lifetime. Rauthy owns login, user administration, recovery, MFA and verification; registration is administrator-controlled by default. Browser-based Python helper obtains a real user token without requiring a frontend. No custom login, password, recovery or refresh handlers in Notes.
- Rust identity boundary using reqwest/Rustls, jsonwebtoken and base64. Strict signature, algorithm, access-token type, issuer, audience, authorized party, subject, time, scope and bearer checks; reject unsupported JOSE header extensions and embedded key selectors. No untrusted forwarded identity headers. Bounded discovery/JWKS size and key count, 60-second cache TTL and 5-second refresh cooldown, no stale fallback after TTL. Dedicated loopback-development transport maps canonical issuer to an isolated Compose service; external HTTPS requires standard TLS validation. No TLS bypass.
- `GET/HEAD /api/v1/identity` probe; local profile provisioning remains NOTE-04. `/health/ready` now requires both the migration ledger and cached OIDC signing keys. Liveness unchanged. OpenAPI and README include all currently exposed endpoints. Authenticated resource access is not yet enabled.
- Synthetic signed JWT tests, key rotation, malformed/invalid tokens and forwarded-header rejection; real provider discovery, readiness, restart and outage CI/script; real account lifecycle and security qualification checklist. These tests are prepared, not executed here.

## Evidence

Actually executed in the working environment: README byte comparison against NOTE-02; two marker protection tests; Python compilation; Bash syntax checks; TOML, JSON and YAML parse checks; static Compose secret/network isolation assertions; disposable host-side execution of secret generation and Rauthy configuration script with path substitutions (seven secrets, idempotence, TOML schema structure, file mode, key-change rejection). Git diff whitespace check. Packaging checks performed separately. These checks do not prove Rauthy parses the config, that Docker starts, or that the Rust source compiles.

## Qualification blockers and decisions

- `cargo`, `rustc`, `rustfmt`, `docker`, `psql` are unavailable; crates.io DNS failed. Cargo.lock is still missing; do not fabricate one. Dependency resolution, formatting, compilation, lint, Rust unit/integration tests, SQL migration execution, image pulls, Compose and native execution not run. No claimed platform qualification. Security audit of resolved libraries and image digests remains open.
- Rauthy configuration/client shape checked against public upstream documentation; pinned image exists in upstream Docker documentation, not pulled here. Real bootstrap, admin account creation, email verification, reset, login/PKCE, actual claim compatibility, key rotation, suspension/logout, external HTTPS and persistence must be verified on a real stack. Synthetic tests cannot replace these.
- Chose a dedicated public client with `openid` as required scope and client ID as both audience and authorized party for the initial local resource server. Production multi-client or resource-indicator configuration is not implemented. The development client uses no refresh or client-credentials flow. Users can sign in again to acquire new access tokens. Real Rauthy configuration needs verification before accepting this policy as qualified.
- Local Compose is HTTP only with trusted private network; proxy mode is disabled, no untrusted public access. Production HTTPS/reverse proxy/trusted proxies and remote host configuration remain outstanding. External HTTPS URI support exists in Rust, untested. No live introspection: existing JWTs may remain usable for up to five minutes after logout/suspension. Rauthy signing-key cache can lag retirement up to 60 seconds unless refreshed earlier. Identity readiness is key/discovery readiness, not proof of recovery or login functionality.
- Original 15-PR roadmap retained. NOTE-04 is next implementation target, not evidence of NOTE-03 completion. Do not grant resource privileges or claim release until authorization and all qualification gates pass.

## Upstream references

- https://sebadob.github.io/rauthy/getting_started/docker.html
- https://sebadob.github.io/rauthy/config/config.html
- https://sebadob.github.io/rauthy/config/bootstrap.html
- https://github.com/sebadob/rauthy/blob/v0.38.3/Dockerfile
- https://github.com/sebadob/rauthy/releases
- https://docs.rs/jsonwebtoken/9.3.1/jsonwebtoken/
