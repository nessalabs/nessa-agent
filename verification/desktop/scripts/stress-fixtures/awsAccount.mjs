import { spawn } from "node:child_process"
import { existsSync, mkdirSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { createInterface } from "node:readline"
import { CannotRun } from "../lib/cli.mjs"
import { repoRoot } from "../lib/server.mjs"

export const AWS_PROFILE = "stress-team"
export const AWS_RELEASE = "9.9.9"
export const AWS_ZONE = { id: "ZSTRESS0001", name: "stress.example.com" }
export const AWS_PUBLIC_ADDRESS = "203.0.113.10"

export default {
  name: "awsAccount",
  needs: [],
  async start(context) {
    const binary = join(repoRoot, "target/debug/nessa-fake-cloudformation")
    if (!existsSync(binary))
      throw new CannotRun(
        "awsAccount: nessa-fake-cloudformation is not built: cargo build -p nessa-aws-setup --features fake --bins",
      )
    const child = spawn(
      binary,
      [
        "--host-image",
        "ami-0123456789abcdef0",
        "--zone",
        `${AWS_ZONE.id}=${AWS_ZONE.name}`,
      ],
      { stdio: ["pipe", "pipe", "inherit"] },
    )
    context.defer(() => child.kill())
    const started = await new Promise((resolve, reject) => {
      createInterface({ input: child.stdout }).once("line", (line) =>
        resolve(JSON.parse(line)),
      )
      child.once("exit", (code) =>
        reject(new Error(`nessa-fake-cloudformation exited ${code}`)),
      )
    })
    const home = join(context.directory, "aws")
    mkdirSync(home, { recursive: true })
    const config = join(home, "config")
    const credentials = join(home, "credentials")
    const standIn = join(home, "stand-in.json")
    writeFileSync(
      config,
      `[profile ${AWS_PROFILE}]\nregion = ${started.region}\n\n[profile no-region]\n`,
    )
    writeFileSync(
      credentials,
      [AWS_PROFILE, "no-region"]
        .map(
          (name) =>
            `[${name}]\naws_access_key_id = ${started.accessKey}\naws_secret_access_key = ${started.secretKey}\n`,
        )
        .join("\n"),
      { mode: 0o600 },
    )
    writeFileSync(
      standIn,
      JSON.stringify({
        endpoint: started.endpoint,
        version: AWS_RELEASE,
        bundleUrl: "https://example.invalid/nessa-host.tar.zst",
        bundleSha256: "ab".repeat(32),
      }),
    )
    const control = async (path, body) => {
      const answer = await fetch(`${started.endpoint}/__fake/${path}`, {
        method: body === undefined ? "GET" : "POST",
        body,
      })
      if (!answer.ok)
        throw new Error(`the fake CloudFormation answered ${answer.status} to ${path}`)
      return answer.text()
    }
    return {
      region: started.region,
      settle: async (outcome) => (await control("settle", outcome)) === "true",
      state: async () => JSON.parse(await control("state")),
      reset: () => control("reset", ""),
      point: (name) => control("point", name),
      environment: {
        NESSA_AWS_STAND_IN: standIn,
        AWS_CONFIG_FILE: config,
        AWS_SHARED_CREDENTIALS_FILE: credentials,
      },
    }
  },
}
