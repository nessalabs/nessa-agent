import { resolve } from "node:path"
import type { Page } from "playwright"
import type { Plugin, Rollup } from "vite"
import { repoRoot } from "../../src/capabilities.ts"

export const SOURCE_MODULES_PATH = "/__eval-source-modules.js"

const ENTRY = "\0eval-source-modules"
const built = new Map<string, Promise<string>>()

function entryPlugin(sources: readonly string[]): Plugin {
  return {
    name: "eval-source-modules",
    resolveId: (id) => (id === ENTRY ? ENTRY : null),
    load: (id) =>
      id === ENTRY
        ? sources
            .map(
              (source, index) =>
                `export * as m${index} from ${JSON.stringify(resolve(repoRoot, source))}`,
            )
            .join("\n")
        : null,
  }
}

async function bundle(sources: readonly string[]): Promise<string> {
  const { build } = await import("vite")
  const result = await build({
    configFile: false,
    root: repoRoot,
    logLevel: "silent",
    plugins: [entryPlugin(sources)],
    build: {
      write: false,
      minify: false,
      target: "esnext",
      rollupOptions: {
        input: ENTRY,
        output: { format: "es", inlineDynamicImports: true },
        preserveEntrySignatures: "strict",
      },
    },
  })
  const outputs = (Array.isArray(result) ? result : [result]) as Rollup.RollupOutput[]
  const chunk = outputs
    .flatMap((output) => output.output)
    .find((each): each is Rollup.OutputChunk => each.type === "chunk" && each.isEntry)
  if (!chunk) throw new Error(`no bundle was built for ${sources.join(", ")}`)
  return chunk.code
}

export async function routeSourceModules(
  page: Page,
  origin: string,
  sources: readonly string[],
): Promise<void> {
  const key = sources.join("\n")
  let code = built.get(key)
  if (!code) {
    code = bundle(sources)
    built.set(key, code)
  }
  const body = await code
  await page.route(`${origin}${SOURCE_MODULES_PATH}`, (route) =>
    route.fulfill({ contentType: "text/javascript", body }),
  )
}
