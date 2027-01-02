# Nessa. just is the entry. OS differences live here, not in a second host.
# Windows recipes are written, not yet run on a Windows box.
#
#   just          list recipes
#   just start    desktop app + local nessa server (dev; `just start prod` for another stage)
#   just dev      the same as `just start`: gateway, then the app (browser UI with no display)
#   just app      desktop app only, for a gateway already running (`just server`)
#   just server   local nessa server only
#   just web      UI in a browser only; window controls no-op
#   just release prod fast  testing-shaped prod release (macOS .app / Linux .deb / Windows nsis)
#   just release  shipping prod bundle (macOS .dmg / Linux .deb / Windows nsis)
#   just release dev  shipping bundle whose UI and host both use dev

#   just worktree create <name>  feature checkout with isolated build output
#   just worktree isolate        migrate this checkout from the old shared target
#   just worktree list           list checkouts
#   just fix                     run diff-scoped mechanical fixes and static guards (--check, --plan, --skip-arch, --all)
#   just test                    run diff-scoped tests (changed, plan, unit, spec, ci, kani, models, all)

# cmd so Windows does not need Git's sh. Unix still uses sh.
set windows-shell := ["cmd.exe", "/c"]

# Tauri --bundles is per OS. `app` / `dmg` are macOS-only, and a shipping
# build names both, as the release workflow does: the bundler removes a .app
# it was not asked for, and the .app is what the build's check verifies.
# Linux names none:
# a Linux build makes exactly the release's .deb and refuses a choice
# (scripts/desktop/build-command.mjs).
fast-bundles := if os() == "macos" { "--bundles app" } else if os() == "windows" { "--bundles nsis" } else { "" }
release-bundles := if os() == "macos" { "--bundles app,dmg" } else if os() == "windows" { "--bundles nsis" } else { "" }

# List recipes. Bare `just` is not `just dev`.
[private]
default:
    @just --list

# Local gateway (stage=dev, 127.0.0.1:7421). Creates the dev owner and chat
# credentials on first run; existing ones are never replaced. An installed Nessa
# keeps :7420 through its background service, so both can run at once.
server:
    pnpm server:run

