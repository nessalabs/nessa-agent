import { execFileSync } from "node:child_process"
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { createServer } from "node:https"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { bodyOf, oauthRotating } from "./fake-oauth-rotating.mjs"

const SYSTEM_BUNDLES = [
  "/etc/ssl/certs/ca-certificates.crt",
  "/etc/pki/tls/certs/ca-bundle.crt",
  "/etc/ssl/cert.pem",
]

function authority(directory) {
  const openssl = (...args) =>
    execFileSync("openssl", args, { cwd: directory, stdio: "pipe" })
  const ec = ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes"]
  openssl(
    "req",
    "-x509",
    ...ec,
    "-keyout",
    "ca.key",
    "-out",
    "ca.pem",
    "-days",
    "1",
    "-subj",
    "/CN=team oauth run CA",
  )
  openssl(
    "req",
    ...ec,
    "-keyout",
    "key.pem",
    "-out",
    "leaf.csr",
    "-subj",
    "/CN=localhost",
  )
  writeFileSync(
    join(directory, "leaf.ext"),
    "subjectAltName=DNS:localhost,IP:127.0.0.1\nextendedKeyUsage=serverAuth\nbasicConstraints=CA:FALSE\n",
  )
  openssl(
    "x509",
    "-req",
    "-in",
    "leaf.csr",
    "-CA",
    "ca.pem",
    "-CAkey",
    "ca.key",
    "-CAcreateserial",
    "-out",
    "cert.pem",
    "-days",
    "1",
    "-extfile",
    "leaf.ext",
  )
  const ca = readFileSync(join(directory, "ca.pem"))
  const system = SYSTEM_BUNDLES.find((path) => existsSync(path))
  const bundle = join(directory, "bundle.pem")
  writeFileSync(
    bundle,
    Buffer.concat([system ? readFileSync(system) : Buffer.alloc(0), ca]),
  )
  return {
    ca,
    bundle,
    key: readFileSync(join(directory, "key.pem")),
    cert: readFileSync(join(directory, "cert.pem")),
  }
}

const idToken = (account) =>
  [
    Buffer.from('{"alg":"none"}').toString("base64url"),
    Buffer.from(
      JSON.stringify({ email: account, email_verified: true, sub: account }),
    ).toString("base64url"),
    "",
  ].join(".")

function answerMcp(message, account, calls) {
  if (!message || typeof message.method !== "string")
    return [400, { error: "invalid_request" }]
  calls.push({ account, method: message.method, tool: message.params?.name })
  if (message.id === undefined) return [202, null]
  const reply = (result) => [200, { jsonrpc: "2.0", id: message.id, result }]
  switch (message.method) {
    case "initialize":
      return reply({
        protocolVersion: message.params?.protocolVersion,
        capabilities: { tools: {} },
        serverInfo: { name: "team-oauth", version: "1.0.0" },
      })
    case "ping":
      return reply({})
    case "tools/list":
      return reply({
        tools: [
          {
            name: "whoami",
            description: "Says which account this connection is signed in as.",
            inputSchema: { type: "object", properties: {} },
          },
        ],
      })
    case "tools/call":
      return reply({
        content: [{ type: "text", text: account }],
        structuredContent: { account },
      })
    default:
      return [
        200,
        {
          jsonrpc: "2.0",
          id: message.id,
          error: { code: -32601, message: "method not found" },
        },
      ]
  }
}

export async function startFakeTeamOAuth() {
  const directory = mkdtempSync(join(tmpdir(), "nessa-team-oauth-"))
  const tls = authority(directory)
  const oauth = oauthRotating({ clientId: "team-client" })
  const registrations = []
  const revocations = []
  const probes = []
  const calls = []
  let base = ""
  const server = createServer(
    { key: tls.key, cert: tls.cert },
    async (request, response) => {
      const url = new URL(request.url ?? "/", base)
      const send = (status, body, headers = {}) => {
        response.writeHead(status, { "content-type": "application/json", ...headers })
        response.end(JSON.stringify(body))
      }
      if (url.pathname === "/mcp") {
        const checked = oauth.check(request.headers.authorization)
        probes.push({ account: checked.account, error: checked.error })
        if (checked.error)
          return send(
            401,
            { error: "unauthorized" },
            {
              "www-authenticate": `Bearer resource_metadata="${base}/.well-known/oauth-protected-resource"`,
            },
          )
        if (request.method === "DELETE") return send(200, {})
        if (request.method !== "POST") return send(405, { error: "method_not_allowed" })
        const message = await bodyOf(request).catch(() => null)
        const [status, body] = answerMcp(message, checked.account, calls)
        if (body === null) {
          response.writeHead(status)
          return response.end()
        }
        return send(status, body)
      }
      if (url.pathname === "/.well-known/oauth-protected-resource")
        return send(200, {
          resource: `${base}/mcp`,
          authorization_servers: [base],
          scopes_supported: ["mcp"],
        })
      if (url.pathname === "/.well-known/oauth-authorization-server")
        return send(200, {
          issuer: base,
          authorization_endpoint: `${base}/authorize`,
          token_endpoint: `${base}/token`,
          registration_endpoint: `${base}/register`,
          revocation_endpoint: `${base}/revoke`,
          code_challenge_methods_supported: ["S256"],
        })
      if (request.method === "GET" && url.pathname === "/authorize") {
        const location = oauth.authorize(url)
        if (!location) return send(400, { error: "invalid_request" })
        response.writeHead(302, { location })
        return response.end()
      }
      if (request.method === "POST" && url.pathname === "/register") {
        const body = await bodyOf(request).catch(() => null)
        registrations.push(body)
        return send(201, { client_id: oauth.clientId })
      }
      if (request.method === "POST" && url.pathname === "/token") {
        const form = await bodyOf(request).catch(() => null)
        if (!form) return send(400, { error: "invalid_request" })
        const [status, body] = oauth.exchange(form)
        if (status === 200 && form.grant_type === "authorization_code") {
          const account = oauth.check(`Bearer ${body.access_token}`).account
          return send(status, { ...body, id_token: idToken(account) })
        }
        return send(status, body)
      }
      if (request.method === "POST" && url.pathname === "/revoke") {
        revocations.push(await bodyOf(request).catch(() => null))
        return send(200, {})
      }
      send(404, { error: "not_found" })
    },
  )
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve))
  base = `https://localhost:${server.address().port}`
  return {
    resource: `${base}/mcp`,
    environment: { SSL_CERT_FILE: tls.bundle },
    consentAs: (account) => oauth.consentAs(account),
    approve: (authorizeUrl) => oauth.authorize(new URL(authorizeUrl)),
    authorizations: () => [...oauth.log.authorizations],
    codes: () => [...oauth.log.codes],
    registrations: () => [...registrations],
    revocations: () => [...revocations],
    probes: () => [...probes],
    requests: () => [...calls],
    calls: () => calls.filter((each) => each.method === "tools/call"),
    close: () =>
      new Promise((resolve) => {
        server.closeAllConnections?.()
        server.close(() => {
          rmSync(directory, { recursive: true, force: true })
          resolve()
        })
      }),
  }
}
