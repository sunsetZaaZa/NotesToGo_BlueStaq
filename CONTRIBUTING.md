# Contributing

This is a private project until its license is selected. Do not publish the repository or packages by default.

Continue from the latest branch/bundle with its history intact. Use feature branches named `feature/NOTE-XX-topic` and descriptive conventional commit messages. Do not squash or fabricate milestones. Follow `docs/PR_PLAN.md`; merge and tag only after applicable acceptance criteria pass.

Before changing generated documentation, capture the current README user region (including intentional uncommitted user edits); preserve it exactly. For a committed baseline run `python scripts/check-readme-notes.py <baseline-ref>`. User-owned edits should be committed separately or preserved as input, never discarded to satisfy a check. Run `python scripts/test-readme-guard.py` to test marker handling.

Run `bash scripts/check.sh` or `scripts/check.ps1`, then `python scripts/smoke-native.py`. Generate a genuine Cargo.lock if not yet available, review it, commit it and use `--locked` afterwards. Do not treat successful static checks as runtime evidence. Never commit `.env`, secrets, database data, backups or build artifacts. Report actual commands and results in the PR report.

## Commit granularity (NOTE-02 onward)

Commit each coherent feature, migration, infrastructure change, test group or fix
as it is implemented. Keep unrelated changes separate, include the NOTE identifier,
and preserve intermediate history; do not squash or rewrite published commits.
Prefer buildable commits where practical and record unverified acceptance gates.
