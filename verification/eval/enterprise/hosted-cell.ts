import { createHash, createHmac, timingSafeEqual } from "node:crypto"
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import type { IncomingMessage } from "node:http"
import { createServer, request as httpsRequest } from "node:https"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import { systemProcesses } from "../src/index.ts"
import { sandboxHostBinaries } from "./local-sandbox-host.ts"
import { createTlsAuthority } from "./tls-ca.ts"

export const CELL = {
  accessKey: "AKIAFAKEFAKEFAKEFAKE",
  secretKey: "fake-secret-key-never-shown",
  region: "us-test-1",
  launchTemplate: "lt-0fake",
  bucket: "nessa-stress-cell",
  prefix: "d_stress/",
  image: `registry.test/nessa-sandbox@sha256:${"5e".repeat(32)}`,
} as const

const SYSTEM_ROOTS = "/etc/ssl/certs/ca-certificates.crt"
const ALGORITHM = "AWS4-HMAC-SHA256"
const PAGE = 1
const STOP_GRACE_MS = 5_000
const CALL_TIMEOUT_MS = 30_000

const sha256 = (text: string) => createHash("sha256").update(text).digest("hex")
const hmac = (key: string | Buffer, text: string) =>
  createHmac("sha256", key).update(text).digest()

function signature(amzDate: string, canonical: string) {
  const day = amzDate.slice(0, 8)
  const scope = `${day}/${CELL.region}/s3/aws4_request`
  const key = ["aws4_request"].reduce<Buffer>(
    (held, part) => hmac(held, part),
    hmac(hmac(hmac(`AWS4${CELL.secretKey}`, day), CELL.region), "s3"),
  )
  return {
    scope,
    hex: hmac(key, `${ALGORITHM}\n${amzDate}\n${scope}\n${sha256(canonical)}`).toString(
      "hex",
    ),
  }
}

function same(left: string, right: string): boolean {
  const [a, b] = [Buffer.from(left), Buffer.from(right)]
  return a.length === b.length && timingSafeEqual(a, b)
}

function instant(amzDate: string): number {
  const at = /^(\d{4})(\d\d)(\d\d)T(\d\d)(\d\d)(\d\d)Z$/.exec(amzDate)
  return at
    ? Date.UTC(
        Number(at[1]),
        Number(at[2]) - 1,
        Number(at[3]),
        Number(at[4]),
        Number(at[5]),
        Number(at[6]),
      )
    : Number.NaN
}

function presigned(
  req: IncomingMessage,
  path: string,
  query: string,
  now: () => number,
): string | null {
  const pairs = query.split("&").map((pair) => {
    const eq = pair.indexOf("=")
    return eq >= 0 ? [pair.slice(0, eq), pair.slice(eq + 1)] : [pair, ""]
  })
  const read = (name: string) => {
    const found = pairs.find(([key]) => key === name)
    return found ? decodeURIComponent(found[1] ?? "") : undefined
  }
  const amzDate = read("X-Amz-Date") ?? ""
  const expires = Number(read("X-Amz-Expires"))
  if (read("X-Amz-Algorithm") !== ALGORITHM) return "the address names no algorithm"
  if (read("X-Amz-SignedHeaders") !== "host") return "the address signs other headers"
  if (!(expires >= 1 && expires <= 604_800)) return "the address lasts too long"
  if (!(now() < instant(amzDate) + expires * 1000)) return "the address has expired"
  const signed = pairs
    .filter(([key]) => key !== "X-Amz-Signature")
    .map((pair) => pair.join("="))
    .sort()
    .join("&")
  const { scope, hex } = signature(
    amzDate,
    `${req.method}\n${path}\n${signed}\nhost:${req.headers.host}\n\nhost\nUNSIGNED-PAYLOAD`,
  )
  if (read("X-Amz-Credential") !== `${CELL.accessKey}/${scope}`)
    return "the address is for other keys"
  return same(hex, read("X-Amz-Signature") ?? "") ? null : "the signature does not match"
}

