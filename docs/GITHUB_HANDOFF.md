# GitHub Desktop handoff

The review repository is a normal, non-bare Git working copy with `main` checked out. The prior design and implementation commits are ancestors of `main`; they have not been squashed, rebased or reauthored. `design-baseline` is a historical design tag, not a release. The default branch is an unqualified source candidate. No release tag is implied by publishing it.

## Publish to a new private GitHub repository

1. Extract the supplied source ZIP to a new directory, retaining the hidden `.git` directory. Do not copy this directory into another repository or run `git init`.
2. In GitHub Desktop, sign in to your own GitHub account. Choose **File > Add local repository**, select the extracted `notes-service` directory and click **Add repository**. The current branch should be `main`; History should show the prior development commits.
3. Choose **Publish repository**, name the repository, and leave **Keep this code private** selected. No origin is preconfigured in the supplied copy. GitHub Desktop will create the remote and configure `origin`.
4. Verify on GitHub that `main` is the default branch and includes the full commit history and README. Invite the designated Bluestaq reviewer through repository access settings. Do not publish a license or make the repository public unless you intend to do so.
5. When ready, run the README startup and tests in a disposable local checkout. Review and commit a genuine generated `Cargo.lock` and any verified corrections, then use **Push origin**. Do not commit generated secrets or local test data.

Official instructions: [Add an existing project to GitHub using GitHub Desktop](https://docs.github.com/en/desktop/adding-and-cloning-repositories/adding-an-existing-project-to-github-using-github-desktop).

## If a GitHub repository already exists

Do not overwrite its `.git` directory with another repository's metadata. For an empty GitHub repository, you can connect the supplied working copy to the empty remote using the actual URL from GitHub:

```sh
git remote add origin https://github.com/YOUR-ACCOUNT/YOUR-REPOSITORY.git
git push -u origin main
```

If the remote already has commits (even an initial README), fetch and inspect the histories first. If they are unrelated, integrate them deliberately or publish the review copy to a new empty private repository. Do not force-push, discard remote commits or flatten the existing project history. For an existing clone of this project, pull/merge only after checking ancestry and local work.

## Review and provenance

```sh
git status --short
git branch --show-current
git log --oneline main
git rev-list --count main
git fsck --full
git remote -v
```

The supplied archive has no configured remote, no credentials, no repository-local author override and no active custom Git hooks. Configure your own name and email in GitHub Desktop for future commits. Existing commits use the original project engineering/development identities; do not attribute them to your GitHub account by rewriting their metadata. Disclose the AI-assisted development process as appropriate to the interview instructions. The repository has no chosen license; private review access is the intended handoff.

Reviewer setup and test commands are in [README.md](../README.md#quick-start-for-reviewers). Rust, live deployment and security qualification are still outstanding; the included GitHub workflows are gates, not proof of a passing build. A missing committed `Cargo.lock` causes the runtime CI gates to fail until the dependency graph is resolved and committed. The host contract tests are independent of that gate.
