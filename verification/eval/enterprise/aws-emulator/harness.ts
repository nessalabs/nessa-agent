import assert from "node:assert/strict"
import { createHash, randomBytes, randomUUID } from "node:crypto"
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { delimiter, join, resolve } from "node:path"
import type { Browser, BrowserContext } from "playwright"
import hostedReturnDefaults from "../../../../protocol/defaults/hosted-sign-in-return.json" with { type: "json" }
import { agentHandle, agentLaunches } from "../../src/agents.ts"
import type {
  AgentHandle,
  AgentSpec,
  ChildProcessHandle,
  GatewayEndpoint,
  PersonClient,
  Window,
} from "../../src/api.ts"
import {
  repoRoot,
  WEB_WINDOW_VARIABLE,
  webWindowDirectory,
} from "../../src/capabilities.ts"
import {
  freePort,
  gatewayExecutable,
  MOCK_AGENT_COMMANDS,
  signedOutEnvironment,
  writeAgentConfig,
} from "../../src/gateway-env.ts"
import { systemProcesses } from "../../src/index.ts"
import { connectPerson, signInWithToken } from "../../src/person.ts"
import { realTimer } from "../../src/time.ts"
import { waitFor } from "../../src/wait.ts"
import { openWindowOn } from "../../src/window.ts"
import {
  setOrgOpenAiKey,
  startModelProvider,
  type ModelProviderHandle,
} from "../fake-model-probe.ts"
import { defaultModelOf, replyTurn, settleTurn } from "../group-turns.ts"
import { createTlsAuthority } from "../tls-ca.ts"
import {
  buildDatabaseUrl,
  buildGatewayEnvironment,
  extractHtmlForm,
  parseStackOutputs,
  parseStackStatus,
  REQUIRED_STACK_OUTPUTS,
  signAwsRequest,
} from "./protocol.ts"

export const DEFAULT_EMULATOR_IMAGE =
  "floci/floci@sha256:8e4febf54c41f18b68d7970e81143fea68ed5f50c54688fae0f23a122587a7b5"
export const DEFAULT_ADMIN_EMAIL = "admin@nessa.test"
export const DEFAULT_ADMIN_PASSWORD = "NessaAdmin#2026Test!"
export const DEFAULT_MEMBER_PASSWORD = "NessaMember#2026Test!"
export const DEFAULT_SANDBOX_IMAGE = `nessa/sandbox@sha256:${"a".repeat(64)}`

const TEMPLATE_PATH = join(repoRoot, "deploy/aws/cdk/template/nessa.template.json")
const REGION = process.env.AWS_REGION || "us-east-1"
const ACCESS_KEY = process.env.AWS_ACCESS_KEY_ID || "test"
const SECRET_KEY = process.env.AWS_SECRET_ACCESS_KEY || "test"
const STACK_NAME = process.env.NESSA_AWS_MOCK_STACK || "Nessa"
const PROCESS_TAG = "aws-emulator"
const STOP_GRACE_MS = 5_000
const KILL_WAIT_MS = 2_000
const CLEANUP_DELETE_STACK_MS = 5_000

const HOST_TOOL_VARS = [
  "PATH",
  "HOME",
  "TMPDIR",
  "DOCKER_HOST",
  "DOCKER_CONTEXT",
  "DOCKER_CONFIG",
  "CARGO_HOME",
  "RUSTUP_HOME",
  "RUSTC",
  "XDG_RUNTIME_DIR",
] as const

const processes = systemProcesses()
const clock = realTimer()

export type SignedInPerson = {
  readonly email: string
  readonly principalId: string
  readonly membershipId: string
  readonly token: string
  readonly client: PersonClient
  window(): Promise<Window>
  waitClose(
    timeoutMs?: number,
  ): Promise<{ readonly code?: number; readonly reason?: string }>
  close(): Promise<void>
}

export type SignInOptions = {
  readonly setPassword?: boolean
}

type StartGatewayBaseOptions = {
  readonly agents?: readonly ("claude" | "codex")[]
  readonly identityProvider?: "cognito" | "oidc"
  readonly window?: boolean
  readonly env?: Readonly<Record<string, string>>
}

export type StartGatewayOptions =
  | (StartGatewayBaseOptions & {
      readonly mode: "rds"
      readonly sandboxImage?: string
    })
  | (StartGatewayBaseOptions & {
      readonly mode: "local-ledger"
    })

export type TeamProject = {
  readonly rootId: string
  readonly groupId: string
  readonly profileId: string
  readonly channelId: string
  readonly model: string
  readonly account: string
}

export type SimulatedGateway = {
  readonly url: string
  readonly port: number
  readonly dataDir: string
  readonly env: Readonly<Record<string, string>>
  readonly agents: Readonly<Partial<Record<"claude" | "codex", AgentHandle>>>
  readonly modelProvider: ModelProviderHandle
  logs(): string
  signInAdmin(): Promise<SignedInPerson>
  signInUser(
    email: string,
    password: string,
    options?: SignInOptions,
  ): Promise<SignedInPerson>
  connectWithToken(token: string, instance?: string): Promise<PersonClient>
  inviteAndSignIn(
    admin: SignedInPerson,
    email: string,
    options?: {
      readonly role?: "admin" | "member"
      readonly displayName?: string
      readonly password?: string
    },
  ): Promise<SignedInPerson>
  createTeamProject(
    admin: SignedInPerson,
    options: {
      readonly name: string
      readonly members: readonly SignedInPerson[]
      readonly agent: AgentHandle
      readonly projectName: string
      readonly account: string
    },
  ): Promise<TeamProject>
  reply(
    person: SignedInPerson,
    agent: AgentHandle,
    conversationId: string,
    prompt: string,
    reply: string,
  ): Promise<void>
  settle(
    person: SignedInPerson,
    conversationId: string,
    prompt: string,
  ): Promise<string | undefined>
  stop(): Promise<void>
}

export type AwsEmulatorSession = {
  readonly endpoint: string
  readonly outputs: ReadonlyMap<string, string>
  readonly databaseUrl: string
  readonly modelProvider: ModelProviderHandle
  readonly userPoolId: string
  readonly clientId: string
  awsQuery(service: string, params: Readonly<Record<string, string>>): Promise<string>
  awsJson(
    service: string,
    target: string,
    payload: Readonly<Record<string, unknown>>,
  ): Promise<Record<string, unknown>>
  awsS3(method: string, path: string, body?: string): Promise<string>
  setCognitoPassword(email: string, password: string): Promise<void>
  startGateway(options: StartGatewayOptions): Promise<SimulatedGateway>
  withGateway<T>(
    options: StartGatewayOptions,
    run: (gateway: SimulatedGateway) => Promise<T>,
  ): Promise<T>
}

