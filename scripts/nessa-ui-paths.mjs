export const nessaUiPaths = [
  {
    specifier: "@nessa-ui/react/app-shell",
    directory: "composites/app-shell",
    whole: true,
  },
  {
    specifier: "@nessa-ui/react/file-browser",
    directory: "composites/file-browser",
    whole: true,
  },
  {
    specifier: "@nessa-ui/react/change-review",
    directory: "composites/change-review",
    whole: true,
  },
  { specifier: "@nessa-ui/react/app.css", directory: "app.css", whole: true },
  {
    specifier: "@nessa-ui/react/document-editor.css",
    directory: "document-editor.css",
    whole: true,
  },
  { specifier: "@nessa-ui/react/styles.css", directory: "styles.css", whole: true },
  { specifier: "@nessa-ui/react/theme.css", directory: "theme.css", whole: true },
  { specifier: "@nessa-ui/react/lib/", directory: "lib/" },
  { specifier: "@nessa-ui/react/", directory: "components/" },
  { specifier: "@/components/", directory: "components/" },
  { specifier: "@/lib/", directory: "lib/" },
  { specifier: "@/provider/", directory: "provider/" },
  { specifier: "@/composites/", directory: "composites/" },
]

export const sharedPackages = ["react", "react-dom"]

const sharedTypes = Object.fromEntries(
  sharedPackages.flatMap((name) => [
    [name, [`./node_modules/@types/${name}`]],
    [`${name}/*`, [`./node_modules/@types/${name}/*`]],
  ]),
)

export const linkedSourceRoot = "./node_modules/@nessa-ui/react/src"

const mostSpecificFirst = (paths) =>
  [...paths].sort(
    (a, b) =>
      Number(Boolean(b.whole)) - Number(Boolean(a.whole)) ||
      b.specifier.length - a.specifier.length,
  )

const escapeRegExp = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

export function viteAliases(sourceRoot, paths = nessaUiPaths) {
  return mostSpecificFirst(paths).map(({ specifier, directory, whole }) => ({
    find: new RegExp(`^${escapeRegExp(specifier)}${whole ? "$" : ""}`),
    replacement: `${sourceRoot}/${directory}`.replaceAll("$", "$$$$"),
  }))
}

export function tsconfigPaths(paths = nessaUiPaths) {
  const table = Object.fromEntries(
    mostSpecificFirst(paths).map(({ specifier, directory, whole }) =>
      whole
        ? [specifier, [`${linkedSourceRoot}/${directory}`]]
        : [`${specifier}*`, [`${linkedSourceRoot}/${directory}*`]],
    ),
  )
  return { ...table, ...sharedTypes }
}

const regenerate =
  "run `pnpm ui:paths`, which writes them from scripts/nessa-ui-paths.mjs"

export function tsconfigPathViolations(actual, paths = nessaUiPaths) {
  const expected = tsconfigPaths(paths)
  const given = actual ?? {}
  const violations = []
  for (const [key, targets] of Object.entries(expected)) {
    const want = JSON.stringify(targets)
    if (!Object.hasOwn(given, key)) {
      violations.push(
        `tsconfig.json paths has no "${key}" (wants ${want}); ${regenerate}`,
      )
    } else if (JSON.stringify(given[key]) !== want) {
      violations.push(
        `tsconfig.json paths maps "${key}" to ${JSON.stringify(given[key])}, not ${want}; ${regenerate}`,
      )
    }
  }
  for (const key of Object.keys(given)) {
    if (!Object.hasOwn(expected, key))
      violations.push(
        `tsconfig.json paths has "${key}", which scripts/nessa-ui-paths.mjs does not write — it owns paths whole; add the entry there, or run \`pnpm ui:paths\` to drop it`,
      )
  }
  return violations
}

const isObject = (value) =>
  value !== null && typeof value === "object" && !Array.isArray(value)

const plainJson =
  "scripts/nessa-ui-paths.mjs reads and writes it with JSON, so keep it a JSON object free of comments and trailing commas"

function readTsconfig(text) {
  const bom = text.startsWith("\uFEFF") ? "\uFEFF" : ""
  let tsconfig
  try {
    tsconfig = JSON.parse(text.slice(bom.length))
  } catch (error) {
    const why = error.message.replace(/\s+/g, " ")
    return { problem: `tsconfig.json is not plain JSON (${why}); ${plainJson}` }
  }
  if (!isObject(tsconfig))
    return { problem: `tsconfig.json is not a JSON object; ${plainJson}` }
  if (Object.hasOwn(tsconfig, "compilerOptions") && !isObject(tsconfig.compilerOptions))
    return { problem: `tsconfig.json's compilerOptions is not an object; ${plainJson}` }
  return { tsconfig, bom }
}

export function tsconfigTextViolations(text, paths = nessaUiPaths) {
  const read = readTsconfig(text)
  if ("problem" in read) return [read.problem]
  const { tsconfig } = read
  const options = isObject(tsconfig.compilerOptions) ? tsconfig.compilerOptions : {}
  const moved = []
  if (Object.hasOwn(tsconfig, "extends"))
    moved.push(
      "tsconfig.json has `extends`, which can bring in a baseUrl or paths that scripts/nessa-ui-paths.mjs does not write; the paths it writes are relative to tsconfig.json alone",
    )
  if (Object.hasOwn(options, "baseUrl"))
    moved.push(
      "tsconfig.json has `baseUrl`, which re-roots every path scripts/nessa-ui-paths.mjs writes; they are relative to tsconfig.json",
    )
  return [...moved, ...tsconfigPathViolations(options.paths, paths)]
}

export function withTsconfigPaths(text, paths = nessaUiPaths) {
  const read = readTsconfig(text)
  if ("problem" in read) throw new Error(read.problem)
  const { tsconfig, bom } = read
  tsconfig.compilerOptions = { ...tsconfig.compilerOptions, paths: tsconfigPaths(paths) }
  const eol = text.includes("\r\n") ? "\r\n" : "\n"
  return bom + `${JSON.stringify(tsconfig, null, 2)}\n`.replaceAll("\n", eol)
}

function failure(error) {
  let phrase
  try {
    phrase = String(error?.code ?? error?.message ?? error)
  } catch {
    phrase = "an error with no description"
  }
  return phrase.replace(/\s+/g, " ")
}

export function writeTsconfigPaths(file, { read, write }, paths = nessaUiPaths) {
  let bytes
  try {
    bytes = read(file)
  } catch (error) {
    return { refused: `${file} cannot be read (${failure(error)})` }
  }
  let before
  try {
    before = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes)
  } catch {
    return { refused: `${file} is not UTF-8 text; it is left as it was` }
  }
  let after
  try {
    after = withTsconfigPaths(before, paths)
  } catch (error) {
    return { refused: `${file}: ${error.message}` }
  }
  if (after === before) return { written: false }
  try {
    write(file, after)
  } catch (error) {
    return {
      refused: `${file} cannot be written (${failure(error)}); if that happened partway through, it may be partly written — look at its diff before restoring it from git, which also drops uncommitted edits`,
    }
  }
  return { written: true }
}
