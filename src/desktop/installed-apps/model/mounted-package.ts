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

function isInlineMediaDataUri(rawRef: string): boolean {
  return /^data:(?:image|audio|video)\/[a-z0-9.+-]+(?:;[a-z0-9=.+-]+)*,/i.test(
    rawRef.trim(),
  )
}

function resolveMediaDataUri(
  basePath: string,
  rawRef: string,
  held: ReadonlyMap<string, Uint8Array<ArrayBuffer>>,
): string | MountedPackageOutcome {
  const ref = rawRef.trim()
  if (isInlineMediaDataUri(ref)) return ref
  const target = resolvePackageRef(basePath, ref)
  if (!target) return { kind: "refused", reason: "unresolvable_asset" }
  const ext = extensionOf(target)
  if (FONT_EXTS.has(ext)) return { kind: "refused", reason: "unsupported_font_asset" }
  const mime = Object.hasOwn(MIME_BY_EXT, ext) ? MIME_BY_EXT[ext] : undefined
  const bytes = held.get(target)
  if (!bytes || !mime) return { kind: "refused", reason: "unresolvable_asset" }
  return `data:${mime};base64,${encodeBase64(bytes)}`
}

function rewriteSrcset(
  rawSrcset: string,
  basePath: string,
  held: ReadonlyMap<string, Uint8Array<ArrayBuffer>>,
): string | MountedPackageOutcome {
  const candidates: string[] = []
  let i = 0
  const len = rawSrcset.length
  while (i < len) {
    while (i < len && (rawSrcset[i] === "," || /\s/.test(rawSrcset[i] ?? ""))) i += 1
    if (i >= len) break
    let url = ""
    const rest = rawSrcset.slice(i)
    const dataMatch = /^data:[^,\s]+,[^\s,]+/i.exec(rest)
    if (dataMatch) {
      url = dataMatch[0]
      i += url.length
    } else {
      const start = i
      while (i < len && !/[\s,]/.test(rawSrcset[i] ?? "")) i += 1
      url = rawSrcset.slice(start, i)
    }
    while (i < len && /\s/.test(rawSrcset[i] ?? "")) i += 1
    const descStart = i
    while (i < len && rawSrcset[i] !== ",") i += 1
    const desc = rawSrcset.slice(descStart, i).trim()
    if (i < len && rawSrcset[i] === ",") i += 1
    if (!url) continue
    const resolved = resolveMediaDataUri(basePath, url, held)
    if (typeof resolved !== "string") return resolved
    candidates.push(desc ? `${resolved} ${desc}` : resolved)
  }
  return candidates.join(", ")
}

function rewriteTagAttr(
  attrs: string,
  name: string,
  rewriteValue: (rawValue: string) => string | MountedPackageOutcome,
): string | MountedPackageOutcome {
  const pattern = new RegExp(
    `(^|\\s)(${name}\\s*=\\s*)(?:"([^"]*)"|'([^']*)'|([^\\s"'=<>` + "`" + `]+))`,
    "i",
  )
  const match = pattern.exec(attrs)
  if (!match) return attrs
  const rawValue = match[3] ?? match[4] ?? match[5] ?? ""
  if (!rawValue.trim()) return attrs
  const updated = rewriteValue(rawValue)
  if (typeof updated !== "string") return updated
  const quote = match[4] !== undefined ? "'" : '"'
  const start = match.index
  const end = start + match[0].length
  return `${attrs.slice(0, start)}${match[1]}${match[2]}${quote}${updated}${quote}${attrs.slice(end)}`
}