export type AwsEmulatorHandle = AwsEmulatorSession & {
  close(): Promise<void>
}

export type AwsEmulatorOptions = {
  readonly stackName?: string
  readonly emulatorImage?: string
  readonly adminEmail?: string
  readonly sandboxImage?: string
}

function log(message: string): void {
  process.stderr.write(`[aws-mock] ${message}\n`)
}

function wallNow(): Date {
  return new Date(clock.wallNow?.() ?? 0)
}

function hostToolEnv(
  extra: Readonly<Record<string, string>> = {},
): Record<string, string> {
  const env: Record<string, string> = {}
  for (const name of HOST_TOOL_VARS) {
    const value = process.env[name]
    if (value !== undefined) env[name] = value
  }
  return { ...env, ...extra }
}

function runChecked(
  command: string,
  args: readonly string[],
  env: Readonly<Record<string, string>> = hostToolEnv(),
): string {
  const result = processes.run(command, args, env, PROCESS_TAG)
  if (result.status !== 0) {
    throw new Error(
      `${command} ${args.slice(0, 3).join(" ")} failed (exit ${result.status}):\n${result.stderr || result.stdout}`,
    )
  }
  return result.stdout
}

function ensureNessaBinary(): string {
  const explicit = process.env.NESSA_BIN || process.env.MCP_LIVE_NESSA
  const normalizedEnv = {
    ...process.env,
    MCP_LIVE_NESSA: process.env.MCP_LIVE_NESSA || undefined,
  }
  const candidate = gatewayExecutable(
    process.env.NESSA_BIN ? resolve(process.env.NESSA_BIN) : undefined,
    normalizedEnv,
    repoRoot,
    "stress",
  )
  if (!existsSync(candidate)) {
    if (explicit) {
      throw new Error(`configured nessa binary not found at ${candidate}`)
    }
    log("building nessa binary (cargo build -p nessa-server --bin nessa)")
    runChecked("cargo", [
      "build",
      "--manifest-path",
      join(repoRoot, "Cargo.toml"),
      "-p",
      "nessa-server",
      "--bin",
      "nessa",
    ])
    assert.ok(existsSync(candidate), `expected built nessa binary at ${candidate}`)
  }
  return candidate
}

function ensureWebWindow(): string {
  const dir = webWindowDirectory(process.env, repoRoot)
  const indexHtml = join(dir, "index.html")
  if (!existsSync(indexHtml)) {
    if (process.env[WEB_WINDOW_VARIABLE]) {
      throw new Error(`configured web window not found at ${indexHtml}`)
    }
    log("building web window bundle (pnpm eval:web)")
    runChecked("pnpm", ["--dir", repoRoot, "eval:web"])
    assert.ok(existsSync(indexHtml), `expected built web window at ${indexHtml}`)
  }
  return dir
}

function resolveChromiumExecutable(defaultExecutable: () => string): string | undefined {
  if (process.env.NESSA_EVAL_CHROMIUM) {
    if (!existsSync(process.env.NESSA_EVAL_CHROMIUM)) {
      throw new Error(
        `configured NESSA_EVAL_CHROMIUM not found at ${process.env.NESSA_EVAL_CHROMIUM}`,
      )
    }
    return process.env.NESSA_EVAL_CHROMIUM
  }
  try {
    const defaultPath = defaultExecutable()
    if (defaultPath && existsSync(defaultPath)) {
      return defaultPath
    }
  } catch {
    void 0
  }
  const cacheDir = "/opt/ms-playwright"
  if (existsSync(cacheDir)) {
    const entries = readdirSync(cacheDir)
      .filter((name) => /^chromium-\d+$/.test(name))
      .sort(
        (a, b) =>
          Number(b.slice("chromium-".length)) - Number(a.slice("chromium-".length)),
      )
    for (const entry of entries) {
      for (const rel of ["chrome-linux64/chrome", "chrome-linux/chrome"]) {
        const candidate = join(cacheDir, entry, rel)
        if (existsSync(candidate)) return candidate
      }
    }
  }
  for (const fallback of [
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
  ]) {
    if (existsSync(fallback)) return fallback
  }
  return undefined
}

async function launchChromium(): Promise<Browser> {
  const playwright = await import("playwright")
  const executablePath = resolveChromiumExecutable(() =>
    playwright.chromium.executablePath(),
  )
  return playwright.chromium.launch({
    headless: true,
    ...(executablePath ? { executablePath } : {}),
  })
}

function listSessionDockerResources(
  subcommand: readonly string[],
  resourceNamespace: string,
  toolEnv: Readonly<Record<string, string>>,
): readonly string[] {
  const result = processes.run(
    "docker",
    [...subcommand, "-q", "--filter", `label=floci_namespace=${resourceNamespace}`],
    toolEnv,
    PROCESS_TAG,
  )
  if (result.status !== 0) {
    const detail = (result.stderr || result.stdout).trim()
    log(
      `docker ${subcommand.join(" ")} failed during ${resourceNamespace} cleanup (exit ${result.status})${detail ? `: ${detail}` : ""}`,
    )
    return []
  }
  return result.stdout.trim().split(/\s+/).filter(Boolean)
}

function cleanupSessionDockerResources(
  containerId: string,
  resourceNamespace: string,
): void {
  const toolEnv = hostToolEnv()
  processes.run("docker", ["rm", "-f", "-v", containerId], toolEnv, PROCESS_TAG)
  const containers = listSessionDockerResources(["ps", "-a"], resourceNamespace, toolEnv)
  if (containers.length > 0) {
    processes.run("docker", ["rm", "-f", "-v", ...containers], toolEnv, PROCESS_TAG)
  }
  const networks = listSessionDockerResources(
    ["network", "ls"],
    resourceNamespace,
    toolEnv,
  )
  if (networks.length > 0) {
    processes.run("docker", ["network", "rm", ...networks], toolEnv, PROCESS_TAG)
  }
  const volumes = listSessionDockerResources(["volume", "ls"], resourceNamespace, toolEnv)
  if (volumes.length > 0) {
    processes.run("docker", ["volume", "rm", "-f", ...volumes], toolEnv, PROCESS_TAG)
  }
}

function cookiesOf(response: Response): string {
  const headers = response.headers as Headers & { getSetCookie?: () => string[] }
  const raw = typeof headers.getSetCookie === "function" ? headers.getSetCookie() : []
  return raw.map((entry) => entry.split(";")[0]).join("; ")
}

async function waitExitOrTimeout(
  child: ChildProcessHandle,
  ms: number,
): Promise<boolean> {
  const deadline = new AbortController()
  try {
    return await Promise.race([
      child.exited.then(() => true),
      clock.sleep(ms, deadline.signal).then(() => false),
    ])
  } finally {
    deadline.abort()
  }
}

