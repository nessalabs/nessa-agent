import { repoRoot, webWindowDirectory } from "./capabilities.ts"
import { systemProcesses } from "./process.ts"

const out = webWindowDirectory(process.env, repoRoot)
const env: Record<string, string> = {}
for (const [name, value] of Object.entries(process.env))
  if (value !== undefined) env[name] = value
const result = systemProcesses().run(
  "pnpm",
  ["--dir", repoRoot, "exec", "vite", "build", "--outDir", out, "--emptyOutDir"],
  { ...env, NESSA_STAGE: "prod", VITE_NESSA_STAGE: "prod" },
  `eval-web-${process.pid}`,
)
process.stdout.write(result.stdout)
process.stderr.write(result.stderr)
if (result.status === 0) process.stdout.write(`web window: ${out}\n`)
process.exit(result.status ?? 1)
