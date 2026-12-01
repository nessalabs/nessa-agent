// Run in a fresh verification sandbox containing this checkout and its Linux gateway build.
import { spawn, execFileSync } from "node:child_process"
import { mkdirSync, writeFileSync, mkdtempSync } from "node:fs"
import { createServer } from "node:net"
import { resolve, join } from "node:path"
import { once } from "node:events"
const root = process.cwd()
const binary = resolve("target/debug/nessa")
const workspace = mkdtempSync("/tmp/nessa-preview-work-")
const data = mkdtempSync("/tmp/nessa-preview-data-")
const token = "/tmp/nessa-preview-owner.token"
const env = {
  ...process.env,
  NESSA_DATA_DIR: data,
  NESSA_INSTANCE: "preview",
  NESSA_STAGE: "ci",
  NESSA_PORT: "38162",
  NESSA_HOST: "127.0.0.1",
}
const supervisor = createServer((socket) => socket.on("data", () => {})).listen(
  0,
  "127.0.0.1",
)
await once(supervisor, "listening")
execFileSync(binary, ["auth", "init", "--local", "--owner-token-file", token], {
  env,
  stdio: "ignore",
})
const config = join(data, "ci/instances/preview")
mkdirSync(config, { recursive: true })
writeFileSync(
  join(config, "config.json"),
  JSON.stringify({
    agents: {
      catalog: resolve("crates/nessa-sdk/data/models.json"),
      workspace,
      mcpServers: [],
      selected: "claude",
      runtimes: {
        claude: {
          command: process.execPath,
          args: [
            "--import",
            resolve("verification/desktop/scripts/cloud-preview/fixture.mjs"),
            resolve("scripts/conversation-smoke/claude-acp-fixture.mjs"),
            "provider-evidence.jsonl",
            "provider-state.json",
            String(supervisor.address().port),
            "preview-fixture",
          ],
          model: "claude-haiku-4-5-20251001",
          toolsEnabled: true,
          contextTokens: 100000,
          outputTokens: 4096,
        },
      },
    },
  }),
  { mode: 0o600 },
)
const gateway = spawn(binary, ["server"], { cwd: root, env, stdio: "inherit" })
const [code] = await once(gateway, "exit")
supervisor.close()
process.exitCode = code ?? 1