async function stopChild(child: ChildProcessHandle): Promise<void> {
  if (child.exitStatus() !== undefined) return
  processes.signalGroup(child.pid, "SIGTERM")
  const finished = await waitExitOrTimeout(child, STOP_GRACE_MS)
  if (!finished && child.exitStatus() === undefined) {
    processes.signalGroup(child.pid, "SIGKILL")
    await waitExitOrTimeout(child, KILL_WAIT_MS)
  }
}

async function awsQueryAt(
  endpoint: string,
  service: string,
  params: Readonly<Record<string, string>>,
  signal?: AbortSignal,
): Promise<string> {
  const body = new URLSearchParams(params).toString()
  const headers = signAwsRequest({
    method: "POST",
    url: `${endpoint}/`,
    region: REGION,
    service,
    accessKey: ACCESS_KEY,
    secretKey: SECRET_KEY,
    headers: { "content-type": "application/x-www-form-urlencoded" },
    body,
    now: wallNow(),
  })
  const response = await fetch(`${endpoint}/`, { method: "POST", headers, body, signal })
  const text = await response.text()
  if (!response.ok) {
    throw new Error(
      `${service} ${params.Action ?? ""} failed (${response.status}): ${text}`,
    )
  }
  return text
}

class AwsJsonError extends Error {
  readonly status: number
  readonly code: string | undefined

  constructor(message: string, status: number, code: string | undefined) {
    super(message)
    this.name = "AwsJsonError"
    this.status = status
    this.code = code
  }
}

function parseAwsJsonErrorCode(response: Response, bodyText: string): string | undefined {
  let raw = response.headers.get("x-amzn-errortype") ?? undefined
  if (!raw && bodyText) {
    try {
      const parsed: unknown = JSON.parse(bodyText)
      if (typeof parsed === "object" && parsed !== null) {
        const record = parsed as Record<string, unknown>
        const typeField = Object.hasOwn(record, "__type") ? record.__type : undefined
        const codeField = Object.hasOwn(record, "code") ? record.code : undefined
        if (typeof typeField === "string") raw = typeField
        else if (typeof codeField === "string") raw = codeField
      }
    } catch {
      raw = undefined
    }
  }
  if (!raw) return undefined
  const withoutColon = raw.split(":")[0] ?? raw
  const hashIndex = withoutColon.lastIndexOf("#")
  const normalized = hashIndex >= 0 ? withoutColon.slice(hashIndex + 1) : withoutColon
  return normalized || undefined
}

async function awsJsonAt(
  endpoint: string,
  service: string,
  target: string,
  payload: Readonly<Record<string, unknown>>,
  signal?: AbortSignal,
): Promise<Record<string, unknown>> {
  const body = JSON.stringify(payload)
  const headers = signAwsRequest({
    method: "POST",
    url: `${endpoint}/`,
    region: REGION,
    service,
    accessKey: ACCESS_KEY,
    secretKey: SECRET_KEY,
    headers: {
      "content-type": "application/x-amz-json-1.1",
      "x-amz-target": target,
    },
    body,
    now: wallNow(),
  })
  const response = await fetch(`${endpoint}/`, { method: "POST", headers, body, signal })
  const text = await response.text()
  if (!response.ok) {
    throw new AwsJsonError(
      `${service} ${target} failed (${response.status}): ${text}`,
      response.status,
      parseAwsJsonErrorCode(response, text),
    )
  }
  return text ? (JSON.parse(text) as Record<string, unknown>) : {}
}

async function awsS3At(
  endpoint: string,
  method: string,
  path: string,
  body = "",
): Promise<string> {
  const url = `${endpoint}${path}`
  const headers = signAwsRequest({
    method,
    url,
    region: REGION,
    service: "s3",
    accessKey: ACCESS_KEY,
    secretKey: SECRET_KEY,
    body,
    now: wallNow(),
  })
  const init: RequestInit = { method, headers }
  if (method === "PUT" || method === "POST") {
    init.body = body
  }
  const response = await fetch(url, init)
  const text = await response.text()
  if (!response.ok) {
    throw new Error(`s3 ${method} ${path} failed (${response.status}): ${text}`)
  }
  return text
}

async function setCognitoPasswordAt(
  endpoint: string,
  userPoolId: string,
  username: string,
  password: string,
): Promise<void> {
  await awsJsonAt(
    endpoint,
    "cognito-idp",
    "AWSCognitoIdentityProviderService.AdminSetUserPassword",
    {
      UserPoolId: userPoolId,
      Username: username,
      Password: password,
      Permanent: true,
    },
  )
}

async function signInCognitoPkce(
  endpoint: string,
  userPoolId: string,
  clientId: string,
  username: string,
  password: string,
): Promise<string> {
  const discoveryRes = await fetch(
    `${endpoint}/${userPoolId}/.well-known/openid-configuration`,
  )
  assert.equal(discoveryRes.status, 200, "OIDC discovery returned 200")
  const discovery = (await discoveryRes.json()) as {
    readonly authorization_endpoint: string
    readonly token_endpoint: string
  }

  const redirectUri = `http://${hostedReturnDefaults.loopbackHost}:${hostedReturnDefaults.loopbackPort}${hostedReturnDefaults.callbackPath}`
  const state = randomBytes(16).toString("base64url")
  const codeVerifier = randomBytes(32).toString("base64url")
  const codeChallenge = createHash("sha256").update(codeVerifier).digest("base64url")

  const authorizeUrl = new URL(discovery.authorization_endpoint)
  authorizeUrl.searchParams.set("client_id", clientId)
  authorizeUrl.searchParams.set("response_type", "code")
  authorizeUrl.searchParams.set("scope", "openid profile email")
  authorizeUrl.searchParams.set("redirect_uri", redirectUri)
  authorizeUrl.searchParams.set("state", state)
  authorizeUrl.searchParams.set("code_challenge", codeChallenge)
  authorizeUrl.searchParams.set("code_challenge_method", "S256")

  let loginRes = await fetch(authorizeUrl, { redirect: "manual" })
  let cookieHeader = cookiesOf(loginRes)
  if (loginRes.status >= 300 && loginRes.status < 400) {
    const location = loginRes.headers.get("location")
    assert.ok(location, "authorize endpoint redirected to hosted login")
    loginRes = await fetch(new URL(location, endpoint), {
      redirect: "manual",
      headers: cookieHeader ? { cookie: cookieHeader } : {},
    })
    const more = cookiesOf(loginRes)
    if (more) cookieHeader = cookieHeader ? `${cookieHeader}; ${more}` : more
  }
  assert.equal(loginRes.status, 200, "hosted login page rendered")
  const { action, fields } = extractHtmlForm(await loginRes.text())
  fields.set("username", username)
  fields.set("password", password)

  const submitRes = await fetch(new URL(action, endpoint), {
    method: "POST",
    redirect: "manual",
    headers: {
      "content-type": "application/x-www-form-urlencoded",
      ...(cookieHeader ? { cookie: cookieHeader } : {}),
    },
    body: fields.toString(),
  })
  assert.ok(
    submitRes.status >= 300 && submitRes.status < 400,
    `hosted login POST redirected (got ${submitRes.status})`,
  )
  const callbackLocation = submitRes.headers.get("location")
  assert.ok(callbackLocation, "hosted login redirect carried callback location")
  const callbackUrl = new URL(callbackLocation)
  assert.equal(callbackUrl.searchParams.get("state"), state, "OAuth state echoed back")
  const code = callbackUrl.searchParams.get("code")
  assert.ok(code, `OAuth callback returned authorization code (${callbackLocation})`)

  const tokenRes = await fetch(discovery.token_endpoint, {
    method: "POST",
    headers: { "content-type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({
      grant_type: "authorization_code",
      client_id: clientId,
      redirect_uri: redirectUri,
      code,
      code_verifier: codeVerifier,
    }).toString(),
  })
  const tokenBody = await tokenRes.text()
  assert.equal(tokenRes.status, 200, `PKCE token exchange succeeded: ${tokenBody}`)
  const tokens = JSON.parse(tokenBody) as { readonly id_token?: string }
  assert.ok(tokens.id_token, `Cognito issued an id_token via PKCE for ${username}`)
  return tokens.id_token
}

