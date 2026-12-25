import { spawnSync } from "node:child_process"
import { SDK_CRATES } from "./sdk-crates.mjs"

const result = spawnSync(
  "cargo",
  [
    "doc",
    ...[...SDK_CRATES, "nessa-mcp-protocol"].flatMap((name) => ["-p", name]),
    "--no-deps",
  ],
  {
    env: { ...process.env, RUSTDOCFLAGS: "-D warnings" },
    stdio: "inherit",
  },
)
if (result.error) throw result.error
if (result.status !== 0) process.exit(result.status ?? 1)