# It restarts a dev server this checkout started and nothing else — see
# scripts/free-gateway-port.mjs for why a launchd service is not ours to kill.
# When the stage port is held by something that is not ours (another app, or a
# gateway service of another instance), this run says so and moves its gateway
# to the next free port; one sharing this namespace, or a `NESSA_PORT` set by
# hand, is refused instead.
#
# Desktop app + local nessa server (restarts the dev gateway so code changes load).
[unix]
[positional-arguments]
start stage="":
    #!/usr/bin/env bash
    set -euo pipefail
    set -m
    # One stage, resolved once, given to both halves.
    #
    # The argument wins, then this environment, then `dev` — so `just start`,
    # `just start prod`, and `NESSA_STAGE=ci just start` all say one thing. Both
    # names are exported because the two halves read different ones: the server
    # and host read `NESSA_STAGE` at run time, the UI is built against
    # `VITE_NESSA_STAGE`. Setting only one is how a prod UI came to be pointed
    # at a dev gateway, which the app refused — correctly, in a banner, beside a
    # picker that span for ever.
    # `"$1"`, not `{{stage}}`: just interpolates a recipe argument as text into
    # this script, so a stage carrying a quote or a `$(…)` would be read as
    # shell rather than as a name. Positional arguments are passed, not pasted.
    stage="${1:-}"
    if [[ -z "${stage}" ]]; then
      stage="$(node -e 'import("./scripts/gateway-port.mjs").then(m => process.stdout.write(m.selectedStage()))')"
    fi
    export NESSA_STAGE="${stage}"
    export VITE_NESSA_STAGE="${stage}"
    # Everything that has to be true before a window is worth opening: the stage
    # is real, the gateway has an agent to talk to, and the binary exists rather
    # than being compiled while something waits on it.
    # The port before any repair. `just start prod` on a machine with Nessa
    # installed cannot succeed — its service holds the port — and preflight
    # would otherwise have written to the installed app's own namespace on the
    # way to that refusal. Nothing is repaired until there is somewhere to run.
    #
    # The port it prints is the one this run uses, exported so the server, the
    # health probe below and the browser proxy all read the same socket. The
    # desktop window needs nothing more: it follows the endpoint the server
    # publishes. Before, a port held by a launchd service ended the run here,
    # and agents reached for `just dev` instead, which had no gateway at all.
    port="$(node scripts/free-gateway-port.mjs --move "${stage}")"
    export NESSA_PORT="${port}"
    node scripts/preflight.mjs "${stage}"
    server_pid=""
    app_pid=""
    # The app goes first, then the gateway it talks to: the other order leaves a
    # window up with its server pulled out from under it, which is the state this
    # cleanup exists to prevent.
    #
    # How a job and its subtree are stopped is one rule, shared with
    # `scripts/run-dev-app.sh`, which is inside this same process tree.
    source scripts/stop-job.sh
    # Runs twice on a signal — once for the signal, once for the EXIT it causes —
    # so each pid is forgotten as it is stopped. Otherwise the second pass
    # announces stopping things that are already gone, and a pid that has since
    # been reused would be signalled for nothing to do with us.
    cleanup() {
      local app="${app_pid}" server="${server_pid}"
      app_pid=""
      server_pid=""
      stop_job "the app" "${app}"
      stop_job "nessa-server" "${server}"
    }
    trap cleanup EXIT INT TERM


    echo "→ starting nessa-server"
    pnpm server:run &
    server_pid=$!
    ready=0
    for _ in $(seq 1 120); do
      if curl -sf --connect-timeout 0.3 "http://127.0.0.1:${port}/health" >/dev/null; then
        ready=1
        break
      fi
      if ! kill -0 "${server_pid}" 2>/dev/null; then
        wait "${server_pid}" || true
        echo "→ nessa-server exited before becoming healthy"
        server_pid=""
        exit 1
      fi
      sleep 0.5
    done
    if [[ "${ready}" -ne 1 ]]; then
      echo "→ nessa-server did not become healthy on :${port}"
      exit 1
    fi
    echo "→ nessa-server ready on :${port} (stage ${stage})"

    # Started as a job rather than run in the foreground, so its process group is
    # known and `cleanup` can take the whole subtree down. `wait` keeps this
    # recipe blocking until the app exits, exactly as the foreground call did,
    # and the trap fires either way round: quitting the app stops the gateway,
    # and stopping this run stops the app.
    just app &
    app_pid=$!
    wait "${app_pid}"

# UI in a browser only; window controls no-op.
web:
    pnpm dev

# A window alone shows "Not connected", and that kept being mistaken for a
# broken build; `just app` is the window alone, for a gateway already running.
# `exec`, so a signal to this recipe reaches `start` and its cleanup rather than
# stopping at a shell between the two and orphaning the gateway and app.
#
# Gateway, then the desktop app (the same as `just start`).
[unix]
[positional-arguments]
dev stage="":
    @exec just start "$@"

# Desktop app only, no gateway (`tauri dev`). Pair it with `just server`.
[linux]
app:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ -n "${CI:-}" || ( -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ) ]]; then
      echo "→ no GUI on this machine; starting web dev server instead"
      exec pnpm dev
    fi
    if ! pkg-config --exists webkit2gtk-4.1 gtk+-3.0; then
      echo "Linux native deps missing. On Debian/Ubuntu:"
      echo "  bash scripts/desktop/install-linux-build-deps.sh"
      exit 1
    fi
    if [[ -z "${WEBKIT_DISABLE_DMABUF_RENDERER:-}" && ! -e /dev/dri/card0 && ! -e /dev/dri/renderD128 ]]; then
      export WEBKIT_DISABLE_DMABUF_RENDERER=1
      export WEBKIT_DISABLE_COMPOSITING_MODE=1
    fi
    exec bash scripts/run-dev-app.sh

# Desktop app only, no gateway (`tauri dev`). Pair it with `just server`.
[macos]
app:
    bash scripts/run-dev-app.sh

# Desktop app in dev mode (`tauri dev`). cmd has no traps, so the app is not
# taken down with this command the way it is on Unix; quit it from the tray.
# There is no `start` here yet, so run `just server` in another terminal.
[windows]
dev:
    pnpm app

