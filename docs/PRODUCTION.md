# Single-server production deployment candidate (NOTE-15)

**NOT QUALIFIED.** The separate production profile is implemented in source, but no compiled binary, resolved lockfile, running Compose stack, HTTPS certificate, email-free local login or recovery drill exists as evidence from this environment. Use an isolated disposable staging VM first, with no confidential data. Do not open the Internet-facing ports for a real production service until the gates in [RELEASE_QUALIFICATION.md](RELEASE_QUALIFICATION.md) pass. No release tag, binary or OCI image is supplied.

## Topology and trust boundary

`compose.yaml` remains the loopback-only development deployment without mail services. `compose.production.yaml` is a **standalone** Compose file, not an override to merge with the development file. Use separate directories, project names and independent secrets. Only Caddy publishes host TCP ports 80 and 443; HTTP redirects to HTTPS. Rauthy and the API listen only in Docker networks and have no published ports. PostgreSQL and migrations are on the internal `private` network. The API uses canonical HTTPS identity discovery through Caddy's identity-host alias on the internal `api_edge` network; no insecure OIDC rewrite or TLS bypass. The `identity_edge` network uses a fixed subnet 172.30.219.0/28 and Caddy address 172.30.219.2, which is the only configured Rauthy trusted proxy. Check for overlap with host/VPN/Docker networks before deployment. Rauthy has no dedicated SMTP egress network. External identity-provider federation would require a separately reviewed outbound connectivity configuration. No external forwarding proxy, CDN, load balancer or remote DB is included. Review and test forwarded-header spoofing from outside and inside the networks. The internal API-to-proxy and database hops trust the single host; database and internal reverse proxy connections use HTTP/plain PostgreSQL, not end-to-end TLS. The proxy provides HSTS, bounded request body/headers timing, and automatic certificates. No Caddy access log is enabled by this file. Protect container logs; Rauthy may log sensitive bootstrap/recovery details.

Caddy 2.11.9-alpine, PostgreSQL 17.12-bookworm, Rauthy 0.38.3 and Rust 1.95.0-bookworm are version-tag pins, not immutable image digests. Resolve and record actual manifests and image IDs before qualification; the Debian runtime base and apt packages also require review. The Dockerfile uses locked Rust dependencies. No verified multi-architecture images exist yet. Caddy/Rauthy source references: https://caddyserver.com/docs/caddyfile/directives/reverse_proxy and https://sebadob.github.io/rauthy/config/config.html (current documentation, not proof of the pinned Rauthy image's behavior).

## Host and network setup

Recommended starting staging host: Ubuntu 24.04 LTS, 4 vCPU, 8 GiB RAM, 80 GiB SSD for disposable evaluation, not a benchmark or sizing guarantee. Increase disk for actual note, attachment, log and backup usage. Use a persistent encrypted data disk for the Docker data root, a separate encrypted off-host backup, synchronized UTC/NTP, security updates, SSH keys, host firewall, restricted Docker administrator access, and monitoring for disk pressure, TLS expiry, service readiness, recovery jobs and database health. Do not mount the Docker socket into services. Linux containers are the target; Docker Desktop on Windows and macOS is useful for development/staging and must be independently tested. No HA or automatic failover is implied.

Two public DNS names (API and identity) must resolve to the host's stable address. Open TCP 80/443 only to test clients during initial controlled evaluation where possible; ACME public validation must also be reachable. Avoid AAAA records unless IPv6 is correctly reachable. Restrict SSH (22) to management addresses; do not open 5432, 8080, 8081, 8025, 8100, or 8200. Allow outbound DNS, HTTPS/ACME, image and package registry traffic. No third-party TLS termination in this baseline. If Docker publishes ports, use provider firewalls/security groups as well as host firewall; do not assume UFW alone protects published container ports.

### Hosting portability (documented, not tested)

| Host | Setup | Persistent data / firewall |
|---|---|---|
| Physical Ubuntu host | Install Git, Python 3.12+, Rustup, Docker Engine and Compose v2; connect via SSH or console | Dedicated encrypted SSD/RAID; router forwarding only TCP 80/443, management VPN or restricted SSH |
| AWS EC2 | Ubuntu x86_64 or Graviton ARM64 instance; stable Elastic IP or managed DNS; SSH key | Encrypted EBS volume, security group ingress TCP 80/443 and restricted SSH |
| Azure VM | Ubuntu x64 or ARM64 VM with static public IP and SSH key | Encrypted managed disk, NSG ingress TCP 80/443 and restricted SSH |
| Google Compute Engine | Ubuntu x86_64 or ARM64 VM, reserved external IP; SSH or IAP | Persistent Disk, VPC firewall TCP 80/443 and restricted management access |

Use official platform instructions: https://docs.docker.com/engine/install/ubuntu/ ; https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/EC2_GetStarted.html ; https://learn.microsoft.com/azure/virtual-machines/linux/quick-create-portal ; https://cloud.google.com/compute/docs/create-linux-vm-instance . All use the same single-server Compose file and no proprietary managed DB, storage service or Kubernetes. Verify exact images support the chosen architecture before committing to it. Cloud budgets, VM sizes and provider restrictions depend on region; no VM has been created in this PR.

