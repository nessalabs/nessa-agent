import { execFileSync } from "node:child_process"

const MAX_METADATA_BYTES = 64 * 1024 * 1024

export function workspaceMetadata(
  root,
  { environment = process.env, run = execFileSync } = {},
) {
  return JSON.parse(
    run("cargo", ["metadata", "--no-deps", "--format-version", "1"], {
      cwd: root,
      env: environment,
      encoding: "utf8",
      maxBuffer: MAX_METADATA_BYTES,
    }),
  )
}

export function cargoTargetDirectory(root, options) {
  const target = workspaceMetadata(root, options).target_directory
  if (typeof target !== "string" || target.length === 0)
    throw new Error("cargo metadata did not report a target directory")
  return target
}