async function deployOrAdoptStack(
  endpoint: string,
  stackName: string,
  adminEmail: string,
  sandboxImage: string,
  adoptExisting: boolean,
  signal: AbortSignal,
  onStackCreated: () => void,
): Promise<{ readonly outputs: Map<string, string>; readonly created: boolean }> {
  if (adoptExisting) {
    const existingXml = await awsQueryAt(
      endpoint,
      "cloudformation",
      {
        Action: "DescribeStacks",
        Version: "2010-05-15",
        StackName: stackName,
      },
      signal,
    ).catch(() => undefined)
    if (existingXml && parseStackStatus(existingXml) === "CREATE_COMPLETE") {
      const outputs = parseStackOutputs(existingXml)
      for (const key of REQUIRED_STACK_OUTPUTS) {
        assert.ok(outputs.get(key), `adopted stack output ${key} is present`)
      }
      const userPoolId = outputs.get("UserPoolId") ?? ""
      const clientId = outputs.get("UserPoolClientId") ?? ""
      const expectedRedirect = `http://${hostedReturnDefaults.loopbackHost}:${hostedReturnDefaults.loopbackPort}${hostedReturnDefaults.callbackPath}`
      const described = (await awsJsonAt(
        endpoint,
        "cognito-idp",
        "AWSCognitoIdentityProviderService.DescribeUserPoolClient",
        { UserPoolId: userPoolId, ClientId: clientId },
        signal,
      )) as {
        readonly UserPoolClient?: { readonly CallbackURLs?: readonly string[] }
      }
      const callbacks = described.UserPoolClient?.CallbackURLs ?? []
      if (!callbacks.includes(expectedRedirect)) {
        throw new Error(
          `adopted stack ${stackName} user pool client ${clientId} does not register ${expectedRedirect} (found: ${callbacks.join(", ") || "none"}); delete or recreate the stale emulator stack before running`,
        )
      }
      log(`adopted existing stack ${stackName} with ${outputs.size} outputs`)
      return { outputs, created: false }
    }
  }
  if (signal.aborted) {
    throw new Error("AWS emulator session is closing")
  }

  const templateBody = readFileSync(TEMPLATE_PATH, "utf8")
  const params: Record<string, string> = {
    Action: "CreateStack",
    Version: "2010-05-15",
    StackName: stackName,
    TemplateBody: templateBody,
    "Capabilities.member.1": "CAPABILITY_IAM",
    "Capabilities.member.2": "CAPABILITY_NAMED_IAM",
  }
  const stackParameters: readonly (readonly [string, string])[] = [
    ["DeploymentId", "nessa"],
    ["CellId", "main"],
    ["GatewayAddress", "team.nessa.test"],
    ["AdminEmail", adminEmail],
    ["NessaVersion", "0.0.0-mock"],
    ["BundleUrl", "https://releases.nessa.test/nessa.tar.zst"],
    ["BundleSha256", "0".repeat(64)],
    ["HostImageId", "ami-12345678"],
    ["SandboxImage", sandboxImage],
  ]
  stackParameters.forEach(([key, value], index) => {
    params[`Parameters.member.${index + 1}.ParameterKey`] = key
    params[`Parameters.member.${index + 1}.ParameterValue`] = value
  })
  log(`deploying ${TEMPLATE_PATH} as stack ${stackName}`)
  await awsQueryAt(endpoint, "cloudformation", params, signal)
  onStackCreated()

  const waitSignal = AbortSignal.any([signal, AbortSignal.timeout(180_000)])
  const describeXml = await waitFor(
    async () => {
      const xml = await awsQueryAt(
        endpoint,
        "cloudformation",
        {
          Action: "DescribeStacks",
          Version: "2010-05-15",
          StackName: stackName,
        },
        waitSignal,
      )
      const status = parseStackStatus(xml)
      if (status === "CREATE_COMPLETE") return xml
      if (status && (status.includes("FAILED") || status.includes("ROLLBACK"))) {
        const events = await awsQueryAt(
          endpoint,
          "cloudformation",
          {
            Action: "DescribeStackEvents",
            Version: "2010-05-15",
            StackName: stackName,
          },
          waitSignal,
        ).catch(() => "")
        throw new Error(`stack ${stackName} entered ${status}\n${events}`)
      }
      return null
    },
    (xml): xml is string => xml !== null,
    waitSignal,
    `stack ${stackName} CREATE_COMPLETE`,
  )
  assert.ok(describeXml)

  const outputs = parseStackOutputs(describeXml)
  for (const key of REQUIRED_STACK_OUTPUTS) {
    assert.ok(outputs.get(key), `stack output ${key} is present`)
  }
  log(`stack CREATE_COMPLETE with ${outputs.size} outputs`)
  return { outputs, created: true }
}

function generateSandboxRootCa(dir: string): {
  readonly certPath: string
  readonly keyPath: string
} {
  const certPath = join(dir, "cert.pem")
  const keyPath = join(dir, "key.pem")
  runChecked("openssl", [
    "req",
    "-x509",
    "-newkey",
    "ec",
    "-pkeyopt",
    "ec_paramgen_curve:prime256v1",
    "-nodes",
    "-days",
    "365",
    "-subj",
    "/CN=Nessa sandbox root",
    "-addext",
    "basicConstraints=critical,CA:TRUE,pathlen:0",
    "-addext",
    "keyUsage=critical,keyCertSign,cRLSign",
    "-keyout",
    keyPath,
    "-out",
    certPath,
  ])
  return { certPath, keyPath }
}

