import { createHash, createHmac } from "node:crypto"

function sha256Hex(value: Buffer | string): string {
  return createHash("sha256").update(value).digest("hex")
}

function hmac(key: Buffer | string, value: string): Buffer {
  return createHmac("sha256", key).update(value).digest()
}

function encodeRfc3986(value: string): string {
  return encodeURIComponent(value).replace(
    /[!'()*]/g,
    (ch) => `%${ch.charCodeAt(0).toString(16).toUpperCase()}`,
  )
}

function canonicalPath(pathname: string): string {
  return pathname
    .split("/")
    .map((segment) => encodeRfc3986(decodeURIComponent(segment)))
    .join("/")
}

function canonicalQuery(searchParams: URLSearchParams): string {
  return [...searchParams.entries()]
    .map(([k, v]) => [encodeRfc3986(k), encodeRfc3986(v)] as const)
    .sort(([ak, av], [bk, bv]) =>
      ak < bk ? -1 : ak > bk ? 1 : av < bv ? -1 : av > bv ? 1 : 0,
    )
    .map(([k, v]) => `${k}=${v}`)
    .join("&")
}

function formatAmzDate(date: Date): {
  readonly amzDate: string
  readonly dateStamp: string
} {
  const iso = date
    .toISOString()
    .replace(/[-:]/g, "")
    .replace(/\.\d{3}Z$/, "Z")
  return { amzDate: iso, dateStamp: iso.slice(0, 8) }
}

function normalizeHeaderValue(value: string): string {
  return value.trim().replace(/[ \t]+/g, " ")
}

export type SignAwsRequestInput = {
  readonly method: string
  readonly url: string
  readonly region: string
  readonly service: string
  readonly accessKey: string
  readonly secretKey: string
  readonly sessionToken?: string
  readonly headers?: Readonly<Record<string, string>>
  readonly body?: Buffer | string
  readonly now: Date
}

export function signAwsRequest({
  method,
  url,
  region,
  service,
  accessKey,
  secretKey,
  sessionToken,
  headers = {},
  body = "",
  now,
}: SignAwsRequestInput): Record<string, string> {
  const parsed = new URL(url)
  const payload = typeof body === "string" ? Buffer.from(body, "utf8") : Buffer.from(body)
  const payloadHash = sha256Hex(payload)
  const { amzDate, dateStamp } = formatAmzDate(now)

  const headerMap = new Map<string, string>()
  headerMap.set("host", parsed.host)
  headerMap.set("x-amz-date", amzDate)
  headerMap.set("x-amz-content-sha256", payloadHash)
  if (sessionToken) {
    headerMap.set("x-amz-security-token", normalizeHeaderValue(sessionToken))
  }
  for (const [name, value] of Object.entries(headers)) {
    headerMap.set(name.toLowerCase(), normalizeHeaderValue(String(value)))
  }

  const sortedNames = [...headerMap.keys()].sort()
  const canonicalHeaders = sortedNames
    .map((name) => `${name}:${headerMap.get(name) ?? ""}\n`)
    .join("")
  const signedHeaders = sortedNames.join(";")
  const canonicalRequest = [
    method.toUpperCase(),
    canonicalPath(parsed.pathname || "/"),
    canonicalQuery(parsed.searchParams),
    canonicalHeaders,
    signedHeaders,
    payloadHash,
  ].join("\n")

  const scope = `${dateStamp}/${region}/${service}/aws4_request`
  const stringToSign = [
    "AWS4-HMAC-SHA256",
    amzDate,
    scope,
    sha256Hex(canonicalRequest),
  ].join("\n")

  const kDate = hmac(`AWS4${secretKey}`, dateStamp)
  const kRegion = hmac(kDate, region)
  const kService = hmac(kRegion, service)
  const kSigning = hmac(kService, "aws4_request")
  const signature = createHmac("sha256", kSigning).update(stringToSign).digest("hex")

  const out = Object.create(null) as Record<string, string>
  for (const [name, value] of headerMap.entries()) {
    if (name !== "host") {
      out[name] = value
    }
  }
  out.authorization = `AWS4-HMAC-SHA256 Credential=${accessKey}/${scope}, SignedHeaders=${signedHeaders}, Signature=${signature}`
  return out
}

export function decodeXmlEntities(text: string): string {
  return text.replace(
    /&(#x[0-9a-fA-F]+|#[0-9]+|lt|gt|quot|apos|amp);/g,
    (match, entity: string) => {
      if (entity === "lt") return "<"
      if (entity === "gt") return ">"
      if (entity === "quot") return '"'
      if (entity === "apos") return "'"
      if (entity === "amp") return "&"
      if (entity.startsWith("#x")) {
        const code = Number.parseInt(entity.slice(2), 16)
        return Number.isInteger(code) && code >= 0 && code <= 0x10ffff
          ? String.fromCodePoint(code)
          : match
      }
      if (entity.startsWith("#")) {
        const code = Number.parseInt(entity.slice(1), 10)
        return Number.isInteger(code) && code >= 0 && code <= 0x10ffff
          ? String.fromCodePoint(code)
          : match
      }
      return match
    },
  )
}

function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")
}

function rawXmlTag(xml: string, tag: string): string | undefined {
  const escaped = escapeRegExp(tag)
  const match = new RegExp(
    `<(?:[A-Za-z0-9_-]+:)?${escaped}(?:\\s[^>]*)?>([\\s\\S]*?)</(?:[A-Za-z0-9_-]+:)?${escaped}>`,
  ).exec(xml)
  return match ? match[1] : undefined
}

export function parseXmlTag(xml: string, tag: string): string | undefined {
  const raw = rawXmlTag(xml, tag)
  return raw !== undefined ? decodeXmlEntities(raw) : undefined
}

export function parseStackStatus(xml: string): string | undefined {
  return parseXmlTag(xml, "StackStatus")
}

export function parseStackOutputs(xml: string): Map<string, string> {
  const outputs = new Map<string, string>()
  const outputsBlock = rawXmlTag(xml, "Outputs")
  if (!outputsBlock) return outputs
  const memberPattern =
    /<(?:[A-Za-z0-9_-]+:)?member(?:\s[^>]*)?>([\s\S]*?)<\/(?:[A-Za-z0-9_-]+:)?member>/g
  for (const match of outputsBlock.matchAll(memberPattern)) {
    const key = parseXmlTag(match[1], "OutputKey")
    const value = parseXmlTag(match[1], "OutputValue")
    if (key !== undefined && value !== undefined) {
      if (outputs.has(key)) {
        throw new Error(`duplicate CloudFormation output key: ${key}`)
      }
      outputs.set(key, value)
    }
  }
  return outputs
}

export function extractHtmlForm(html: string): {
  readonly action: string
  readonly fields: URLSearchParams
} {
  const fields = new URLSearchParams()
  const inputPattern = /<input\b[^>]*>/gi
  for (const tag of html.match(inputPattern) ?? []) {
    const nameMatch = /\bname=(?:"([^"]+)"|'([^']+)')/i.exec(tag)
    const valueMatch = /\bvalue=(?:"([^"]*)"|'([^']*)')/i.exec(tag)
    const name = nameMatch
      ? decodeXmlEntities(nameMatch[1] ?? nameMatch[2] ?? "")
      : undefined
    const value = valueMatch
      ? decodeXmlEntities(valueMatch[1] ?? valueMatch[2] ?? "")
      : undefined
    if (name !== undefined && value !== undefined) {
      fields.set(name, value)
    }
  }
  const actionMatch = /<form\b[^>]*action=(?:"([^"]+)"|'([^']+)')/i.exec(html)
  const action = actionMatch
    ? decodeXmlEntities(actionMatch[1] ?? actionMatch[2] ?? "")
    : "/cognito-idp/login"
  return { action, fields }
}

