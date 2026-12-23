import { spawnSync } from "node:child_process"

const packages = [
  "nessa-agent-domain",
  "nessa-agent-engine",
  "nessa-session-store",
  "nessa-mcp-client",
  "nessa-acp",
  "nessa-sdk",
]

const result = spawnSync("cargo", ["doc", ...packages.flatMap((name) => ["-p", name]), "--no-deps"], {
  env: { ...process.env, RUSTDOCFLAGS: "-D warnings" },
  stdio: "inherit",
})
if (result.error) throw result.error
if (result.status !== 0) process.exit(result.status ?? 1)
