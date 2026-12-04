/**
 * The demo in the desktop app's own window rather than a browser tab.
 *
 * A dev build of the app (`scripts/run-dev-app.sh`, which `just app` runs)
 * finds its gateway from `settings.service` in its stage's settings file, and
 * a dev build starts no gateway of its own: it attaches to the one that
 * settings file names. The app runs with a home of the demo's own, so the
 * person's real settings for that stage are never read or written, and the
 * folder goes with the rest of the demo.
 */
import { spawn } from "node:child_process"
import { mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { homedir } from "node:os"

/** The desktop app's bundle identifier (`src-tauri/tauri.conf.json`). */
const IDENTIFIER = "so.nessa.app"

/**
 * Where the app at `stage` reads its settings under `home`, the way Tauri's
 * config directory resolves on `platform`: macOS's Application Support, or
 * the XDG config directory elsewhere (set to `home/.config` for the app).
 */
export function windowSettingsPath(home, stage, platform = process.platform) {
  const config =
    platform === "darwin"
      ? join(home, "Library", "Application Support")
      : join(home, ".config")
  return join(config, IDENTIFIER, stage, "settings.json")
}

/**
 * The settings that point the app at the gateway: its data folder, instance
 * and port. Onboarding is done, so the window opens on the demo's chats.
 */
export function windowSettings(gateway) {
  const { NESSA_INSTANCE: instance, NESSA_PORT: port } = gateway.environment
  return {
    onboarding: { completed: true },
    service: { dataRoot: gateway.directory, instance, port: Number(port) },
  }
}

/**
 * The app's environment: the gateway's stage for both halves, its port, and a
 * home of its own under `folder`. Cargo and rustup keep the person's own
 * homes, which a changed `HOME` would otherwise hide from the build.
 */
export function windowEnvironment(gateway, home, environment = process.env) {
  const own = homedir()
  return {
    ...environment,
    HOME: home,
    XDG_CONFIG_HOME: join(home, ".config"),
    CARGO_HOME: environment.CARGO_HOME ?? join(own, ".cargo"),
    RUSTUP_HOME: environment.RUSTUP_HOME ?? join(own, ".rustup"),
    NESSA_STAGE: gateway.environment.NESSA_STAGE,
    VITE_NESSA_STAGE: gateway.environment.NESSA_STAGE,
    NESSA_PORT: gateway.environment.NESSA_PORT,
  }
}

/**
 * Builds and opens the app on `gateway`, with its settings under `folder`.
 * Returns `close()`, which stops the app and everything it started. The
 * first build of the app takes minutes; its output goes to stderr.
 */
export function openWindow(gateway, folder, root) {
  const home = join(folder, "window-home")
  const settings = windowSettingsPath(home, gateway.environment.NESSA_STAGE)
  mkdirSync(join(settings, ".."), { recursive: true, mode: 0o700 })
  writeFileSync(settings, JSON.stringify(windowSettings(gateway)), { mode: 0o600 })
  const app = spawn("bash", [join(root, "scripts/run-dev-app.sh")], {
    cwd: root,
    env: windowEnvironment(gateway, home),
    stdio: ["ignore", "inherit", "inherit"],
    detached: true,
  })
  const exited = new Promise((resolve) => app.once("exit", resolve))
  return {
    exited,
    async close() {
      if (app.exitCode !== null || app.signalCode !== null) return
      // The script's trap takes its own job group down; the group signal
      // reaches vite and cargo too if the trap never runs.
      try {
        process.kill(-app.pid, "SIGTERM")
      } catch {
        return
      }
      await Promise.race([exited, new Promise((resolve) => setTimeout(resolve, 10_000))])
      try {
        process.kill(-app.pid, "SIGKILL")
      } catch {
        // The group is already gone.
      }
    },
  }
}
