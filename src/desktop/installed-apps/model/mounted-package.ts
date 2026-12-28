import { appName } from "./app-name"

export interface MountedPackageInput {
  readonly package: {
    readonly manifest: string
    readonly assets: readonly { readonly path: string; readonly bytes: string }[]
  }
  readonly review: {
    readonly pluginId: string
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

const FONT_EXTS: ReadonlySet<string> = new Set([
  ".woff",
  ".woff2",
  ".ttf",
  ".otf",
  ".eot",
])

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

const LINK_ONLY_ATTRS: ReadonlySet<string> = new Set([
  "rel",
  "href",
  "as",
  "crossorigin",
  "integrity",
  "referrerpolicy",
  "fetchpriority",
])

const EXTERNAL_SCRIPT_ATTRS = [
  "src",
  "defer",
  "async",
  "integrity",
  "crossorigin",
  "referrerpolicy",
  "fetchpriority",
] as const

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
  const hashIndex = ref.indexOf("#")
  const fragment = hashIndex >= 0 ? ref.slice(hashIndex) : ""
  const target = resolvePackageRef(basePath, ref)
  if (!target) return { kind: "refused", reason: "unresolvable_asset" }
  const ext = extensionOf(target)
  if (FONT_EXTS.has(ext)) return { kind: "refused", reason: "unsupported_font_asset" }
  const mime = Object.hasOwn(MIME_BY_EXT, ext) ? MIME_BY_EXT[ext] : undefined
  const bytes = held.get(target)
  if (!bytes || !mime) return { kind: "refused", reason: "unresolvable_asset" }
  return `data:${mime};base64,${encodeBase64(bytes)}${fragment}`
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
    let url: string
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

function rewriteContainer(
  root: Document | DocumentFragment,
  doc: Document,
  entrypoint: string,
  held: ReadonlyMap<string, Uint8Array<ArrayBuffer>>,
  deferredScripts?: HTMLScriptElement[],
): MountedPackageOutcome | null {
  for (const el of root.querySelectorAll("img, source, audio, video")) {
    const src = el.getAttribute("src")
    if (src && src.trim()) {
      const resolved = resolveMediaDataUri(entrypoint, src, held)
      if (typeof resolved !== "string") return resolved
      el.setAttribute("src", resolved)
    }
    const tag = el.tagName.toLowerCase()
    if (tag === "img" || tag === "source") {
      const srcset = el.getAttribute("srcset")
      if (srcset && srcset.trim()) {
        const resolved = rewriteSrcset(srcset, entrypoint, held)
        if (typeof resolved !== "string") return resolved
        el.setAttribute("srcset", resolved)
      }
    }
    if (tag === "video") {
      const poster = el.getAttribute("poster")
      if (poster && poster.trim()) {
        const resolved = resolveMediaDataUri(entrypoint, poster, held)
        if (typeof resolved !== "string") return resolved
        el.setAttribute("poster", resolved)
      }
    }
  }

  for (const el of root.querySelectorAll("[style]")) {
    const css = el.getAttribute("style") ?? ""
    if (!/url\s*\(/i.test(css)) continue
    const rewrittenCss = rewriteCssAssetUrls(css, entrypoint, held)
    if (typeof rewrittenCss !== "string") return rewrittenCss
    el.setAttribute("style", rewrittenCss)
  }

  for (const el of root.querySelectorAll("style")) {
    const rewrittenCss = rewriteCssAssetUrls(el.textContent ?? "", entrypoint, held)
    if (typeof rewrittenCss !== "string") return rewrittenCss
    el.textContent = escapeCloseTag(rewrittenCss, "style")
  }

  for (const el of [...root.querySelectorAll("link[rel]")]) {
    const relTokens = (el.getAttribute("rel") ?? "")
      .toLowerCase()
      .split(/\s+/)
      .filter(Boolean)
    const href = el.getAttribute("href")
    if (!href || !href.trim()) continue
    if (relTokens.includes("stylesheet")) {
      if (el.hasAttribute("disabled") || relTokens.includes("alternate")) {
        return { kind: "refused", reason: "unresolvable_asset" }
      }
      const target = resolvePackageRef(entrypoint, href)
      if (!target) return { kind: "refused", reason: "unresolvable_asset" }
      const bytes = held.get(target)
      if (!bytes) return { kind: "refused", reason: "unresolvable_asset" }
      const css = decodeUtf8(bytes)
      if (css === null) return { kind: "refused", reason: "invalid_manifest" }
      const rewrittenCss = rewriteCssAssetUrls(css, target, held)
      if (typeof rewrittenCss !== "string") return rewrittenCss
      const styleEl = doc.createElement("style")
      for (const attr of [...el.attributes]) {
        if (!LINK_ONLY_ATTRS.has(attr.name.toLowerCase())) {
          styleEl.setAttribute(attr.name, attr.value)
        }
      }
      styleEl.textContent = escapeCloseTag(rewrittenCss, "style")
      el.replaceWith(styleEl)
    } else if (relTokens.includes("icon") || relTokens.includes("apple-touch-icon")) {
      const resolved = resolveMediaDataUri(entrypoint, href, held)
      if (typeof resolved !== "string") return resolved
      el.setAttribute("href", resolved)
    }
  }

  for (const el of [...root.querySelectorAll("script")]) {
    const type = el.getAttribute("type")?.trim().toLowerCase()
    const src = el.getAttribute("src")
    if (type === "importmap") {
      return { kind: "refused", reason: "unsupported_module_script" }
    }
    if (!src || !src.trim()) {
      if (
        type === "module" &&
        /\b(?:import|export)\b[^;]*?\bfrom\s*["']|\bimport\s*["'(]/.test(
          el.textContent ?? "",
        )
      ) {
        return { kind: "refused", reason: "unsupported_module_script" }
      }
      continue
    }
    if (type === "module") {
      return { kind: "refused", reason: "unsupported_module_script" }
    }
    const target = resolvePackageRef(entrypoint, src)
    if (!target) return { kind: "refused", reason: "unresolvable_asset" }
    const bytes = held.get(target)
    if (!bytes) return { kind: "refused", reason: "unresolvable_asset" }
    const js = decodeUtf8(bytes)
    if (js === null) return { kind: "refused", reason: "invalid_manifest" }
    const deferred = el.hasAttribute("defer")
    for (const attr of EXTERNAL_SCRIPT_ATTRS) el.removeAttribute(attr)
    el.textContent = escapeCloseTag(js, "script")
    if (deferred && deferredScripts) {
      el.remove()
      deferredScripts.push(el as HTMLScriptElement)
    }
  }

  for (const tpl of root.querySelectorAll("template")) {
    const err = rewriteContainer(
      (tpl as HTMLTemplateElement).content,
      doc,
      entrypoint,
      held,
    )
    if (err) return err
  }

  return null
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
  if (!manifest || manifest.appId !== checked.review.pluginId) {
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

  const html = decodeUtf8(entryBytes)
  if (html === null) {
    return { kind: "refused", reason: "invalid_manifest" }
  }

  const doc = new DOMParser().parseFromString(html, "text/html")
  const deferredScripts: HTMLScriptElement[] = []
  const error = rewriteContainer(doc, doc, manifest.entrypoint, held, deferredScripts)
  if (error) return error
  for (const script of deferredScripts) {
    doc.body.append(script)
  }

  const doctype = doc.doctype ? `<!DOCTYPE ${doc.doctype.name}>` : ""
  return {
    kind: "ready",
    html: `${doctype}${doc.documentElement.outerHTML}`,
    title: appName(manifest.appId),
  }
}
