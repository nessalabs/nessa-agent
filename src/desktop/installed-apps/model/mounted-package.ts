export interface MountedPackageInput {
  readonly package: {
    readonly manifest: string
    readonly assets: readonly { readonly path: string; readonly bytes: string }[]
  }
  readonly review: {
    readonly appId: string
    readonly digest: string
    readonly server?: unknown
  }
}

export type MountedPackageOutcome =
  | { readonly kind: "ready"; readonly html: string; readonly title: string }
  | {
      readonly kind: "refused"
      readonly reason:
        | "dynamic_standalone_only"
        | "digest_mismatch"
        | "invalid_manifest"
        | "missing_entrypoint"
        | "unresolvable_asset"
        | "unsupported_module_script"
        | "unsupported_font_asset"
    }

interface ManifestAssetEntry {
  readonly path: string
  readonly sha256: string
  readonly sizeBytes: number
}

interface ParsedManifest {
  readonly appId: string
  readonly entrypoint: string
  readonly assets: readonly ManifestAssetEntry[]
}

const MIME_BY_EXT: Readonly<Record<string, string>> = {
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".gif": "image/gif",
  ".webp": "image/webp",
  ".svg": "image/svg+xml",
  ".ico": "image/x-icon",
  ".mp3": "audio/mpeg",
  ".wav": "audio/wav",
  ".ogg": "audio/ogg",
  ".mp4": "video/mp4",
  ".webm": "video/webm",
}

const FONT_EXTS = new Set([".woff", ".woff2", ".ttf", ".otf", ".eot"])

function decodeBase64(encoded: string): Uint8Array<ArrayBuffer> {
  const binary = atob(encoded)
  const out = new Uint8Array(binary.length)
  for (let i = 0; i < binary.length; i++) out[i] = binary.charCodeAt(i)
  return out
}

function encodeBase64(bytes: Uint8Array): string {
  let binary = ""
  for (let i = 0; i < bytes.length; i++) binary += String.fromCharCode(bytes[i] ?? 0)
  return btoa(binary)
}

async function sha256Hex(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", bytes)
  return [...new Uint8Array(digest)]
    .map((byte) => byte.toString(16).padStart(2, "0"))
    .join("")
}

function decodeUtf8(bytes: Uint8Array): string | null {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes)
  } catch {
    return null
  }
}

function parsePackageManifest(raw: Uint8Array): ParsedManifest | null {
  const text = decodeUtf8(raw)
  if (text === null) return null
  try {
    const parsed = JSON.parse(text) as {
      appId?: unknown
      entrypoint?: unknown
      assets?: unknown
    }
    if (
      typeof parsed.appId !== "string" ||
      typeof parsed.entrypoint !== "string" ||
      !Array.isArray(parsed.assets)
    )
      return null
    const assets: ManifestAssetEntry[] = []
    for (const entry of parsed.assets) {
      if (
        !entry ||
        typeof entry !== "object" ||
        typeof (entry as { path?: unknown }).path !== "string" ||
        typeof (entry as { sha256?: unknown }).sha256 !== "string" ||
        typeof (entry as { sizeBytes?: unknown }).sizeBytes !== "number"
      )
        return null
      const item = entry as ManifestAssetEntry
      assets.push({
        path: item.path,
        sha256: item.sha256,
        sizeBytes: item.sizeBytes,
      })
    }
    return { appId: parsed.appId, entrypoint: parsed.entrypoint, assets }
  } catch {
    return null
  }
}

