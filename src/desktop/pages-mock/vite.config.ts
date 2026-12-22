import { resolve } from "node:path"
import { mergeConfig } from "vite"
import base from "../../../vite.config"

const unused =
  /@shikijs\/(langs|themes)\/dist\/(?!(html|css|javascript|typescript|tsx|json|markdown|pierre)[-.\w]*\.mjs)|\/(mermaid|cytoscape|katex|@mermaid-js|langium|elkjs|chevrotain[-\w]*)\/dist\//

const whole = mergeConfig(base, {
  build: {
    outDir: process.env.PAGES_MOCK_OUT ?? "/tmp/pages-mock-build",
    emptyOutDir: true,
    assetsInlineLimit: () => true,
    cssCodeSplit: false,
    modulePreload: false,
    reportCompressedSize: false,
    target: "es2022",
  },
})
whole.root = resolve(import.meta.dirname, "../../..")
whole.build.rollupOptions.input = { desktop: resolve(whole.root, "desktop.html") }
whole.build.rollupOptions.output = { inlineDynamicImports: true }

whole.plugins.push({
  name: "leave-out-unused",
  enforce: "pre",
  load(id: string) {
    const file = id.split("?")[0] ?? id
    if (!unused.test(file) || file.endsWith(".css")) return
    return { code: "export default {}", syntheticNamedExports: true, map: null }
  },
  generateBundle(
    _: unknown,
    bundle: Record<
      string,
      { type: string; modules?: Record<string, { renderedLength: number }> }
    >,
  ) {
    const sizes = new Map<string, number>()
    for (const each of Object.values(bundle))
      for (const [id, { renderedLength }] of Object.entries(each.modules ?? {})) {
        const name =
          id.split("node_modules/").at(-1)?.split("/").slice(0, 2).join("/") ?? id
        sizes.set(name, (sizes.get(name) ?? 0) + renderedLength)
      }
    console.log(
      [...sizes]
        .sort((a, b) => b[1] - a[1])
        .slice(0, 14)
        .map(([n, s]) => `${n} ${Math.round(s / 1024)}`)
        .join("\n"),
    )
  },
})

export default whole
