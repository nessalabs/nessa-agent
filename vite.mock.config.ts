import base from "./vite.config"
export default async (env: any) => {
  const c: any = typeof base === "function" ? await (base as any)(env) : await base
  c.base = "./"
  c.build = {
    ...c.build,
    outDir: "/tmp/mockout",
    emptyOutDir: true,
    modulePreload: false,
    cssCodeSplit: false,
    reportCompressedSize: false,
  }
  c.build.rollupOptions = {
    ...c.build.rollupOptions,
    input: { mock: "mock.html" },
    output: { inlineDynamicImports: true },
  }
  return c
}