function authorized(
  req: IncomingMessage,
  path: string,
  now: () => number,
  query = "",
): string | null {
  const header = req.headers.authorization ?? ""
  const part = (name: string) => new RegExp(`${name}=([^, ]+)`).exec(header)?.[1]
  const names = (part("SignedHeaders") ?? "").split(";")
  const amzDate = String(req.headers["x-amz-date"] ?? "")
  if (!header.startsWith(`${ALGORITHM} `)) return "the request carries no signature"
  if (
    !["host", "x-amz-content-sha256", "x-amz-date"].every((name) => names.includes(name))
  ) {
    return "the request leaves a required header unsigned"
  }
  if (Math.abs(now() - instant(amzDate)) > 15 * 60_000) return "the clock is skewed"
  const headers = names
    .map((name) => {
      const value = Object.hasOwn(req.headers, name) ? req.headers[name] : ""
      return `${name}:${String(value ?? "").trim()}\n`
    })
    .join("")
  const { scope, hex } = signature(
    amzDate,
    `${req.method}\n${path}\n${query}\n${headers}\n${names.join(";")}\n${String(req.headers["x-amz-content-sha256"] ?? "")}`,
  )
  if (part("Credential") !== `${CELL.accessKey}/${scope}`)
    return "the request is for other keys"
  return same(hex, part("Signature") ?? "") ? null : "the signature does not match"
}

export type BucketRequest = {
  readonly method: string
  readonly key: string | null
  readonly status: number
  readonly presigned: boolean
}

export type FakeBucketHandle = {
  readonly endpoint: string
  readonly objects: Map<string, Buffer>
  readonly requests: readonly BucketRequest[]
  readonly listings: readonly string[]
  seed(key: string, agoMs: number): void
  unsigned(key: string): Promise<number | undefined>
  close(): Promise<void>
}

export type CellInstance = {
  readonly id?: string
  readonly name?: string
  readonly token?: string
  readonly state?: string
  readonly gone?: boolean
}

export type HostedCellHandle = {
  readonly bucket: FakeBucketHandle
  readonly environment: Readonly<Record<string, string>>
  instances(abort: AbortSignal): Promise<readonly CellInstance[]>
  machine(name: string): string
  said(): string
  fault(fields: Readonly<Record<string, unknown>>, abort: AbortSignal): Promise<unknown>
  close(): Promise<void>
}

