import { spawn } from "node:child_process"
import { createHash, createHmac, timingSafeEqual } from "node:crypto"
import { chmodSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { createServer, request } from "node:https"
import { join } from "node:path"
import { createInterface } from "node:readline"
import { CannotRun } from "./cli.mjs"
import { runAuthority } from "./run-authority.mjs"
import { repoRoot } from "./server.mjs"

export const CELL = {
  accessKey: "AKIAFAKEFAKEFAKEFAKE",
  secretKey: "fake-secret-key-never-shown",
  region: "us-test-1",
  launchTemplate: "lt-0fake",
  bucket: "nessa-stress-cell",
  prefix: "d_stress/",
  image: `registry.test/nessa-sandbox@sha256:${"5e".repeat(32)}`,
}

const SYSTEM_ROOTS = "/etc/ssl/certs/ca-certificates.crt"
const ALGORITHM = "AWS4-HMAC-SHA256"
const PAGE = 1

const sha256 = (text) => createHash("sha256").update(text).digest("hex")
const hmac = (key, text) => createHmac("sha256", key).update(text).digest()

function signature(amzDate, canonical) {
  const day = amzDate.slice(0, 8)
  const scope = `${day}/${CELL.region}/s3/aws4_request`
  const key = ["aws4_request"].reduce(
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

function same(left, right) {
  const [a, b] = [Buffer.from(left), Buffer.from(right)]
  return a.length === b.length && timingSafeEqual(a, b)
}

function instant(amzDate) {
  const at = /^(\d{4})(\d\d)(\d\d)T(\d\d)(\d\d)(\d\d)Z$/.exec(amzDate)
  return at ? Date.UTC(at[1], at[2] - 1, at[3], at[4], at[5], at[6]) : NaN
}

function presigned(request, path, query) {
  const pairs = query.split("&").map((pair) => pair.split("="))
  const read = (name) => {
    const found = pairs.find(([key]) => key === name)
    return found ? decodeURIComponent(found[1] ?? "") : undefined
  }
  const amzDate = read("X-Amz-Date") ?? ""
  const expires = Number(read("X-Amz-Expires"))
  if (read("X-Amz-Algorithm") !== ALGORITHM) return "the address names no algorithm"
  if (read("X-Amz-SignedHeaders") !== "host") return "the address signs other headers"
  if (!(expires >= 1 && expires <= 604_800)) return "the address lasts too long"
  if (!(Date.now() < instant(amzDate) + expires * 1000)) return "the address has expired"
  const signed = pairs
    .filter(([key]) => key !== "X-Amz-Signature")
    .map((pair) => pair.join("="))
    .sort()
    .join("&")
  const { scope, hex } = signature(
    amzDate,
    `${request.method}\n${path}\n${signed}\nhost:${request.headers.host}\n\nhost\nUNSIGNED-PAYLOAD`,
  )
  if (read("X-Amz-Credential") !== `${CELL.accessKey}/${scope}`)
    return "the address is for other keys"
  return same(hex, read("X-Amz-Signature") ?? "") ? null : "the signature does not match"
}

function authorized(request, path, query = "") {
  const header = request.headers.authorization ?? ""
  const part = (name) => new RegExp(`${name}=([^, ]+)`).exec(header)?.[1]
  const names = (part("SignedHeaders") ?? "").split(";")
  const amzDate = request.headers["x-amz-date"] ?? ""
  if (!header.startsWith(`${ALGORITHM} `)) return "the request carries no signature"
  if (
    !["host", "x-amz-content-sha256", "x-amz-date"].every((name) => names.includes(name))
  )
    return "the request leaves a required header unsigned"
  if (Math.abs(Date.now() - instant(amzDate)) > 15 * 60_000) return "the clock is skewed"
  const headers = names
    .map((name) => `${name}:${String(request.headers[name] ?? "").trim()}\n`)
    .join("")
  const { scope, hex } = signature(
    amzDate,
    `${request.method}\n${path}\n${query}\n${headers}\n${names.join(";")}\n${request.headers["x-amz-content-sha256"]}`,
  )
  if (part("Credential") !== `${CELL.accessKey}/${scope}`)
    return "the request is for other keys"
  return same(hex, part("Signature") ?? "") ? null : "the signature does not match"
}

function startBucket(authority) {
  const objects = new Map()
  const modified = new Map()
  const listings = []
  const requests = []
  const server = createServer(
    { key: authority.key, cert: authority.cert },
    (request, answer) => {
      const [path, query = ""] = request.url.split("?")
      const root = `/${CELL.bucket}/`
      const key = path.startsWith(root)
        ? decodeURIComponent(path.slice(root.length))
        : null
      const chunks = []
      request.on("data", (chunk) => chunks.push(chunk))
      request.on("end", () => {
        const finish = (status, body, headers = {}) => {
          requests.push({
            method: request.method,
            key,
            status,
            presigned: query.includes("X-Amz-Signature="),
          })
          answer.writeHead(status, headers).end(body)
        }
        if (path === `/${CELL.bucket}` && request.method === "GET") {
          const asked = new URLSearchParams(query)
          const prefix = asked.get("prefix") ?? ""
          const refusal =
            asked.get("list-type") !== "2"
              ? "the fake lists only with list-type=2"
              : authorized(request, path, query)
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
              ? `<IsTruncated>true</IsTruncated><NextContinuationToken>${Buffer.from(page.at(-1)).toString("base64")}</NextContinuationToken>`
              : "<IsTruncated>false</IsTruncated>"
          const listed = page.map(
            (each) =>
              `<Contents><Key>${each}</Key><LastModified>${modified.get(each)}</LastModified><Size>${objects.get(each).length}</Size></Contents>`,
          )
          return finish(
            200,
            `<?xml version="1.0" encoding="UTF-8"?>\n<ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/"><Name>${CELL.bucket}</Name><Prefix>${prefix}</Prefix><KeyCount>${listed.length}</KeyCount>${more}${listed.join("")}</ListBucketResult>`,
            { "content-type": "application/xml" },
          )
        }
        if (key === null) return finish(404)
        const byAddress = ["GET", "PUT"].includes(request.method) && query !== ""
        const refusal = byAddress
          ? presigned(request, path, query)
          : query === ""
            ? authorized(request, path)
            : "this method takes no signed address"
        if (refusal) return finish(403, refusal)
        if (!key.startsWith(CELL.prefix))
          return finish(403, "the role reaches only the deployment's prefix")
        const held = objects.get(key)
        if (request.method === "PUT") {
          objects.set(key, Buffer.concat(chunks))
          modified.set(key, new Date().toISOString())
          return finish(200)
        }
        if (request.method === "DELETE") {
          objects.delete(key)
          return finish(204)
        }
        if (!held) return finish(403, "the role may not learn that an object is missing")
        if (request.method === "HEAD")
          return finish(200, undefined, { "content-length": held.length })
        if (request.method === "GET") return finish(200, held)
        return finish(405)
      })
    },
  )
  return new Promise((resolve, reject) => {
    server.once("error", reject)
    server.listen(0, "127.0.0.1", () =>
      resolve({
        endpoint: `https://127.0.0.1:${server.address().port}`,
        objects,
        requests,
        listings,
        seed(key, agoMs) {
          objects.set(key, Buffer.from("left behind"))
          modified.set(key, new Date(Date.now() - agoMs).toISOString())
        },
        unsigned: (key) =>
          new Promise((settle, fail) => {
            const asked = request(
              {
                host: "127.0.0.1",
                port: server.address().port,
                path: `/${CELL.bucket}/${key}`,
                ca: authority.ca,
                agent: false,
              },
              (got) => {
                got.resume()
                got.on("end", () => settle(got.statusCode))
              },
            )
            asked.on("error", fail)
            asked.end()
          }),
        close: () =>
          new Promise((done) => {
            server.closeAllConnections()
            server.close(done)
          }),
      }),
    )
  })
}

export async function startHostedCell({ scratch, runner, cloud = "ec2" }) {
  const host = join(repoRoot, "target/debug/nessa-local-sandbox-host")
  if (!existsSync(host))
    throw new CannotRun(
      "sandboxHosted: no cell host; cargo build -p nessa-sandbox --features contract-tests --bins",
    )
  const directory = join(scratch, "cell")
  mkdirSync(directory)
  chmodSync(directory, 0o755)
  const authority = runAuthority(directory, { name: "stress cell", alt: "IP:127.0.0.1" })
  const trust = join(directory, "roots.pem")
  writeFileSync(
    trust,
    Buffer.concat([
      existsSync(SYSTEM_ROOTS) ? readFileSync(SYSTEM_ROOTS) : Buffer.alloc(0),
      authority.ca,
    ]),
    { mode: 0o644 },
  )
  const bucket = await startBucket(authority)
  const root = join(directory, "machines")
  mkdirSync(root)
  const child = spawn(
    host,
    ["--root", root, "--runner", runner, "--cell", cloud, "--image", CELL.image],
    {
      env: { PATH: process.env.PATH, SSL_CERT_FILE: trust },
      stdio: ["pipe", "pipe", "pipe"],
    },
  )
  let said = ""
  child.stderr.on("data", (chunk) => (said += chunk))
  const waiting = new Map()
  let next = 0
  createInterface({ input: child.stdout }).on("line", (line) => {
    const answer = JSON.parse(line)
    waiting.get(answer.id)?.(answer)
    waiting.delete(answer.id)
  })
  const ended = new Promise((resolve) => child.once("exit", resolve))
  ended.then(() => {
    for (const settle of waiting.values()) settle({ error: `the cell exited: ${said}` })
    waiting.clear()
  })
  const call = (op, fields = {}) =>
    new Promise((resolve) => {
      const id = ++next
      waiting.set(id, resolve)
      child.stdin.write(`${JSON.stringify({ id, op, ...fields })}\n`)
    })
  const endpoint = await call("endpoint")
  if (!endpoint.ok) {
    await bucket.close()
    throw new Error(`the fake ${cloud} did not start: ${endpoint.error}`)
  }
  return {
    bucket,
    instances: async () => (await call("instances")).ok ?? [],
    machine: (name) => join(root, "instances", name),
    said: () => said,
    fault: (fields) => call("fault", fields),
    environment: {
      ...(cloud === "boat"
        ? { NESSA_SANDBOX_PROVIDER: "boat", NESSA_BOAT_ENDPOINT: endpoint.ok }
        : {
            NESSA_SANDBOX_PROVIDER: "ec2",
            NESSA_EC2_REGION: CELL.region,
            NESSA_EC2_ENDPOINT: endpoint.ok,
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
    async close() {
      child.stdin.end()
      await Promise.race([ended, new Promise((resolve) => setTimeout(resolve, 5_000))])
      if (child.exitCode === null) child.kill("SIGKILL")
      await ended
      await bucket.close()
    },
  }
}
