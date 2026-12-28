import { spawnSync } from "node:child_process"

function cargo(args, stdout = "inherit") {
  const result = spawnSync("cargo", args, {
    encoding: "utf8",
    env: { ...process.env, RUSTFLAGS: "-D warnings" },
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", stdout, "inherit"],
  })
  if (result.error) throw result.error
  if (result.status !== 0) process.exit(result.status ?? 1)
  return result.stdout
}

const metadata = JSON.parse(
  cargo(["metadata", "--no-deps", "--locked", "--format-version", "1"], "pipe"),
)
const { features } = metadata.packages.find(({ name }) => name === "nessa-sdk")
const optional = Object.keys(features).filter((name) => name !== "default")
if (optional.length === 0) throw new Error("nessa-sdk declares no features to check")

const alone = ["check", "--locked", "-p", "nessa-sdk", "--no-default-features"]
for (const name of ["", ...optional]) cargo([...alone, "--features", name])
cargo([...alone, "--examples"])
