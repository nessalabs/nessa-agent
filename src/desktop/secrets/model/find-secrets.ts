export interface FoundSecret {
  readonly value: string
  readonly service: string | undefined
  readonly name: string
  readonly at: readonly (readonly [start: number, end: number])[]
}

interface Format {
  readonly service: string
  readonly name?: string
  readonly shape: string
}

const formats: readonly Format[] = [
  {
    service: "Anthropic",
    shape: "sk-ant-[a-z]+\\d{2}-[\\w-]{24,}",
  },
  {
    service: "OpenRouter",
    shape: "sk-or-v1-[0-9a-f]{48,64}",
  },
  {
    service: "OpenAI",
    shape: "sk-(?:proj|svcacct|admin|None)-[\\w-]{24,}",
  },
  {
    service: "OpenAI",
    shape: "sk-[A-Za-z0-9]{20}T3BlbkFJ[A-Za-z0-9]{20}",
  },
  { service: "ElevenLabs", shape: "sk_[0-9a-f]{48}" },
  {
    service: "Google",
    shape: "(?:AIza[\\w-]{35}|AQ\\.Ab[\\w-]{30,})",
  },
  { service: "Groq", shape: "gsk_[A-Za-z0-9]{40,}" },
  { service: "xAI", shape: "xai-[A-Za-z0-9]{60,}" },
  { service: "Hugging Face", name: "HF_TOKEN", shape: "hf_[A-Za-z0-9]{30,}" },
  { service: "Replicate", name: "REPLICATE_API_TOKEN", shape: "r8_[A-Za-z0-9]{30,}" },
  { service: "Perplexity", shape: "pplx-[A-Za-z0-9]{40,}" },
  {
    service: "fal",
    name: "FAL_KEY",
    shape: "[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}:[0-9a-f]{32}",
  },
  {
    service: "GitHub",
    name: "GITHUB_TOKEN",
    shape: "(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_\\w{70,})",
  },
  { service: "GitLab", name: "GITLAB_TOKEN", shape: "glpat-[\\w.-]{20,}" },
  {
    service: "Stripe",
    name: "STRIPE_SECRET_KEY",
    shape: "(?:sk|rk)_(?:live|test)_[A-Za-z0-9]{20,}",
  },
  { service: "Slack", name: "SLACK_TOKEN", shape: "xox[abeoprs]-[A-Za-z0-9-]{20,}" },
  {
    service: "Notion",
    name: "NOTION_TOKEN",
    shape: "(?:ntn_|secret_)[A-Za-z0-9]{40,}",
  },
  { service: "Linear", shape: "lin_api_[A-Za-z0-9]{32,}" },
  {
    service: "SendGrid",
    shape: "SG\\.[\\w-]{16,}\\.[\\w-]{32,}",
  },
  {
    service: "Resend",
    shape: "re_[A-Za-z0-9]{6,}_[A-Za-z0-9]{16,}",
  },
  { service: "npm", name: "NPM_TOKEN", shape: "npm_[A-Za-z0-9]{36}" },
  {
    service: "Supabase",
    name: "SUPABASE_ACCESS_TOKEN",
    shape: "sbp_[0-9a-f]{40}",
  },
]

const services: readonly (readonly [service: string, prefix: string, words: RegExp])[] = [
  ["Higgsfield", "HF", /\bhiggs\s?field\b/i],
  ["ElevenLabs", "ELEVENLABS", /\b(?:eleven\s?labs|xi)\b/i],
  ["OpenAI", "OPENAI", /\bopen\s?ai\b/i],
  ["Anthropic", "ANTHROPIC", /\banthropic\b/i],
  ["Mistral", "MISTRAL", /\bmistral\b/i],
  ["Cohere", "COHERE", /\bcohere\b/i],
  ["Deepgram", "DEEPGRAM", /\bdeepgram\b/i],
  ["AssemblyAI", "ASSEMBLYAI", /\bassembly\s?ai\b/i],
  ["Together", "TOGETHER", /\btogether(?:\s?ai|\.ai)?\b/i],
  ["Fireworks", "FIREWORKS", /\bfireworks\b/i],
  ["DeepSeek", "DEEPSEEK", /\bdeep\s?seek\b/i],
  ["Stability AI", "STABILITY", /\bstability(?:\s?ai)?\b/i],
  ["Runway", "RUNWAY", /\brunway(?:\s?ml)?\b/i],
  ["Luma", "LUMA", /\bluma\b/i],
  ["HeyGen", "HEYGEN", /\bhey\s?gen\b/i],
  ["Tavily", "TAVILY", /\btavily\b/i],
  ["Cloudflare", "CLOUDFLARE", /\bcloudflare\b/i],
  ["Vercel", "VERCEL", /\bvercel\b/i],
]