function unwrapBase64MimeParts(text: string): string {
  if (!/Content-Transfer-Encoding:\s*base64/i.test(text)) {
    return text
  }
  return text.replace(
    /(Content-Transfer-Encoding:\s*base64\r?\n(?:[^\r\n]+\r?\n)*\r?\n)([A-Za-z0-9+/=\r\n]+)/gi,
    (_, header: string, encoded: string) =>
      `${header}${Buffer.from(encoded.replace(/\s+/g, ""), "base64").toString("utf8")}`,
  )
}

function looksLikeUserDataText(text: string): boolean {
  return (
    text.includes("#cloud-config") ||
    text.includes("#!/bin/bash") ||
    text.includes("#!/bin/sh") ||
    text.includes("#!/usr/bin/env") ||
    text.includes("Content-Type:")
  )
}

export function decodeEc2UserData(raw: string): string {
  let current = raw
  for (let round = 0; round < 2; round += 1) {
    const trimmed = current.trim()
    if (
      trimmed.startsWith("#!") ||
      trimmed.startsWith("Content-Type:") ||
      trimmed.startsWith("#cloud-config")
    ) {
      return unwrapBase64MimeParts(current)
    }
    const decoded = Buffer.from(trimmed, "base64").toString("utf8")
    if (looksLikeUserDataText(decoded)) {
      return unwrapBase64MimeParts(decoded)
    }
    if (/^[A-Za-z0-9+/=\s]+$/.test(decoded) && decoded.length > 0) {
      current = decoded
      continue
    }
    break
  }
  return unwrapBase64MimeParts(raw)
}