function rewriteCssAssetUrls(
  css: string,
  basePath: string,
  held: ReadonlyMap<string, Uint8Array<ArrayBuffer>>,
): string | MountedPackageOutcome {
  if (/@font-face/i.test(css) && /url\s*\(/i.test(css)) {
    return { kind: "refused", reason: "unsupported_font_asset" }
  }
  const commentPattern = /\/\*[\s\S]*?\*\//g
  const urlPattern = /url\(\s*(?:"([^"]*)"|'([^']*)'|([^)"'\s]+))\s*\)/gi
  let cursor = 0
  let out = ""
  const rewriteChunk = (chunk: string): string | MountedPackageOutcome => {
    if (/@import\b/i.test(chunk)) {
      return { kind: "refused", reason: "unresolvable_asset" }
    }
    let chunkCursor = 0
    let chunkOut = ""
    for (const match of chunk.matchAll(urlPattern)) {
      const start = match.index ?? 0
      chunkOut += chunk.slice(chunkCursor, start)
      const rawRef = (match[1] ?? match[2] ?? match[3] ?? "").trim()
      if (!rawRef || rawRef.startsWith("#") || isInlineMediaDataUri(rawRef)) {
        chunkOut += match[0]
      } else {
        const resolved = resolveMediaDataUri(basePath, rawRef, held)
        if (typeof resolved !== "string") return resolved
        chunkOut += `url("${resolved}")`
      }
      chunkCursor = start + match[0].length
    }
    chunkOut += chunk.slice(chunkCursor)
    return chunkOut
  }
  for (const match of css.matchAll(commentPattern)) {
    const start = match.index ?? 0
    if (start > cursor) {
      const updated = rewriteChunk(css.slice(cursor, start))
      if (typeof updated !== "string") return updated
      out += updated
    }
    out += match[0]
    cursor = start + match[0].length
  }
  if (cursor < css.length) {
    const updated = rewriteChunk(css.slice(cursor))
    if (typeof updated !== "string") return updated
    out += updated
  }
  return out
}

function insertBeforeDocumentEnd(html: string, snippet: string): string {
  const lower = html.toLowerCase()
  const bodyClose = lower.lastIndexOf("</body>")
  if (bodyClose >= 0) {
    return `${html.slice(0, bodyClose)}${snippet}${html.slice(bodyClose)}`
  }
  const htmlClose = lower.lastIndexOf("</html>")
  if (htmlClose >= 0) {
    return `${html.slice(0, htmlClose)}${snippet}${html.slice(htmlClose)}`
  }
  return `${html}${snippet}`
}

function rewriteOutsideRawBlocks(
  html: string,
  rewriteChunk: (chunk: string) => string | MountedPackageOutcome,
): string | MountedPackageOutcome {
  const rawBlock =
    /<!--[\s\S]*?-->|<(?:script|style)\b[^>]*>[\s\S]*?<\/(?:script|style)>/gi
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
    const mediaTagPattern = /<(img|source|audio|video)\b([^>]*?)(\/?)>/gi
    let cursor = 0
    let out = ""
    for (const match of chunk.matchAll(mediaTagPattern)) {
      const start = match.index ?? 0
      out += chunk.slice(cursor, start)
      const tag = match[1] ?? ""
      let attrs = match[2] ?? ""
      const selfClose = match[3] ?? ""
      const withSrc = rewriteTagAttr(attrs, "src", (value) =>
        resolveMediaDataUri(manifest.entrypoint, value, held),
      )
      if (typeof withSrc !== "string") return withSrc
      attrs = withSrc
      const tagLower = tag.toLowerCase()
      if (tagLower === "img" || tagLower === "source") {
        const withSrcset = rewriteTagAttr(attrs, "srcset", (value) =>
          rewriteSrcset(value, manifest.entrypoint, held),
        )
        if (typeof withSrcset !== "string") return withSrcset
        attrs = withSrcset
      }
      if (tagLower === "video") {
        const withPoster = rewriteTagAttr(attrs, "poster", (value) =>
          resolveMediaDataUri(manifest.entrypoint, value, held),
        )
        if (typeof withPoster !== "string") return withPoster
        attrs = withPoster
      }
      out += `<${tag}${attrs}${selfClose}>`
      cursor = start + match[0].length
    }
    out += chunk.slice(cursor)
    return out
  })
  if (typeof mediaRewritten !== "string") return mediaRewritten
  html = mediaRewritten

  const inlineStyleAttrRewritten = rewriteOutsideRawBlocks(html, (chunk) => {
    const styleAttrPattern = /(\sstyle\s*=\s*)(?:"([^"]*)"|'([^']*)')/gi
    let cursor = 0
    let out = ""
    for (const match of chunk.matchAll(styleAttrPattern)) {
      const start = match.index ?? 0
      out += chunk.slice(cursor, start)
      const quote = match[3] !== undefined ? "'" : '"'
      const css = match[2] ?? match[3] ?? ""
      if (!/url\s*\(/i.test(css)) {
        out += match[0]
      } else {
        const rewrittenCss = rewriteCssAssetUrls(css, manifest.entrypoint, held)
        if (typeof rewrittenCss !== "string") return rewrittenCss
        const escaped =
          quote === '"'
            ? rewrittenCss.replace(/"/g, "'")
            : rewrittenCss.replace(/'/g, '"')
        out += `${match[1]}${quote}${escaped}${quote}`
      }
      cursor = start + match[0].length
    }
    out += chunk.slice(cursor)
    return out
  })
  if (typeof inlineStyleAttrRewritten !== "string") return inlineStyleAttrRewritten
  html = inlineStyleAttrRewritten

  const styleOrScriptPattern =
    /(<!--[\s\S]*?-->|<script\b[^>]*>[\s\S]*?<\/script>)|(<style\b[^>]*>)([\s\S]*?)(<\/style>)/gi
  let styleCursor = 0
  let styleOut = ""
  for (const match of html.matchAll(styleOrScriptPattern)) {
    const start = match.index ?? 0
    styleOut += html.slice(styleCursor, start)
    if (match[1] !== undefined) {
      styleOut += match[1]
    } else {
      const rewrittenCss = rewriteCssAssetUrls(match[3] ?? "", manifest.entrypoint, held)
      if (typeof rewrittenCss !== "string") return rewrittenCss
      styleOut += `${match[2]}${escapeCloseTag(rewrittenCss, "style")}${match[4]}`
    }
    styleCursor = start + match[0].length
  }
  html = styleOut + html.slice(styleCursor)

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
      const rewrittenCss = rewriteCssAssetUrls(css, target, held)
      if (typeof rewrittenCss !== "string") return rewrittenCss
      const styleAttrs: string[] = []
      const media = readAttr(attrs, "media")
      if (media) {
        const escapedMedia = media.replace(/&/g, "&amp;").replace(/"/g, "&quot;")
        styleAttrs.push(`media="${escapedMedia}"`)
      }
      if (/(?:^|\s)disabled(?:\s*=|\s|$)/i.test(attrs)) {
        styleAttrs.push("disabled")
      }
      const openTag =
        styleAttrs.length > 0 ? `<style ${styleAttrs.join(" ")}>` : "<style>"
      const inlined = `${openTag}${escapeCloseTag(rewrittenCss, "style")}</style>`
      next = next.replace(full, () => inlined)
    }
    return next
  })
  if (typeof linkRewritten !== "string") return linkRewritten
  html = linkRewritten

  const deferredScripts: string[] = []
  const scriptOrStylePattern =
    /(<!--[\s\S]*?-->|<style\b[^>]*>[\s\S]*?<\/style>)|<script\b([^>]*)>([\s\S]*?)<\/script>/gi
  let scriptCursor = 0
  let scriptOut = ""
  for (const match of html.matchAll(scriptOrStylePattern)) {
    const start = match.index ?? 0
    scriptOut += html.slice(scriptCursor, start)
    if (match[1] !== undefined) {
      scriptOut += match[1]
    } else {
      const attrs = match[2] ?? ""
      const inner = match[3] ?? ""
      const src = readAttr(attrs, "src")
      if (!src || inner.trim() !== "") {
        scriptOut += match[0]
      } else {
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
        const inlined = `<script>${escapeCloseTag(js, "script")}</script>`
        if (deferred) {
          deferredScripts.push(inlined)
        } else {
          scriptOut += inlined
        }
      }
    }
    scriptCursor = start + match[0].length
  }
  html = scriptOut + html.slice(scriptCursor)
  if (deferredScripts.length > 0) {
    html = insertBeforeDocumentEnd(html, deferredScripts.join(""))
  }

  return { kind: "ready", html, title: manifest.appId }
}
