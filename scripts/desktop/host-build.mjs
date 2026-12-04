import { spawnSync } from "node:child_process"

/**
 * Whether this machine can build the desktop host at all.
 *
 * Linux needs WebKitGTK and its headers, which a clone does not come with, so
 * this used to skip on Linux by name. That made the skip permanent: CI could
 * install the headers and would still have skipped, and a test whose Rust
 * behaviour differs on Linux — `Path` reads a backslash as an ordinary
 * character there, not a separator — had nowhere to fail. One did, and passed
 * on macOS by accident.
 *
 * Asking pkg-config instead makes the skip about what is missing rather than
 * about which platform this is. `scripts/check-desktop.mjs` and the pre-push
 * Rust check both ask here.
 */
export function canBuildTheHost(platform = process.platform, spawn = spawnSync) {
  if (platform !== "linux") return true
  const found = spawn("pkg-config", ["--exists", "webkit2gtk-4.1"])
  return !found.error && found.status === 0
}
