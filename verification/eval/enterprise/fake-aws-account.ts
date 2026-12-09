import { existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { repoRoot } from "../src/capabilities.ts"
import { freePort } from "../src/gateway-env.ts"
import { systemProcesses } from "../src/process.ts"
import { waitFor } from "../src/wait.ts"

const HEALTH_TIMEOUT_MS = 15_000
const STOP_TIMEOUT_MS = 5_000

const FAKE_TEMPLATE = JSON.stringify({
  AWSTemplateFormatVersion: "2010-09-09",
  Description: "Nessa team gateway (eval fixture)",
  Parameters: {
    GatewayDomain: { Type: "String" },
    FirstAdminEmail: { Type: "String" },
  },
  Resources: {
    Vpc: { Type: "AWS::EC2::VPC" },
    Database: { Type: "AWS::RDS::DBInstance" },
    Bucket: { Type: "AWS::S3::Bucket" },
    UserPool: { Type: "AWS::Cognito::UserPool" },
    Gateway: { Type: "AWS::EC2::Instance" },
  },
  Outputs: {
    GatewayUrl: { Value: "https://nessa.eval.example" },
    LoadBalancerDns: { Value: "nessa-eval.elb.amazonaws.com" },
    DatabaseEndpoint: { Value: "nessa-eval.rds.amazonaws.com" },
  },
})

export type FakeAwsAccount = {
  readonly url: string
  readonly endpoint: string
  readonly region: string
  readonly profile: string
  readonly account: string
  environment(): Record<string, string>
  state(): Promise<Record<string, unknown>>
  failNext(calls: number, message?: string): Promise<void>
  close(): Promise<void>
}

export async function startFakeAwsAccount(abort: AbortSignal): Promise<FakeAwsAccount> {
  const binary =
    process.env.NESSA_FAKE_CLOUDFORMATION ??
    join(repoRoot, "target/debug/nessa-fake-cloudformation")
  if (!existsSync(binary))
    throw new Error(
      `build the CloudFormation stand-in first (cargo build -p nessa-aws --bin nessa-fake-cloudformation): ${binary}`,
    )

  const directory = mkdtempSync(join(tmpdir(), "nessa-eval-aws-"))
  const processes = systemProcesses()
  let childPid: number | undefined
  let childExited: Promise<unknown> | undefined

  const stopChild = async () => {
    if (childPid === undefined || childPid <= 0) return
    processes.signalGroup(childPid, "SIGTERM")
    await Promise.race([
      childExited,
      new Promise<void>((resolve) => setTimeout(resolve, STOP_TIMEOUT_MS)),
    ])
    processes.signalGroup(childPid, "SIGKILL")
    await childExited
  }

  try {
    const port = await freePort()
    const url = `http://127.0.0.1:${port}`
    const region = "us-east-1"
    const profile = "eval"
    const account = "111122223333"

    const configFile = join(directory, "config")
    const credentialsFile = join(directory, "credentials")
    const templateFile = join(directory, "template.json")
    writeFileSync(
      configFile,
      `[profile ${profile}]\nregion = ${region}\n[profile bare]\n`,
      "utf8",
    )
    writeFileSync(
      credentialsFile,
      `[${profile}]\naws_access_key_id = AKIAEVALFAKEKEY00001\naws_secret_access_key = eval-fake-aws-secret-key\n`,
      "utf8",
    )
    writeFileSync(templateFile, FAKE_TEMPLATE, "utf8")

    const child = processes.spawn({
      command: binary,
      args: ["--listen", `127.0.0.1:${port}`, "--account", account],
      env: { PATH: process.env.PATH ?? "" },
      tag: `eval-aws-account-${port}`,
    })
    childPid = child.pid
    childExited = child.exited

    await waitFor(
      async () => {
        if (child.exitStatus() !== undefined)
          throw new Error(`fake CloudFormation exited early:\n${child.output()}`)
        try {
          const response = await fetch(`${url}/_fake/state`)
          return response.ok
        } catch {
          return false
        }
      },
      (ready) => ready,
      AbortSignal.any([abort, AbortSignal.timeout(HEALTH_TIMEOUT_MS)]),
      "fake CloudFormation server to listen",
    )

    return {
      url,
      endpoint: url,
      region,
      profile,
      account,
      environment: () => ({
        AWS_CONFIG_FILE: configFile,
        AWS_SHARED_CREDENTIALS_FILE: credentialsFile,
        NESSA_AWS_ENDPOINT: url,
        NESSA_AWS_TEMPLATE: templateFile,
      }),
      async state() {
        const response = await fetch(`${url}/_fake/state`)
        if (!response.ok)
          throw new Error(`fake CloudFormation state answered ${response.status}`)
        return (await response.json()) as Record<string, unknown>
      },
      async failNext(calls: number, message?: string) {
        const response = await fetch(`${url}/_fake/fail`, {
          method: "POST",
          headers: { "content-type": "application/json" },
          body: JSON.stringify({ calls, ...(message ? { message } : {}) }),
        })
        if (!response.ok)
          throw new Error(`fake CloudFormation fail answered ${response.status}`)
      },
      async close() {
        try {
          await stopChild()
        } finally {
          rmSync(directory, { recursive: true, force: true })
        }
      },
    }
  } catch (error) {
    try {
      await stopChild()
    } finally {
      rmSync(directory, { recursive: true, force: true })
    }
    throw error
  }
}
