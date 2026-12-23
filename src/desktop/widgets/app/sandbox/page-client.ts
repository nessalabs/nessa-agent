import { build, type Plugin, type Rollup } from "vite"

export const pageClientModule = "virtual:nessa-page-client"
const resolved = `\0${pageClientModule}`

function chunkOf(output: Rollup.RollupOutput | Rollup.RollupOutput[]) {
  const [chunk, ...others] = [output].flat().flatMap((each) => each.output)
  if (chunk?.type !== "chunk" || others.length > 0)
    throw new Error("The page client must build to one script")
  return chunk
}

export function pageClient(entry: string): Plugin {
  return {
    name: "nessa-page-client",
    resolveId: (id) => (id === pageClientModule ? resolved : undefined),
    async load(id) {
      if (id !== resolved) return undefined
      const built = await build({
        configFile: false,
        envFile: false,
        publicDir: false,
        logLevel: "warn",
        build: {
          write: false,
          minify: "esbuild",
          lib: { entry, formats: ["iife"], name: "nessaPageClient" },
        },
      })
      if (!Array.isArray(built) && !("output" in built))
        throw new Error("The page client is built once, not watched")
      const chunk = chunkOf(built)
      const needsNode =
        chunk.moduleIds.some((file) => file.includes("__vite-browser-external")) ||
        /["'`]node:/u.test(chunk.code)
      if (needsNode) throw new Error("The page client must not need Node")
      for (const file of chunk.moduleIds) this.addWatchFile(file)
      return `export default ${JSON.stringify(chunk.code)}`
    },
  }
}