# Desktop app only, no gateway (`tauri dev`). Pair it with `just server`.
[windows]
app:
    pnpm app

# Shipping bundle by default; macOS builds seal and verify the completed bundle.
# `just release prod fast` builds with faster settings.
[unix]
[positional-arguments]
release stage="prod" mode="shipping":
    {{if mode == "fast" { "CARGO_PROFILE_RELEASE_LTO=false CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=1 CARGO_PROFILE_RELEASE_STRIP=false " } else if mode == "shipping" { "" } else { error("Use just release [stage] or just release [stage] fast") }}}node scripts/desktop/build.mjs --stage "$1" {{if mode == "fast" { fast-bundles } else { release-bundles }}}

# Shipping bundle by default; `just release prod fast` builds with faster settings.
[windows]
[positional-arguments]
release stage="prod" mode="shipping":
    {{if mode == "fast" { "set CARGO_PROFILE_RELEASE_LTO=false&& set CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16&& set CARGO_PROFILE_RELEASE_OPT_LEVEL=1&& set CARGO_PROFILE_RELEASE_STRIP=false&& " } else if mode == "shipping" { "" } else { error("Use just release [stage] or just release [stage] fast") }}}node scripts/desktop/build.mjs --stage "%1" {{if mode == "fast" { fast-bundles } else { release-bundles }}}

# Manage feature worktrees: create <name>, isolate, list, remove <name>, or clean (requires Bash).
[unix]
[positional-arguments]
worktree +args:
    bash scripts/worktree.sh "$@"

# Run the AWS team gateway end to end against a local AWS emulator (Floci by default).
aws-mock:
    node --test verification/eval/enterprise/aws-emulator/suite.e2e.ts

# Verify the Cloudflare live-docs edge shard ring matches the Rust owner.
edge-shard-ring:
    node --test deploy/cloudflare/live-docs-edge/src/shard-ring.test.mjs

# Run diff-scoped mechanical fixes (rustfmt, prettier, source-comments, architecture): --check, --plan, --skip-arch, --all.
[unix]
[positional-arguments]
fix *args:
    node scripts/just-fix.mjs "$@"

# Run diff-scoped mechanical fixes (rustfmt, prettier, source-comments, architecture): --check, --plan, --skip-arch, --all.
[windows]
[positional-arguments]
fix *args:
    node scripts/just-fix.mjs %*

# Run diff-scoped tests: changed (default), plan, unit, spec, ci, kani, models, or all.
[unix]
[positional-arguments]
test *args:
    node scripts/just-test.mjs "$@"

# Run diff-scoped tests: changed (default), plan, unit, spec, ci, kani, models, or all.
[windows]
[positional-arguments]
test *args:
    node scripts/just-test.mjs %*

# Lines of our Rust compiled again after an edit to a crate, beside the limits: rebuild-cost [crate...].
[unix]
[positional-arguments]
rebuild-cost *crates:
    node scripts/architecture/rebuild-cost.mjs "$@"

# Lines of our Rust compiled again after an edit to a crate, beside the limits: rebuild-cost [crate...].
[windows]
[positional-arguments]
rebuild-cost *crates:
    node scripts/architecture/rebuild-cost.mjs %*

# Build and run the examples that use nessa-sdk from outside the workspace, and count the first one's crates.
outside-example:
    node scripts/outside-example.mjs

# Edit a crate or file, time `cargo check` and `cargo build` of nessa-server, and take the edit back.
[unix]
[positional-arguments]
rebuild-time +targets:
    node scripts/architecture/rebuild-time.mjs "$@"

# Edit a crate or file, time `cargo check` and `cargo build` of nessa-server, and take the edit back.
[windows]
[positional-arguments]
rebuild-time +targets:
    node scripts/architecture/rebuild-time.mjs %*

# Print the codebase health scorecard (hotspots, rebuild blast radius, explicit state).
[unix]
[positional-arguments]
health-metrics *args:
    node scripts/architecture/health-metrics.mjs "$@"

# Print the codebase health scorecard (hotspots, rebuild blast radius, explicit state).
[windows]
[positional-arguments]
health-metrics *args:
    node scripts/architecture/health-metrics.mjs %*