function resolvePackageRef(basePath: string, rawRef: string): string | null {
  const ref = rawRef.trim()
  if (!ref || ref.startsWith("#")) return null
  if (/^(?:[a-z][a-z0-9+.-]*:|\/\/)/i.test(ref)) return null
  const clean = ref.split(/[?#]/)[0] ?? ""
  if (!clean) return null
  const fromRoot = clean.startsWith("/")
  const baseParts = fromRoot ? [] : basePath.split("/").slice(0, -1)
  const parts = [...baseParts, ...clean.split("/")]
  const resolved: string[] = []
  for (const segment of parts) {
    if (!segment || segment === ".") continue
    if (segment === "..") {
      if (resolved.length === 0) return null
      resolved.pop()
    } else {
      resolved.push(segment)
    }
  }
  return resolved.length > 0 ? resolved.join("/") : null
}

function extensionOf(path: string): string {
  const dot = path.lastIndexOf(".")
  return dot >= 0 ? path.slice(dot).toLowerCase() : ""
}

function escapeCloseTag(content: string, tag: "style" | "script"): string {
  const pattern = tag === "style" ? /<\/style/gi : /<\/script/gi
  return content.replace(pattern, `<\\/${tag}`)
}

function readAttr(attrs: string, name: string): string | undefined {
  const pattern = new RegExp(
    `(?:^|\\s)${name}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s"'=<>` + "`" + `]+))`,
    "i",
  )
  const match = pattern.exec(attrs)
  return match?.[1] ?? match?.[2] ?? match?.[3]
}

function rewriteOutsideRawBlocks(
  html: string,
  rewriteChunk: (chunk: string) => string | MountedPackageOutcome,
): string | MountedPackageOutcome {
  const rawBlock = /<(?:script|style)\b[^>]*>[\s\S]*?<\/(?:script|style)>/gi
  let cursor = 0
  let out = ""
  for (const match of html.matchAll(rawBlock)) {
    const start = match.index ?? 0
    if (start > cursor) {
      const updated = rewriteChunk(html.slice(cursor, start))
      if (typeof updated !== "string") return updated
      out += updated
    }
    out += match[0]
    cursor = start + match[0].length
  }
  if (cursor < html.length) {
    const updated = rewriteChunk(html.slice(cursor))
    if (typeof updated !== "string") return updated
    out += updated
  }
  return out
}

export async function prepareMountedPackage(
  checked: MountedPackageInput,
): Promise<MountedPackageOutcome> {
  if (checked.review.server !== undefined) {
    return { kind: "refused", reason: "dynamic_standalone_only" }
  }

  let manifestBytes: Uint8Array<ArrayBuffer>
  try {
    manifestBytes = decodeBase64(checked.package.manifest)
  } catch {
    return { kind: "refused", reason: "invalid_manifest" }
  }

  const manifestDigest = await sha256Hex(manifestBytes)
  if (manifestDigest !== checked.review.digest) {
    return { kind: "refused", reason: "digest_mismatch" }
  }

  const manifest = parsePackageManifest(manifestBytes)
  if (!manifest || manifest.appId !== checked.review.appId) {
    return { kind: "refused", reason: "invalid_manifest" }
  }

  const held = new Map<string, Uint8Array<ArrayBuffer>>()
  for (const asset of checked.package.assets) {
    if (held.has(asset.path)) {
      return { kind: "refused", reason: "digest_mismatch" }
    }
    try {
      held.set(asset.path, decodeBase64(asset.bytes))
    } catch {
      return { kind: "refused", reason: "digest_mismatch" }
    }
  }

  if (held.size !== manifest.assets.length) {
    return { kind: "refused", reason: "digest_mismatch" }
  }

  const verifiedPaths = new Set<string>()
  for (const declared of manifest.assets) {
    if (verifiedPaths.has(declared.path)) {
      return { kind: "refused", reason: "digest_mismatch" }
    }
    verifiedPaths.add(declared.path)
    const bytes = held.get(declared.path)
    if (!bytes || bytes.byteLength !== declared.sizeBytes) {
      return { kind: "refused", reason: "digest_mismatch" }
    }
    const actual = await sha256Hex(bytes)
    if (actual !== declared.sha256) {
      return { kind: "refused", reason: "digest_mismatch" }
    }
  }

  const entryBytes = held.get(manifest.entrypoint)
  if (!entryBytes) {
    return { kind: "refused", reason: "missing_entrypoint" }
  }

  let html = decodeUtf8(entryBytes)
  if (html === null) {
    return { kind: "refused", reason: "invalid_manifest" }
  }

  const mediaRewritten = rewriteOutsideRawBlocks(html, (chunk) => {
    let next = chunk
    const mediaPattern =
      /(<(?:img|source|audio|video)\b[^>]*\ssrc\s*=\s*(?:"([^"]*)"|'([^']*)'))/gi
    for (const match of [...next.matchAll(mediaPattern)]) {
      const full = match[0]
      const src = match[2] ?? match[3]
      if (!src) continue
      const target = resolvePackageRef(manifest.entrypoint, src)
      if (!target) return { kind: "refused", reason: "unresolvable_asset" }
      const ext = extensionOf(target)
      if (FONT_EXTS.has(ext)) return { kind: "refused", reason: "unsupported_font_asset" }
      const mime = Object.hasOwn(MIME_BY_EXT, ext) ? MIME_BY_EXT[ext] : undefined
      const bytes = held.get(target)
      if (!bytes || !mime) return { kind: "refused", reason: "unresolvable_asset" }
      const dataUri = `data:${mime};base64,${encodeBase64(bytes)}`
      const quote = match[2] !== undefined ? '"' : "'"
      const replaced = full.replace(
        /\ssrc\s*=\s*(?:"[^"]*"|'[^']*')/i,
        () => ` src=${quote}${dataUri}${quote}`,
      )
      next = next.replace(full, () => replaced)
    }
    return next
  })
  if (typeof mediaRewritten !== "string") return mediaRewritten
  html = mediaRewritten

  const linkRewritten = rewriteOutsideRawBlocks(html, (chunk) => {
    let next = chunk
    const linkPattern = /<link\b([^>]*?)\/?>/gi
    for (const match of [...next.matchAll(linkPattern)]) {
      const full = match[0]
      const attrs = match[1] ?? ""
      const rel = readAttr(attrs, "rel")?.toLowerCase()
      const href = readAttr(attrs, "href")
      if (rel !== "stylesheet" || !href) continue
      const target = resolvePackageRef(manifest.entrypoint, href)
      if (!target) return { kind: "refused", reason: "unresolvable_asset" }
      const bytes = held.get(target)
      if (!bytes) return { kind: "refused", reason: "unresolvable_asset" }
      const css = decodeUtf8(bytes)
      if (css === null) return { kind: "refused", reason: "invalid_manifest" }
      if (/@font-face/i.test(css) && /url\s*\(/i.test(css)) {
        return { kind: "refused", reason: "unsupported_font_asset" }
      }
      const inlined = `<style>${escapeCloseTag(css, "style")}</style>`
      next = next.replace(full, () => inlined)
    }
    return next
  })
  if (typeof linkRewritten !== "string") return linkRewritten
  html = linkRewritten

  const scriptPattern = /<script\b([^>]*)>\s*<\/script>/gi
  for (const match of [...html.matchAll(scriptPattern)]) {
    const full = match[0]
    const attrs = match[1] ?? ""
    const src = readAttr(attrs, "src")
    if (!src) continue
    const target = resolvePackageRef(manifest.entrypoint, src)
    if (!target) return { kind: "refused", reason: "unresolvable_asset" }
    const type = readAttr(attrs, "type")?.toLowerCase()
    if (type === "module") {
      return { kind: "refused", reason: "unsupported_module_script" }
    }
    const bytes = held.get(target)
    if (!bytes) return { kind: "refused", reason: "unresolvable_asset" }
    const js = decodeUtf8(bytes)
    if (js === null) return { kind: "refused", reason: "invalid_manifest" }
    const deferred = /(?:^|\s)defer(?:\s*=|\s|$)/i.test(attrs)
    const body = escapeCloseTag(js, "script")
    const inlined = deferred
      ? `<script>document.addEventListener("DOMContentLoaded",function(){${body}});</script>`
      : `<script>${body}</script>`
    html = html.replace(full, () => inlined)
  }

  return { kind: "ready", html, title: manifest.appId }
}
