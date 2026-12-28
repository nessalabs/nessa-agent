import { withoutComments } from "./without-comments.mjs"

const forms = [
  /\bfrom\s+["']([^"']+)["']/g,
  /(?:^|[;\s])import\s+["']([^"']+)["']/g,
  /\bimport\s*\(\s*["']([^"']+)["']/g,
  /\bvi\.(?:(?:do)?[mM]ock|importActual|importMock)\s*(?:<[^>]*>)?\s*\(\s*["']([^"']+)["']/g,
]

export function importedPaths(text) {
  const code = withoutComments(text)
  return forms.flatMap((form) => [...code.matchAll(form)].map((match) => match[1]))
}