async function startBucket(
  authority: { readonly key: Buffer; readonly cert: Buffer; readonly ca: Buffer },
  now: () => number,
): Promise<FakeBucketHandle> {
  const objects = new Map<string, Buffer>()
  const modified = new Map<string, string>()
  const listings: string[] = []
  const requests: BucketRequest[] = []
  const server = createServer(
    { key: authority.key, cert: authority.cert },
    (req, res) => {
      const [path = "", query = ""] = (req.url ?? "").split("?")
      const root = `/${CELL.bucket}/`
      const key = path.startsWith(root)
        ? decodeURIComponent(path.slice(root.length))
        : null
      const chunks: Buffer[] = []
      req.on("data", (chunk: Buffer) => chunks.push(chunk))
      req.on("end", () => {
        const finish = (
          status: number,
          body?: string | Buffer,
          headers: Record<string, string | number> = {},
        ) => {
          requests.push({
            method: req.method ?? "GET",
            key,
            status,
            presigned: query.includes("X-Amz-Signature="),
          })
          res.writeHead(status, headers).end(body)
        }
        if (path === `/${CELL.bucket}` && req.method === "GET") {
          const asked = new URLSearchParams(query)
          const prefix = asked.get("prefix") ?? ""
          const refusal =
            asked.get("list-type") !== "2"
              ? "the fake lists only with list-type=2"
              : authorized(req, path, now, query)
          if (refusal) return finish(403, refusal)
          if (!prefix.startsWith(CELL.prefix))
            return finish(403, "the role lists only the deployment's prefix")
          listings.push(prefix)
          const after = asked.get("continuation-token")
          const from = after ? Buffer.from(after, "base64").toString("utf8") : ""
          const matching = [...objects.keys()]
            .filter((each) => each.startsWith(prefix) && each > from)
            .sort()
          const page = matching.slice(
            0,
            Math.min(Number(asked.get("max-keys") ?? PAGE), PAGE),
          )
          const more =
            page.length < matching.length
              ? `<IsTruncated>true</IsTruncated><NextContinuationToken>${Buffer.from(page.at(-1)!).toString("base64")}</NextContinuationToken>`
              : "<IsTruncated>false</IsTruncated>"
          const listed = page.map(
            (each) =>
              `<Contents><Key>${each}</Key><LastModified>${modified.get(each)}</LastModified><Size>${objects.get(each)!.length}</Size></Contents>`,
          )
          return finish(
            200,
            `<?xml version="1.0" encoding="UTF-8"?>\n<ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><Name>${CELL.bucket}</Name><Prefix>${prefix}</Prefix><KeyCount>${listed.length}</KeyCount>${more}${listed.join("")}</ListBucketResult>`,
            { "content-type": "application/xml" },
          )
        }
        if (key === null) return finish(404)
        const byAddress = ["GET", "PUT"].includes(req.method ?? "") && query !== ""
        const refusal = byAddress
          ? presigned(req, path, query, now)
          : query === ""
            ? authorized(req, path, now)
            : "this method takes no signed address"
        if (refusal) return finish(403, refusal)
        if (!key.startsWith(CELL.prefix))
          return finish(403, "the role reaches only the deployment's prefix")
        const held = objects.get(key)
        if (req.method === "PUT") {
          objects.set(key, Buffer.concat(chunks))
          modified.set(key, new Date(now()).toISOString())
          return finish(200)
        }
        if (req.method === "DELETE") {
          objects.delete(key)
          return finish(204)
        }
        if (!held) return finish(403, "the role may not learn that an object is missing")
        if (req.method === "HEAD")
          return finish(200, undefined, { "content-length": held.length })
        if (req.method === "GET") return finish(200, held)
        return finish(405)
      })
    },
  )

  await new Promise<void>((resolve, reject) => {
    server.once("error", reject)
    server.listen(0, "127.0.0.1", () => resolve())
  })
  const port = (server.address() as AddressInfo).port
  return {
    endpoint: `https://127.0.0.1:${port}`,
    objects,
    requests,
    listings,
    seed(key, agoMs) {
      objects.set(key, Buffer.from("left behind"))
      modified.set(key, new Date(now() - agoMs).toISOString())
    },
    unsigned: (key) =>
      new Promise<number | undefined>((resolve, reject) => {
        const asked = httpsRequest(
          {
            host: "127.0.0.1",
            port,
            path: `/${CELL.bucket}/${key}`,
            ca: authority.ca,
            agent: false,
          },
          (got) => {
            got.resume()
            got.on("end", () => resolve(got.statusCode))
          },
        )
        asked.on("error", reject)
        asked.end()
      }),
    close: () =>
      new Promise<void>((resolve) => {
        server.closeAllConnections()
        server.close(() => resolve())
      }),
  }
}