const boundary = (shape: string) => `(?<![\\w-])(?:${shape})(?![\\w-])`
const known = formats.map((format) => ({
  service: format.service,
  name: format.name ?? `${format.service.toUpperCase().replaceAll(" ", "_")}_API_KEY`,
  pattern: new RegExp(boundary(format.shape), "g"),
}))
const plainOpenAi = new RegExp(boundary("sk-[A-Za-z0-9]{32,64}"), "g")
const assigned =
  /(?<![\w$-])([A-Za-z][\w-]{0,63})["']?[ \t]{0,3}[=:][ \t]{0,3}(?:\r?\n[ \t]{0,3}){0,2}(?<![A-Za-z])["'`]?(?=([^\s"'`<>]{20,2048})(?![^\s"'`<>]))/g
const said =
  /\b(?:api[ _-]?key|secret|token|key)s?\b[ \t]{0,3}(?:for (?:[A-Za-z]+[ \t]?){1,3})?(?:(?:is|here)\b[ \t]{0,3})?(?:[:=]|-(?=[ \t]))?[ \t]{0,3}(?:\r?\n[ \t]{0,3}){0,2}(?<![A-Za-z])["'`]?(?=([^\s"'`<>]{20,2048})(?![^\s"'`<>]))/gi
const assignedBefore =
  /(?<![\w$-])([A-Za-z][\w-]{0,63})["']?[ \t]{0,3}[=:][ \t]{0,3}["'`]?$/

