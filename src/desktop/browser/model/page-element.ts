export interface PickedElement {
  readonly mark: string
  readonly x: number
  readonly y: number
  readonly kind: string
  readonly name: string
  readonly label: string
  readonly selector: string
  readonly width: number
  readonly height: number
  readonly styles: string
  readonly html: string
}

export interface PageComponent {
  readonly names: readonly string[]
  readonly source: string | null
}

export type ElementPassage = {
  readonly quote: string
  readonly comment: ""
  readonly kind: "element"
}

const LONGEST = {
  mark: 64,
  words: 160,
  selector: 500,
  styles: 1200,
  html: 2000,
  names: 6,
  source: 300,
  url: 1000,
} as const

const fieldsOf = (value: unknown): Readonly<Record<string, unknown>> | null =>
  value !== null && typeof value === "object"
    ? (value as Readonly<Record<string, unknown>>)
    : null

const line = (value: unknown, longest: number): string | null =>
  typeof value === "string" ? value.replace(/\s+/g, " ").trim().slice(0, longest) : null

const share = (value: unknown): number | null =>
  typeof value === "number" && Number.isFinite(value)
    ? Math.min(1, Math.max(0, value))
    : null

const size = (value: unknown): number | null =>
  typeof value === "number" && Number.isFinite(value) && value >= 0
    ? Math.round(value)
    : null

export function pickedElementOf(value: unknown): PickedElement | null {
  const fields = fieldsOf(value)
  if (!fields) return null
  const read = {
    mark: typeof fields.id === "string" ? fields.id : null,
    x: share(fields.x),
    y: share(fields.y),
    kind: line(fields.kind, LONGEST.words),
    name: line(fields.name, LONGEST.words),
    label: line(fields.label, LONGEST.words),
    selector: line(fields.selector, LONGEST.selector),
    width: size(fields.width),
    height: size(fields.height),
    styles: line(fields.styles, LONGEST.styles),
    html: line(fields.html, LONGEST.html),
  }
  if (Object.values(read).some((field) => field === null)) return null
  const picked = read as PickedElement
  return picked.mark && picked.mark.length <= LONGEST.mark && picked.label ? picked : null
}

export function pageComponentOf(value: unknown): PageComponent | null {
  const fields = fieldsOf(value)
  if (!fields || !Array.isArray(fields.names)) return null
  const names = fields.names
    .slice(0, LONGEST.names)
    .flatMap((name) => line(name, LONGEST.words) || [])
  const source = line(fields.source, LONGEST.source) || null
  return names.length || source ? { names, source } : null
}

export function elementTitle({ kind, name, label }: PickedElement): string {
  return name ? `${kind || label} “${name}”` : label
}

export function elementPassage(
  picked: PickedElement,
  component: PageComponent | null,
  url: string,
): ElementPassage {
  const names = component?.names.join(" in ") ?? ""
  const source = component?.source ?? ""
  const made = names && source ? `${names} (${source})` : names || source
  const facts = [
    elementTitle(picked),
    `Page: ${line(url, LONGEST.url)}`,
    made && `React component: ${made}`,
    `Selector: ${picked.selector}`,
    `Size: ${picked.width} × ${picked.height}`,
    picked.styles && `Styles: ${picked.styles}`,
    `HTML: ${picked.html}`,
  ]
  return { quote: facts.filter(Boolean).join("\n"), comment: "", kind: "element" }
}