export function buildDatabaseUrl({
  username,
  password,
  endpoint,
  sslMode = "prefer",
}: {
  readonly username: string
  readonly password: string
  readonly endpoint: string
  readonly sslMode?: string
}): string {
  const trimmed = endpoint.trim()
  let hostPort: string
  if (trimmed.startsWith("[")) {
    hostPort = /\]:\d+$/.test(trimmed) ? trimmed : `${trimmed}:5432`
  } else {
    const colons = [...trimmed].filter((ch) => ch === ":").length
    if (colons === 0) {
      hostPort = `${trimmed}:5432`
    } else if (colons === 1) {
      hostPort = trimmed
    } else {
      hostPort = `[${trimmed}]:5432`
    }
  }
  return `postgres://${encodeURIComponent(username)}:${encodeURIComponent(password)}@${hostPort}/nessa?sslmode=${encodeURIComponent(sslMode)}`
}

export const REQUIRED_STACK_OUTPUTS = [
  "GatewayDeployment",
  "GatewayInstanceId",
  "Region",
  "UserPoolId",
  "UserPoolClientId",
  "BlobBucketName",
  "BlobPrefix",
  "CellKeyArn",
  "OrganizationKeyArn",
  "DatabaseEndpoint",
  "DatabaseSecretArn",
  "SandboxLaunchTemplateId",
  "SandboxLaunchTemplateVersion",
  "PrivateSubnetIds",
] as const

export type GatewayEnvironmentOptions = {
  readonly endpoint: string
  readonly outputs: ReadonlyMap<string, string>
  readonly databaseUrl?: string
  readonly dataDir: string
  readonly workloadDir?: string
  readonly port: number
  readonly accessKey: string
  readonly secretKey: string
  readonly sandboxImage?: string
  readonly identityProvider?: "cognito" | "oidc"
  readonly firstAdmin?: string
  readonly cellId?: string
  readonly adminRole?: string
  readonly sandboxInstanceTypes?: string
}

const LOOPBACK_HOSTS = new Set(["127.0.0.1", "localhost", "[::1]"])

export function canonicalizeLoopbackEndpoint(raw: string): string {
  const invalid = () =>
    new Error(
      `AWS_ENDPOINT_URL must be a loopback http or https origin with no path: ${JSON.stringify(raw)}`,
    )
  if (!raw) {
    throw invalid()
  }
  for (let i = 0; i < raw.length; i += 1) {
    const code = raw.charCodeAt(i)
    if (
      code <= 0x20 ||
      code === 0x23 ||
      code === 0x3f ||
      code === 0x40 ||
      code === 0x5c ||
      code === 0x7f
    ) {
      throw invalid()
    }
  }
  if (raw.replace(/\/+$/, "").endsWith(":")) {
    throw invalid()
  }
  let parsed: URL
  try {
    parsed = new URL(raw)
  } catch {
    throw invalid()
  }
  if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
    throw invalid()
  }
  if (
    parsed.username !== "" ||
    parsed.password !== "" ||
    parsed.pathname !== "/" ||
    parsed.search !== "" ||
    parsed.hash !== ""
  ) {
    throw invalid()
  }
  if (!LOOPBACK_HOSTS.has(parsed.hostname)) {
    throw invalid()
  }
  if (parsed.port === "0") {
    throw invalid()
  }
  return parsed.origin
}