const secretWords: ReadonlySet<string> = new Set([
  "KEY",
  "TOKEN",
  "SECRET",
  "PASSWORD",
  "APIKEY",
])
const plainNames: ReadonlySet<string> = new Set([
  "KEY",
  "TOKEN",
  "SECRET",
  "PASSWORD",
  "APIKEY",
  "API_KEY",
  "ACCESS_TOKEN",
  "API_TOKEN",
  "SECRET_KEY",
])
const placeholder =
  /your|example|placeholder|redacted|changeme|xxxx|\.\.\.|:\/\/|^process\.env|^import\.meta|\$\{|^[a-z_][\w.]*\(/i

function asName(written: string): string {
  return written
    .replace(/([a-z0-9])([A-Z])/g, "$1_$2")
    .replace(/-/g, "_")
    .toUpperCase()
}

function namesASecret(name: string): boolean {
  const words = name.split("_")
  return !words.includes("PUBLIC") && secretWords.has(words[words.length - 1] ?? "")
}

const notAKey =
  /^(?:\.{1,2}\/|~\/|arn:|sha\d{1,3}[:-])|(?:^|\/)\.?[A-Za-z]?[a-z][a-z._-]+\/|\d{4}[.-]\d{2}[.-]\d{2}|\.[a-z]{2,4}$/i

const plainId = /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i
const saysKey = /(?:API_KEY|ACCESS_KEY|SECRET_KEY|SECRET|TOKEN|PASSWORD)$/

function looksRandom(value: string, name = ""): boolean {
  if (notAKey.test(value)) return false
  if (plainId.test(value) && !saysKey.test(name)) return false
  if (placeholder.test(value) || new Set(value).size < 10) return false
  if ((value.match(/\d/g)?.length ?? 0) < 3 || !/[A-Za-z]/.test(value)) return false
  const words = value.match(/[a-z]{5,}|[A-Z]{5,}/g)?.join("").length ?? 0
  return words / value.length < 0.4
}

function serviceNear(text: string, start: number) {
  const line =
    text
      .slice(Math.max(0, start - 80), start)
      .trimEnd()
      .split("\n")
      .at(-1) ?? ""
  return services.find(([, , words]) => words.test(line))
}

function serviceOfName(name: string): string | undefined {
  if (name === "HF_TOKEN") return "Hugging Face"
  const found = services.find(
    ([, prefix, words]) =>
      name.startsWith(`${prefix}_`) || words.test(name.replaceAll("_", " ")),
  )
  return found?.[0] ?? known.find((format) => format.name === name)?.service
}

export function secretName(typed: string): string {
  return typed
    .toUpperCase()
    .replace(/[^A-Z0-9_]/g, "_")
    .slice(0, 64)
}

export const isSecretName = (name: string) => /^[A-Z][A-Z0-9_]{0,63}$/.test(name)

export function nextName(name: string, taken: ReadonlySet<string>): string {
  const [, stem = name, count] = /^(.*?)(?:_(\d{1,4}))?$/.exec(name) ?? []
  for (let next = Number(count ?? 1) + 1; ; next += 1) {
    const candidate = `${stem.slice(0, 58)}_${next}`
    if (!taken.has(candidate)) return candidate
  }
}

function isQuoted(text: string, start: number, value: string): boolean {
  const quote = text[start - 1] ?? ""
  return /["'`]/.test(quote) && text[start + value.length] === quote
}

interface Hit {
  readonly start: number
  readonly value: string
  readonly service: string | undefined
  readonly name: string
}

export function findSecrets(text: string): readonly FoundSecret[] {
  const hits: Hit[] = []
  const add = (hit: Hit) => {
    const end = hit.start + hit.value.length
    const free = hits.every(
      (other) => end <= other.start || other.start + other.value.length <= hit.start,
    )
    if (free && hit.value.length <= 2048) hits.push(hit)
  }
  const named = (start: number, otherwise: string) => {
    const before = assignedBefore.exec(text.slice(Math.max(0, start - 80), start))?.[1]
    const name = before && asName(before)
    return name && namesASecret(name) && !plainNames.has(name) ? name : otherwise
  }
  for (const { service, name, pattern } of known)
    for (const match of text.matchAll(pattern))
      if (!placeholder.test(match[0]) && new Set(match[0]).size >= 8)
        add({
          start: match.index,
          value: match[0],
          service,
          name: named(match.index, name),
        })
  for (const match of text.matchAll(plainOpenAi))
    if (looksRandom(match[0])) {
      const near = serviceNear(text, match.index)
      const name = near ? `${near[1]}_API_KEY` : "API_KEY"
      add({
        start: match.index,
        value: match[0],
        service: near?.[0],
        name: named(match.index, name),
      })
    }
  for (const match of text.matchAll(assigned)) {
    const name = asName(match[1] ?? "")
    const inAddress = /[?&]/.test(text[match.index - 1] ?? "")
    const start = match.index + match[0].length
    const whole = match[2] ?? ""
    const value = isQuoted(text, start, whole)
      ? whole
      : whole
          .replace(inAddress ? /[&#].*$/ : /[,;&][A-Za-z][\w-]*[:=].*$/, "")
          .replace(/[.,:;)\]}]+$/, "")
    if (!namesASecret(name) || value.length < 20 || !looksRandom(value, name)) continue
    const near = plainNames.has(name) ? serviceNear(text, start) : undefined
    add({
      start,
      value,
      service: near?.[0] ?? serviceOfName(name),
      name: near ? `${near[1]}_API_KEY` : name === "KEY" ? "API_KEY" : name,
    })
  }
  for (const match of text.matchAll(said)) {
    const start = match.index + match[0].length
    const whole = match[1] ?? ""
    const value = isQuoted(text, start, whole)
      ? whole
      : whole.replace(/[.,:;!?)\]}]+$/, "")
    if (value.length < 20 || !looksRandom(value)) continue
    const near = serviceNear(text, start)
    add({
      start,
      value,
      service: near?.[0],
      name: near ? `${near[1]}_API_KEY` : "API_KEY",
    })
  }
  const found = new Map<string, FoundSecret>()
  const names = new Set<string>()
  for (const { start, value, service, name } of hits.sort((a, b) => a.start - b.start)) {
    const at = [start, start + value.length] as const
    const same = found.get(value)
    if (same) {
      found.set(value, { ...same, at: [...same.at, at] })
      continue
    }
    const own = names.has(name) ? nextName(name, names) : name
    names.add(own)
    found.set(value, { value, service, name: own, at: [at] })
  }
  return [...found.values()]
}
