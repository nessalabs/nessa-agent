import { lstatSync, readFileSync } from "node:fs"
import { join } from "node:path"

const POSIX_EXECUTABLES = Object.freeze({
  node: "node",
  gateway: "nessa",
  mcp: "nessa-mcp",
  terminalHelper: "nessa-terminal-helper",
})
const WINDOWS_EXECUTABLES = Object.freeze({
  node: "node.exe",
  gateway: "nessa.exe",
  mcp: "nessa-mcp.exe",
})

export function runtimeExecutables(platform) {
  if (platform === "darwin" || platform === "linux") return POSIX_EXECUTABLES
  if (platform === "win32") return WINDOWS_EXECUTABLES
  throw new Error(`Bundled gateway packaging does not support ${platform}`)
}

export function verifyRuntimeLayout(directory, platform) {
  const required = Object.values(runtimeExecutables(platform))
  const manifest = JSON.parse(readFileSync(join(directory, "manifest.json"), "utf8"))
  const listed = Array.isArray(manifest.executables) ? manifest.executables : []
  for (const name of required) {
    if (!listed.includes(name))
      throw new Error(`Runtime manifest does not list required executable: ${name}`)
    const stat = lstatSync(join(directory, name), { throwIfNoEntry: false })
    if (!stat?.isFile() || stat.size === 0)
      throw new Error(`Runtime is missing required executable: ${name}`)
    if (platform !== "win32" && process.platform !== "win32" && (stat.mode & 0o111) === 0)
      throw new Error(`Runtime executable is not executable: ${name}`)
  }
  return required
}