export async function startHostedCell(options: {
  readonly scratch: string
  readonly runner: string
  readonly cloud?: "ec2" | "boat"
  readonly now: () => number
  readonly abort: AbortSignal
}): Promise<HostedCellHandle> {
  const { scratch, runner, cloud = "ec2", now, abort } = options
  const { host } = sandboxHostBinaries(process.env)
  if (!existsSync(host)) {
    throw new Error(
      `nessa-local-sandbox-host is not built (cargo build -p nessa-sandbox --features contract-tests --bins): ${host}`,
    )
  }
  const directory = join(scratch, "cell")
  mkdirSync(directory, { recursive: true })
  chmodSync(directory, 0o755)
  const authority = createTlsAuthority(directory, {
    name: "eval cell",
    alt: "IP:127.0.0.1",
  })
  const trust = join(directory, "roots.pem")
  writeFileSync(
    trust,
    Buffer.concat([
      existsSync(SYSTEM_ROOTS) ? readFileSync(SYSTEM_ROOTS) : Buffer.alloc(0),
      authority.ca,
    ]),
    { mode: 0o644 },
  )
  const bucket = await startBucket(authority, now)
  const root = join(directory, "machines")
  mkdirSync(root, { recursive: true })

  const processes = systemProcesses()
  const waiting = new Map<number, (answer: { ok?: unknown; error?: string }) => void>()
  let nextId = 0

  const child = processes.spawn({
    command: host,
    args: ["--root", root, "--runner", runner, "--cell", cloud, "--image", CELL.image],
    env: { PATH: process.env.PATH ?? "", SSL_CERT_FILE: trust },
    holdStdin: true,
    tag: `eval-hosted-cell-${cloud}`,
    onStdoutLine(line) {
      if (!line.trim()) return
      let answer: { id?: number; ok?: unknown; error?: string }
      try {
        answer = JSON.parse(line) as typeof answer
      } catch {
        return
      }
      if (typeof answer.id === "number") {
        const settle = waiting.get(answer.id)
        if (settle) {
          waiting.delete(answer.id)
          settle(answer)
        }
      }
    },
  })

  void child.exited.then(() => {
    for (const settle of waiting.values()) {
      settle({ error: `the cell exited: ${child.output()}` })
    }
    waiting.clear()
  })

  const call = async <T = unknown>(
    op: string,
    fields: Readonly<Record<string, unknown>>,
    signal: AbortSignal,
  ): Promise<{ readonly ok?: T; readonly error?: string }> => {
    if (child.exitStatus() !== undefined) {
      return { error: `the cell exited: ${child.output()}` }
    }
    const id = ++nextId
    const limit = AbortSignal.any([signal, AbortSignal.timeout(CALL_TIMEOUT_MS)])
    return new Promise((resolve, reject) => {
      if (limit.aborted) {
        reject(limit.reason instanceof Error ? limit.reason : new Error("aborted"))
        return
      }
      const onAbort = () => {
        waiting.delete(id)
        reject(limit.reason instanceof Error ? limit.reason : new Error("aborted"))
      }
      limit.addEventListener("abort", onAbort, { once: true })
      waiting.set(id, (answer) => {
        limit.removeEventListener("abort", onAbort)
        resolve(answer as { readonly ok?: T; readonly error?: string })
      })
      child.writeStdin?.(`${JSON.stringify({ id, op, ...fields })}\n`)
    })
  }

  const close = async () => {
    try {
      child.endStdin?.()
      let timer: ReturnType<typeof setTimeout> | undefined
      const done = await Promise.race([
        child.exited.then(() => true),
        new Promise<boolean>((resolve) => {
          timer = setTimeout(() => resolve(false), STOP_GRACE_MS)
        }),
      ])
      if (timer !== undefined) clearTimeout(timer)
      if (!done && child.exitStatus() === undefined && child.pid > 0) {
        processes.signalGroup(child.pid, "SIGKILL")
        await child.exited
      }
    } finally {
      await bucket.close()
    }
  }

  let endpoint: string
  try {
    const answer = await call<string>("endpoint", {}, abort)
    if (!answer.ok) {
      throw new Error(`the fake ${cloud} did not start: ${answer.error}`)
    }
    endpoint = answer.ok
  } catch (error) {
    await close()
    throw error
  }

  return {
    bucket,
    instances: async (signal) =>
      (await call<readonly CellInstance[]>("instances", {}, signal)).ok ?? [],
    machine: (name) => join(root, "instances", name),
    said: () => child.output(),
    fault: (fields, signal) => call("fault", fields, signal),
    environment: {
      ...(cloud === "boat"
        ? { NESSA_SANDBOX_PROVIDER: "boat", NESSA_BOAT_ENDPOINT: endpoint }
        : {
            NESSA_SANDBOX_PROVIDER: "ec2",
            NESSA_EC2_REGION: CELL.region,
            NESSA_EC2_ENDPOINT: endpoint,
            NESSA_EC2_LAUNCH_TEMPLATE: CELL.launchTemplate,
            NESSA_EC2_SUBNETS: "subnet-0stress",
          }),
      NESSA_SANDBOX_IMAGE: CELL.image,
      NESSA_BLOB_REGION: CELL.region,
      NESSA_BLOB_BUCKET: CELL.bucket,
      NESSA_BLOB_PREFIX: CELL.prefix,
      NESSA_BLOB_ENDPOINT: bucket.endpoint,
      NESSA_AWS_ACCESS_KEY_ID: CELL.accessKey,
      NESSA_AWS_SECRET_ACCESS_KEY: CELL.secretKey,
      SSL_CERT_FILE: trust,
    },
    close,
  }
}