function parseDatabaseSecret(raw: unknown): {
  readonly username: string
  readonly password: string
} {
  assert.equal(typeof raw, "string", "Secrets Manager returned a SecretString")
  const parsed: unknown = JSON.parse(raw as string)
  assert.ok(
    typeof parsed === "object" && parsed !== null,
    "database secret JSON is an object",
  )
  const record = parsed as Record<string, unknown>
  const username = Object.hasOwn(record, "username") ? record.username : undefined
  const password = Object.hasOwn(record, "password") ? record.password : undefined
  assert.ok(
    typeof username === "string" && username.length > 0,
    "database secret contains a non-empty username",
  )
  assert.ok(
    typeof password === "string" && password.length > 0,
    "database secret contains a non-empty password",
  )
  return { username, password }
}

async function startEmulatorContainer(
  image: string,
  signal: AbortSignal,
  onStarted: (stop: () => Promise<void>) => void,
): Promise<{
  readonly endpoint: string
  readonly gatewayEndpoint: string
  readonly external: boolean
  stop(): Promise<void>
}> {
  if (process.env.AWS_ENDPOINT_URL) {
    if (signal.aborted) {
      throw new Error("AWS emulator startup aborted")
    }
    const gatewayEndpoint = process.env.AWS_ENDPOINT_URL
    const endpoint = gatewayEndpoint.replace(/\/$/, "")
    const healthUrl = new URL(`${endpoint}/_floci/health`)
    log(`using existing AWS_ENDPOINT_URL=${gatewayEndpoint}`)
    const probeSignal = AbortSignal.any([signal, AbortSignal.timeout(10_000)])
    await waitFor(
      async () => {
        const res = await fetch(healthUrl, { signal: probeSignal }).catch(() => null)
        return res !== null && res.status === 200
      },
      (ready) => ready,
      probeSignal,
      `existing AWS emulator ${healthUrl.toString()}`,
    )
    return { endpoint, gatewayEndpoint, external: true, stop: async () => {} }
  }
  const port = await freePort()
  if (signal.aborted) {
    throw new Error("AWS emulator startup aborted")
  }
  const endpoint = `http://127.0.0.1:${port}`
  const resourceNamespace = `m${randomBytes(5).toString("hex")}`
  const name = `nessa-aws-mock-${resourceNamespace}`
  log(`starting ${image} on ${endpoint} (namespace ${resourceNamespace})`)
  const containerId = runChecked("docker", [
    "run",
    "-d",
    "--rm",
    "--name",
    name,
    "--label",
    `nessa.aws_emulator_session=${resourceNamespace}`,
    "-p",
    `127.0.0.1:${port}:4566`,
    "-v",
    "/var/run/docker.sock:/var/run/docker.sock",
    "-e",
    `FLOCI_BASE_URL=${endpoint}`,
    "-e",
    `FLOCI_DEFAULT_REGION=${REGION}`,
    "-e",
    `FLOCI_DOCKER_RESOURCE_NAMESPACE=${resourceNamespace}`,
    "-e",
    "FLOCI_AUTH_VALIDATE_SIGNATURES=true",
    image,
  ]).trim()

  let stopped = false
  const stop = async () => {
    if (stopped) return
    stopped = true
    cleanupSessionDockerResources(containerId, resourceNamespace)
  }
  onStarted(stop)

  try {
    const readySignal = AbortSignal.any([signal, AbortSignal.timeout(60_000)])
    await waitFor(
      async () => {
        const res = await fetch(`${endpoint}/_floci/health`, {
          signal: readySignal,
        }).catch(() => null)
        return res !== null && res.status === 200
      },
      (ready) => ready,
      readySignal,
      "AWS emulator /_floci/health",
    )
    return { endpoint, gatewayEndpoint: endpoint, external: false, stop }
  } catch (error) {
    await stop()
    throw error
  }
}