export function buildGatewayEnvironment({
  endpoint,
  outputs,
  databaseUrl,
  dataDir,
  workloadDir,
  port,
  accessKey,
  secretKey,
  sandboxImage,
  identityProvider = "cognito",
  firstAdmin,
  cellId = "main",
  adminRole = "admins",
  sandboxInstanceTypes = "t4g.small",
}: GatewayEnvironmentOptions): Record<string, string> {
  const need = (key: string): string => {
    const value = outputs.get(key)
    if (!value) throw new Error(`missing CloudFormation output: ${key}`)
    return value
  }
  const canonicalEndpoint = canonicalizeLoopbackEndpoint(endpoint)
  const userPoolId = need("UserPoolId")
  const region = need("Region")
  const base: Record<string, string> = {
    NESSA_STAGE: "prod",
    NESSA_HOST: "127.0.0.1",
    NESSA_PORT: String(port),
    NESSA_DATA_DIR: dataDir,
    NESSA_IDENTITY_PROVIDER: identityProvider,
    NESSA_IDENTITY_ISSUER: `${canonicalEndpoint}/${userPoolId}`,
    NESSA_IDENTITY_CLIENT_ID: need("UserPoolClientId"),
    AWS_ENDPOINT_URL: canonicalEndpoint,
    AWS_REGION: region,
    AWS_DEFAULT_REGION: region,
    AWS_ACCESS_KEY_ID: accessKey,
    AWS_SECRET_ACCESS_KEY: secretKey,
  }
  if (identityProvider === "cognito") {
    base.NESSA_IDENTITY_USER_POOL_ID = userPoolId
    base.NESSA_IDENTITY_ADMIN_ROLE = adminRole
  } else {
    if (!firstAdmin || !firstAdmin.trim()) {
      throw new Error(
        "identityProvider=oidc requires firstAdmin for NESSA_IDENTITY_MEMBERS=roster",
      )
    }
    base.NESSA_IDENTITY_SCOPES = "openid profile email"
    base.NESSA_IDENTITY_MEMBERS = "roster"
    base.NESSA_IDENTITY_FIRST_ADMIN = firstAdmin.trim()
  }
  if (databaseUrl) {
    if (!workloadDir || !workloadDir.trim()) {
      throw new Error("databaseUrl requires workloadDir for NESSA_WORKLOAD_IDENTITY_DIR")
    }
    base.NESSA_DEPLOYMENT_ID = need("GatewayDeployment")
    base.NESSA_CELL_ID = cellId
    base.NESSA_REPLICA_SLOT = "a"
    base.NESSA_DEPLOYMENT_DATABASE_URL = databaseUrl
    base.NESSA_KMS_REGION = region
    base.NESSA_KMS_KEY_ID = need("OrganizationKeyArn")
    base.NESSA_CELL_KMS_KEY_ID = need("CellKeyArn")
    base.NESSA_WORKLOAD_IDENTITY_DIR = workloadDir.trim()
  }
  if (databaseUrl || sandboxImage) {
    base.NESSA_BLOB_REGION = region
    base.NESSA_BLOB_BUCKET = need("BlobBucketName")
    base.NESSA_BLOB_PREFIX = need("BlobPrefix")
  }
  if (sandboxImage) {
    base.NESSA_SANDBOX_PROVIDER = "ec2"
    base.NESSA_EC2_REGION = region
    base.NESSA_EC2_LAUNCH_TEMPLATE = need("SandboxLaunchTemplateId")
    base.NESSA_EC2_LAUNCH_TEMPLATE_VERSION = need("SandboxLaunchTemplateVersion")
    base.NESSA_EC2_SUBNETS = need("PrivateSubnetIds")
    base.NESSA_EC2_INSTANCE_TYPES = sandboxInstanceTypes
    base.NESSA_SANDBOX_IMAGE = sandboxImage
  }
  return base
}
