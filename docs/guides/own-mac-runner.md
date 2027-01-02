# Run a CI job on your own Mac

GitHub gives the repository five Macs at once, and sometimes has none free. One
job can use a Mac of ours instead: half 2 of the macOS Rust tests, and only in
runs on `main`. Pull requests stay on GitHub's Macs. Nothing changes until the
repository variable `MAC_RUNNER` is set.

[`local-auth.yml`](../../.github/workflows/local-auth.yml) chooses the Mac, and
[`ci-result.test.mjs`](../../scripts/ci-result.test.mjs) refuses any other job
that asks for it.

## Before you connect it

The repository is public. Someone can open a pull request whose own copy of a
workflow asks for your Mac, and GitHub runs it before anyone merges anything.

- In the repository's Settings › Actions › General, choose **Require approval
  for all external contributors**. Look at changes under `.github/` before you
  approve a run.
- Run every job in a virtual Mac that is deleted afterwards, as below. Never
  start GitHub's runner directly in your own account.
- A virtual Mac can still reach your home network. A guest network keeps it
  away from your other devices.

## Set it up

You need a Mac with Apple silicon, 16 GB of memory and about 100 GB free.

1. Install [Tart](https://tart.run/quick-start/):
   `brew install openai/tools/tart`.
2. Download the virtual Mac, about 25 GB, and give it room:
   `tart clone ghcr.io/cirruslabs/macos-tahoe-base:latest nessa-ci`, then
   `tart set nessa-ci --cpu 6 --memory 11264 --disk-size 120`. Use fewer
   processors if the Mac has fewer than eight.
3. Create a [GitHub App](https://docs.github.com/en/apps/creating-github-apps)
   in the organization with one permission, organization **Self-hosted
   runners: Read and write**. Install it and download its private key.
4. In the organization's Settings › Actions › Runner groups › Default, allow
   only `nessa-agent`, and allow public repositories.
5. Install [Tartelet](https://github.com/shapehq/tartelet/wiki/Installing-Tartelet)
   and fill in its settings: scope Organization, the app's ID and key, the
   virtual Mac `nessa-ci`, one at a time, SSH name and password `admin`, and
   the label `nessa-mac`. Start it.
6. Keep the Mac awake: System Settings › Energy, and turn on starting up after
   a power failure.
7. In the repository's Settings › Secrets and variables › Actions › Variables,
   add `MAC_RUNNER` with the value `nessa-mac`.

Then run "Local authentication platforms" on `main` by hand and read "macOS
Rust tests (2 of 2)". Its "Set up job" step names the machine.

## Turn it off

Delete `MAC_RUNNER`. New runs use GitHub's Macs. A job already waiting for your
Mac keeps waiting, for at most 24 hours, so cancel that run if the Mac is not
coming back.
