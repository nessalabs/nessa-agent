import { spawnSync } from "node:child_process"

export function canBuildTheHost(platform = process.platform, spawn = spawnSync) {
  if (platform !== "linux") return true
  const found = spawn("pkg-config", ["--exists", "webkit2gtk-4.1"])
  return !found.error && found.status === 0
}