## Clean checkout and candidate dependency bootstrap

From a connected machine, clone the NOTE-15 bundle; use Rustup with the checked-in toolchain. `cargo generate-lockfile` is still outstanding. Review the resolved graph, run `cargo fmt --all`, review and commit changes separately, run `cargo tree --locked`, `bash scripts/check.sh` (Windows `scripts/check.ps1`) and `python scripts/smoke-native.py`. Do not bypass `--locked`, skip tests or fabricate lockfile. Resolve any real compilation/dependency issues before proceeding. On Windows use VS Build Tools/MSVC; on macOS install Xcode Command Line Tools; on Ubuntu install build-essential, curl, git and Python. See README for native commands.

## Production environment

From a separate clean candidate checkout on an isolated host:

```sh
cp .env.production.example .env.production
chmod 600 .env.production
# Edit the file manually: real DNS names and a reserved @notes.invalid admin identifier.
python3 scripts/stand-up.py --production --project notes-prod-staging
```

The startup script creates seven cryptographic secrets without overwriting existing values. No SMTP credentials, mail server or ACME contact mailbox are required. Preflight checks the literal environment syntax, distinct public hostnames, reserved administrator login identifier, secret formats, restrictive POSIX permissions, conflicting shell overrides, tracked lockfile and `docker compose config`. On Windows apply ACLs restricting both secret and data directories to the intended account; POSIX mode checks do not prove NTFS security. All production environment settings are listed in `.env.production.example`; runtime env keys are documented in README. `NOTES_ENV=production` requires a database, canonical HTTPS issuer and absolute storage root, rejects development OIDC transport, and disables API docs. Only the internal Compose API uses explicit non-loopback opt-in. Public direct-password registration is enabled only for the reserved `notes.invalid` domain; dynamic/ephemeral OIDC clients are disabled. Rauthy manages passwords and administrator-assisted recovery; mailbox verification and email-based recovery are unavailable. Restrict registration access for a closed deployment.

For a disposable staging deployment only, after prerequisite checks:

```sh
docker compose --env-file .env.production -f compose.production.yaml -p notes-prod-staging config --quiet
docker compose --env-file .env.production -f compose.production.yaml -p notes-prod-staging up --build -d --wait --wait-timeout 180
docker compose --env-file .env.production -f compose.production.yaml -p notes-prod-staging ps
python3 scripts/check-production-https.py --api-host YOUR_API_HOST --identity-host YOUR_IDENTITY_HOST
```

Replace placeholders with configured hosts. The Compose healthcheck verifies API liveness; the HTTPS check separately checks canonical issuer/JWKS, readiness, redirect, authentication denial and private documentation. Wait for valid ACME certs only with normal trust verification; do not use insecure curl/TLS flags. If readiness fails, inspect DB, migrations, storage and Rauthy separately. On first login inspect Rauthy bootstrap instructions and administer from its HTTPS admin UI using its supported enrollment method; never share or log bootstrap secrets. Establish admin MFA, test direct-password registration without a mailbox, administrator-managed recovery and signing-key rotation. `python3 scripts/oidc-login.py --issuer https://YOUR_IDENTITY_HOST/auth/v1/` obtains an access token through S256 PKCE with a loopback callback **on the client machine**; use `--no-browser` if appropriate, not on a headless server without an accessible callback. Set `NOTES_BASE_URL=https://YOUR_API_HOST` and pass short-lived tokens through shell variables to the API examples. Test two disposable users with `scripts/api-workflow.py --disposable` following API_CLIENTS.md. Import the static OpenAPI file into Postman/Bruno; Swagger is deliberately disabled on the production server.

## Operations and recovery

Use the full Compose prefix consistently. `stop` is for a clean maintenance window, `start` resumes the same containers; `down` keeps named volumes but removes containers needed to identify original image IDs for cold backup. Never `down -v` for real data. `restart` is not an upgrade. Before upgrades, record exact Git tree, images and all config, stop writers, run a cold backup and verify an off-host restore. Do not change identity hostname/issuer in place (identity mapping uses issuer+subject); change DNS address with same hostname instead. PostgreSQL migration checksums are immutable; restore original images/source/volumes to roll back, not reverse migrations against modified data. Restore requires exact source tree, image identities and compatible architecture. See [BACKUP_RESTORE.md](BACKUP_RESTORE.md) for the development procedure and production addendum. For production cold backup, the `--production` option includes Caddy cert/key state, and `.env.production`. Its output contains plaintext sensitive data; encrypt and authenticate externally. Restore only on an isolated host, with original issuer preserved and egress blocked (no live DNS collision or unintended ACME contact), and never start the restored candidate until the procedure is reviewed. Rehearse on an isolated staging DNS domain first. `scripts/qualify-security.sh notes-prod-staging backups/security-evidence` scans actual API/PostgreSQL/Rauthy/Caddy images; it requires Cargo.lock and scanners. No live backup, restore, TLS, local signup or cloud run has passed yet.