export async function openAwsEmulator(
  options: AwsEmulatorOptions = {},
): Promise<AwsEmulatorHandle> {
  const stackName = options.stackName ?? STACK_NAME
  const emulatorImage =
    options.emulatorImage ?? process.env.AWS_EMULATOR_IMAGE ?? DEFAULT_EMULATOR_IMAGE
  const adminEmail = options.adminEmail ?? DEFAULT_ADMIN_EMAIL
  const sandboxImage = options.sandboxImage ?? DEFAULT_SANDBOX_IMAGE

  const nessaBin = ensureNessaBinary()
  const sessionAbort = new AbortController()
  const activeGateways = new Set<SimulatedGateway>()
  const pendingStoppers = new Set<() => Promise<void>>()
  let workDir: string | undefined
  let emulator:
    | {
        readonly endpoint: string
        readonly gatewayEndpoint: string
        readonly external: boolean
        stop(): Promise<void>
      }
    | undefined
  let modelProvider: ModelProviderHandle | undefined
  let sharedBrowser: Promise<Browser> | undefined
  let createdStack = false
  let cleanupPromise: Promise<void> | undefined

  const assertOpen = (): void => {
    if (sessionAbort.signal.aborted) {
      throw new Error("AWS emulator session is closing")
    }
  }

  const getBrowser = async (): Promise<Browser> => {
    assertOpen()
    if (!sharedBrowser) {
      const launching = launchChromium().then((launched) => {
        launched.on("disconnected", () => {
          if (sharedBrowser === launching) sharedBrowser = undefined
        })
        return launched
      })
      launching.catch(() => {
        if (sharedBrowser === launching) sharedBrowser = undefined
      })
      sharedBrowser = launching
    }
    const browser = await sharedBrowser
    if (sessionAbort.signal.aborted) {
      await browser.close().catch(() => undefined)
      throw new Error("AWS emulator session is closing")
    }
    return browser
  }

  const onSignal = (signal: NodeJS.Signals) => {
    void cleanup().finally(() => {
      process.exit(signal === "SIGINT" ? 130 : 143)
    })
  }

  const cleanup = (): Promise<void> => {
    cleanupPromise ??= (async () => {
      sessionAbort.abort()
      process.off("SIGINT", onSignal)
      process.off("SIGTERM", onSignal)
      for (const gw of [...activeGateways]) {
        await gw.stop().catch(() => undefined)
      }
      for (const stopPending of [...pendingStoppers]) {
        pendingStoppers.delete(stopPending)
        await stopPending().catch(() => undefined)
      }
      if (sharedBrowser) {
        const pendingBrowser = sharedBrowser
        sharedBrowser = undefined
        await pendingBrowser.then((browser) => browser.close()).catch(() => undefined)
      }
      if (modelProvider) {
        await modelProvider.close().catch(() => undefined)
      }
      try {
        if (createdStack && emulator) {
          await awsQueryAt(
            emulator.endpoint,
            "cloudformation",
            {
              Action: "DeleteStack",
              Version: "2010-05-15",
              StackName: stackName,
            },
            AbortSignal.timeout(CLEANUP_DELETE_STACK_MS),
          ).catch(() => undefined)
        }
      } finally {
        if (emulator) {
          await emulator.stop().catch(() => undefined)
        }
        if (workDir) {
          rmSync(workDir, { recursive: true, force: true })
        }
      }
    })()
    return cleanupPromise
  }

  process.once("SIGINT", onSignal)
  process.once("SIGTERM", onSignal)

  try {
    workDir = mkdtempSync(join(tmpdir(), "nessa-aws-mock-"))
    let containerStop: (() => Promise<void>) | undefined
    emulator = await startEmulatorContainer(
      emulatorImage,
      sessionAbort.signal,
      (stop) => {
        containerStop = stop
        pendingStoppers.add(stop)
      },
    )
    if (containerStop) {
      pendingStoppers.delete(containerStop)
    }
    assertOpen()
    modelProvider = await startModelProvider()
    assertOpen()
    const emulatorEndpoint = emulator.endpoint
    const emulatorGatewayEndpoint = emulator.gatewayEndpoint
    const liveModelProvider = modelProvider

    const deployed = await deployOrAdoptStack(
      emulatorEndpoint,
      stackName,
      adminEmail,
      sandboxImage,
      emulator.external,
      sessionAbort.signal,
      () => {
        createdStack = true
      },
    )
    createdStack = deployed.created
    assertOpen()
    const outputs = deployed.outputs

    const secretResp = await awsJsonAt(
      emulatorEndpoint,
      "secretsmanager",
      "secretsmanager.GetSecretValue",
      { SecretId: outputs.get("DatabaseSecretArn") ?? "" },
    )
    assertOpen()
    const secret = parseDatabaseSecret(secretResp.SecretString)
    const databaseUrl = buildDatabaseUrl({
      username: secret.username,
      password: secret.password,
      endpoint: outputs.get("DatabaseEndpoint") ?? "",
    })
    log(
      `fetched DB credentials from Secrets Manager for ${outputs.get("DatabaseEndpoint")}`,
    )

    const userPoolId = outputs.get("UserPoolId") ?? ""
    const clientId = outputs.get("UserPoolClientId") ?? ""
    const deploymentId = outputs.get("GatewayDeployment") ?? "nessa"
    const rdsRootCaImported = { done: false }
    let gatewaySeq = 0

    const startGateway = async (
      gwOptions: StartGatewayOptions,
    ): Promise<SimulatedGateway> => {
      assertOpen()
      gatewaySeq += 1
      const instanceRoot = join(workDir!, `gw-${gatewaySeq}`)
      const dataDir = join(instanceRoot, "data")
      const homeDir = join(instanceRoot, "home")
      const workloadDir = join(instanceRoot, "workload")
      const workspaceDir = join(instanceRoot, "workspace")
      for (const dir of [instanceRoot, dataDir, homeDir, workloadDir, workspaceDir]) {
        mkdirSync(dir, { recursive: true, mode: 0o700 })
        chmodSync(dir, 0o700)
      }

      const agentsMap: Partial<Record<"claude" | "codex", AgentHandle>> = {}
      if (gwOptions.agents && gwOptions.agents.length > 0) {
        const specs: Record<string, AgentSpec> = {}
        for (const kind of gwOptions.agents) {
          specs[kind] = { kind, native: false }
        }
        const launches = await agentLaunches(specs, instanceRoot, repoRoot)
        assertOpen()
        writeAgentConfig(join(dataDir, "config.json"), workspaceDir, launches)
        for (const launch of launches) {
          if (launch.kind === "claude" || launch.kind === "codex") {
            agentsMap[launch.kind] = await agentHandle(launch, () => false)
          }
        }
        assertOpen()
      }

      if (gwOptions.mode === "rds") {
        const replicaHost = `${deploymentId}.replicas.nessa.internal`
        createTlsAuthority(workloadDir, {
          name: replicaHost,
          alt: `DNS:${replicaHost}`,
        })
        chmodSync(join(workloadDir, "key.pem"), 0o600)
      }

      const port = await freePort()
      assertOpen()
      const baseEnv = signedOutEnvironment(instanceRoot, process.env)
      const env: Record<string, string> = {
        ...baseEnv,
        PATH: [MOCK_AGENT_COMMANDS, baseEnv.PATH].filter(Boolean).join(delimiter),
        ...buildGatewayEnvironment({
          endpoint: emulatorGatewayEndpoint,
          outputs,
          databaseUrl: gwOptions.mode === "rds" ? databaseUrl : undefined,
          dataDir,
          workloadDir: gwOptions.mode === "rds" ? workloadDir : undefined,
          port,
          accessKey: ACCESS_KEY,
          secretKey: SECRET_KEY,
          sandboxImage: gwOptions.mode === "rds" ? gwOptions.sandboxImage : undefined,
          identityProvider: gwOptions.identityProvider ?? "cognito",
          firstAdmin: adminEmail,
        }),
        NESSA_EGRESS_OPENAI_URL: liveModelProvider.openaiUrl,
        NESSA_EGRESS_ANTHROPIC_URL: liveModelProvider.anthropicUrl,
        NESSA_EGRESS_REPORT_ACCOUNTS: liveModelProvider.reportAccountsPath,
        ...(gwOptions.agents?.includes("claude")
          ? { ANTHROPIC_API_KEY: liveModelProvider.key(`claude-${gatewaySeq}`) }
          : {}),
        ...gwOptions.env,
      }

      if (gwOptions.mode === "rds" && !rdsRootCaImported.done) {
        log("running nessa deployment check against emulated RDS Postgres")
        runChecked(nessaBin, ["deployment", "check"], env)
        log("running nessa deployment import-sandbox-ca --if-absent (emulated KMS + RDS)")
        const rootCaDir = join(instanceRoot, "sandbox-root")
        mkdirSync(rootCaDir, { recursive: true, mode: 0o700 })
        const { certPath, keyPath } = generateSandboxRootCa(rootCaDir)
        runChecked(
          nessaBin,
          [
            "deployment",
            "import-sandbox-ca",
            "--cert",
            certPath,
            "--key",
            keyPath,
            "--if-absent",
          ],
          env,
        )
        runChecked(
          nessaBin,
          [
            "deployment",
            "import-sandbox-ca",
            "--cert",
            certPath,
            "--key",
            keyPath,
            "--if-absent",
          ],
          env,
        )
        rdsRootCaImported.done = true
      }

      assertOpen()
      const url = `http://127.0.0.1:${port}`
      const gatewayEndpoint: GatewayEndpoint = {
        url,
        ownerTokenFile: "",
        directory: dataDir,
        namespace: dataDir,
        appTokenFile: "",
      }
      const serverArgs = gwOptions.window
        ? ["server", "--web", ensureWebWindow()]
        : ["server"]
      const proc = processes.spawn({
        command: nessaBin,
        args: serverArgs,
        env,
        tag: PROCESS_TAG,
      })
      const stopProc = () => stopChild(proc)
      pendingStoppers.add(stopProc)

      try {
        await waitFor(
          async () => {
            const exited = proc.exitStatus()
            if (exited !== undefined) {
              throw new Error(
                `nessa server (${gwOptions.mode}) exited early (${exited.code ?? exited.signal}):\n${proc.output()}`,
              )
            }
            const res = await fetch(`${url}/health`).catch(() => null)
            return res !== null && res.status === 200
          },
          (ready) => ready,
          AbortSignal.any([sessionAbort.signal, AbortSignal.timeout(60_000)]),
          `nessa server (${gwOptions.mode}) /health`,
        )
        assertOpen()
        const findTokenFiles = (dir: string): string[] => {
          if (!existsSync(dir)) return []
          const found: string[] = []
          for (const entry of readdirSync(dir, { withFileTypes: true })) {
            const full = join(dir, entry.name)
            if (entry.isDirectory()) {
              found.push(...findTokenFiles(full))
            } else if (entry.name.endsWith(".token")) {
              found.push(full)
            }
          }
          return found
        }
        assert.deepEqual(
          findTokenFiles(instanceRoot),
          [],
          "hosted gateway must not write any local *.token files",
        )
        if (gwOptions.mode === "rds") {
          assert.equal(
            existsSync(join(dataDir, "auth", "credentials.v1.json")),
            false,
            "shared RDS hosted gateway must not write local credentials.v1.json",
          )
        }
      } catch (error) {
        pendingStoppers.delete(stopProc)
        await stopChild(proc)
        throw error
      }

      const gatewayAbort = new AbortController()
      const openClients = new Set<PersonClient>()
      const openContexts = new Set<BrowserContext>()
      let personSeq = 0

      const assertGatewayOpen = (): void => {
        if (sessionAbort.signal.aborted || gatewayAbort.signal.aborted) {
          throw new Error("gateway is closing")
        }
      }

      const connectWithToken = async (
        token: string,
        instance?: string,
      ): Promise<PersonClient> => {
        assertGatewayOpen()
        personSeq += 1
        const client = await connectPerson(
          gatewayEndpoint,
          instance ?? `aws-mock-${gatewaySeq}-${personSeq}`,
          token,
        )
        if (sessionAbort.signal.aborted || gatewayAbort.signal.aborted) {
          client.close()
          throw new Error("gateway is closing")
        }
        openClients.add(client)
        return client
      }

      const signInUser = async (
        email: string,
        password: string,
        signInOptions: SignInOptions = {},
      ): Promise<SignedInPerson> => {
        assertGatewayOpen()
        if (signInOptions.setPassword === true) {
          await setCognitoPasswordAt(emulatorEndpoint, userPoolId, email, password)
          assertGatewayOpen()
        }
        const token = await signInCognitoPkce(
          emulatorEndpoint,
          userPoolId,
          clientId,
          email,
          password,
        )
        assertGatewayOpen()
        const client = await waitFor(
          async () => {
            try {
              return await connectWithToken(token)
            } catch {
              return null
            }
          },
          (connected): connected is PersonClient => connected !== null,
          AbortSignal.any([
            sessionAbort.signal,
            gatewayAbort.signal,
            AbortSignal.timeout(30_000),
          ]),
          `${email} sign-in after Cognito listing catch-up`,
        )
        assert.ok(client)

        let closedEvent: { readonly code?: number; readonly reason?: string } | undefined
        let resolveClosed:
          | ((value: { readonly code?: number; readonly reason?: string }) => void)
          | undefined
        const closedPromise = new Promise<{
          readonly code?: number
          readonly reason?: string
        }>((resolveEvent) => {
          resolveClosed = resolveEvent
        })
        client.onConnectionStateChange((state) => {
          if (state.status === "closed" && closedEvent === undefined) {
            const err = state.error as
              | {
                  readonly closeCode?: number
                  readonly code?: number
                  readonly closeReason?: string
                }
              | undefined
            closedEvent = {
              code: err?.closeCode ?? err?.code,
              reason: err?.closeReason ?? state.error?.message,
            }
            resolveClosed?.(closedEvent)
          }
        })

        let session: Awaited<ReturnType<PersonClient["auth"]["session"]>>
        try {
          session = await client.calls.connection.get()
          assert.ok(session.principalId, `${email} authenticated with a principalId`)
          assert.ok(session.membershipId, `${email} authenticated with a membershipId`)
        } catch (error) {
          openClients.delete(client)
          client.close()
          throw error
        }
        const personContexts = new Set<BrowserContext>()
        let personClosed = false
        const assertPersonOpen = (): void => {
          assertGatewayOpen()
          if (personClosed) {
            throw new Error(`${email} session is closed`)
          }
        }
        return {
          email,
          principalId: session.principalId,
          membershipId: session.membershipId,
          token,
          client,
          async window() {
            assertPersonOpen()
            assert.ok(
              gwOptions.window,
              "gateway must be started with window: true before opening a window",
            )
            const browser = await getBrowser()
            assertPersonOpen()
            return openWindowOn(
              browser,
              "chromium",
              async (page) => {
                assertPersonOpen()
                await signInWithToken(page, url, token, clock)
                assertPersonOpen()
              },
              {
                onContextOpen: (context) => {
                  openContexts.add(context)
                  personContexts.add(context)
                },
                onContextClose: (context) => {
                  openContexts.delete(context)
                  personContexts.delete(context)
                },
              },
            )
          },
          async waitClose(timeoutMs = 20_000) {
            if (closedEvent) return closedEvent
            const timer = new AbortController()
            try {
              const result = await Promise.race([
                closedPromise,
                clock.sleep(timeoutMs, timer.signal).then(() => {
                  if (timer.signal.aborted) return closedPromise
                  throw new Error(`${email} session did not close within ${timeoutMs}ms`)
                }),
              ])
              assert.ok(result)
              return result
            } finally {
              timer.abort()
            }
          },
          async close() {
            personClosed = true
            for (const context of [...personContexts]) {
              personContexts.delete(context)
              openContexts.delete(context)
              await context.close().catch(() => undefined)
            }
            openClients.delete(client)
            client.close()
          },
        }
      }

      const gateway: SimulatedGateway = {
        url,
        port,
        dataDir,
        env,
        agents: agentsMap,
        modelProvider: liveModelProvider,
        logs: () => proc.output(),
        signInAdmin: () =>
          signInUser(adminEmail, DEFAULT_ADMIN_PASSWORD, { setPassword: true }),
        signInUser,
        connectWithToken,
        async inviteAndSignIn(admin, email, inviteOptions = {}) {
          const role = inviteOptions.role ?? "member"
          const displayName = inviteOptions.displayName ?? email.split("@")[0] ?? "Member"
          const invited = await admin.client.calls.organization.createInvite({
            email,
            role,
            displayName,
          })
          assert.ok(invited.inviteId, `person.invite returned inviteId for ${email}`)
          const waiting = await admin.client.calls.organization.listInvites()
          assert.ok(
            waiting.invites.some((each) => each.email === email),
            `person.invites lists ${email}`,
          )
          if (gwOptions.identityProvider === "oidc") {
            await awsJsonAt(
              emulatorEndpoint,
              "cognito-idp",
              "AWSCognitoIdentityProviderService.AdminCreateUser",
              {
                UserPoolId: userPoolId,
                Username: email,
                MessageAction: "SUPPRESS",
                UserAttributes: [
                  { Name: "email", Value: email },
                  { Name: "email_verified", Value: "true" },
                  { Name: "name", Value: displayName },
                ],
              },
            ).catch((error) => {
              if (!(
                error instanceof AwsJsonError && error.code === "UsernameExistsException"
              )) {
                throw error
              }
            })
          }
          return signInUser(email, inviteOptions.password ?? DEFAULT_MEMBER_PASSWORD, {
            setPassword: true,
          })
        },
        async createTeamProject(admin, projectOptions) {
          const listed = await admin.client.calls.organization.listGroups()
          const root = listed.groups.find((each) => each.parentId === null)
          assert.ok(root, "organization has a root group")
          await setOrgOpenAiKey(
            admin.client,
            root.id,
            `org-key-${projectOptions.account}-${randomUUID()}`,
          )

          const team = await admin.client.calls.organization.createGroup({
            revision: (await admin.client.calls.organization.listGroups()).revision,
            parentId: root.id,
            name: projectOptions.name,
          })
          let revision = team.revision
          for (const member of projectOptions.members) {
            const added = await admin.client.calls.organization.addGroupMember({
              revision,
              groupId: team.groupId,
              membershipId: member.membershipId,
            })
            revision = added.revision
          }
          const model = await defaultModelOf(admin.client, projectOptions.agent)
          assert.ok(
            projectOptions.agent.kind === "claude" ||
              projectOptions.agent.kind === "codex",
          )
          const profiles = await admin.client.calls.organization.listAgentProfiles({
            ownerId: team.groupId,
          })
          const savedProfile = await admin.client.calls.organization.saveAgentProfile({
            revision: profiles.revision,
            ownerId: team.groupId,
            name: `${projectOptions.name} profile`,
            agent: projectOptions.agent.kind,
            model,
          })
          const teamAccount = await admin.client.calls.account.listModelKeys({
            groupId: team.groupId,
          })
          await admin.client.calls.account.setModelKey(
            {
              revision: teamAccount.revision,
              groupId: team.groupId,
              provider: "openai",
              apiKey: liveModelProvider.key(projectOptions.account),
            },
            { requestId: `team-key-${projectOptions.account}-${randomUUID()}` },
          )
          const channel = (
            await admin.client.calls.projects.create(
              {
                name: projectOptions.projectName,
                agent: projectOptions.agent.kind,
                model,
                coordinator: false,
              },
              { requestId: `channel-${randomUUID()}` },
            )
          ).channel
          await admin.client.calls.organization.setOwner(
            {
              channelId: channel.channelId,
              to: { kind: "group", id: team.groupId },
              profileId: savedProfile.profileId,
            },
            { requestId: `transfer-${randomUUID()}` },
          )
          return {
            rootId: root.id,
            groupId: team.groupId,
            profileId: savedProfile.profileId,
            channelId: channel.channelId,
            model,
            account: projectOptions.account,
          }
        },
        reply(person, agent, conversationId, prompt, reply) {
          return replyTurn({
            client: person.client,
            agent,
            conversationId,
            prompt,
            reply,
            abort: AbortSignal.any([
              sessionAbort.signal,
              gatewayAbort.signal,
              AbortSignal.timeout(60_000),
            ]),
          })
        },
        settle(person, conversationId, prompt) {
          return settleTurn(
            person.client,
            conversationId,
            prompt,
            AbortSignal.any([
              sessionAbort.signal,
              gatewayAbort.signal,
              AbortSignal.timeout(60_000),
            ]),
          )
        },
        async stop() {
          gatewayAbort.abort()
          activeGateways.delete(gateway)
          for (const context of [...openContexts]) {
            openContexts.delete(context)
            await context.close().catch(() => undefined)
          }
          for (const client of [...openClients]) {
            client.close()
          }
          openClients.clear()
          await stopChild(proc)
        },
      }
      pendingStoppers.delete(stopProc)
      activeGateways.add(gateway)
      return gateway
    }

    const withGateway = async <T>(
      gwOptions: StartGatewayOptions,
      run: (gateway: SimulatedGateway) => Promise<T>,
    ): Promise<T> => {
      const gateway = await startGateway(gwOptions)
      try {
        return await run(gateway)
      } finally {
        await gateway.stop()
      }
    }

    return {
      endpoint: emulatorEndpoint,
      outputs,
      databaseUrl,
      modelProvider: liveModelProvider,
      userPoolId,
      clientId,
      awsQuery: (service, params) => awsQueryAt(emulatorEndpoint, service, params),
      awsJson: (service, target, payload) =>
        awsJsonAt(emulatorEndpoint, service, target, payload),
      awsS3: (method, path, body) => awsS3At(emulatorEndpoint, method, path, body),
      setCognitoPassword: (email, password) =>
        setCognitoPasswordAt(emulatorEndpoint, userPoolId, email, password),
      startGateway,
      withGateway,
      close: cleanup,
    }
  } catch (error) {
    await cleanup()
    throw error
  }
}

export async function withAwsEmulator<T>(
  run: (session: AwsEmulatorSession) => Promise<T>,
  options: AwsEmulatorOptions = {},
): Promise<T> {
  const emulator = await openAwsEmulator(options)
  try {
    return await run(emulator)
  } finally {
    await emulator.close()
  }
}
