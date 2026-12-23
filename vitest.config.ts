import { existsSync } from "node:fs"
import { resolve } from "node:path"
import { configDefaults, defineConfig } from "vitest/config"

import {
  linkedSourceRoot,
  sharedPackages,
  viteAliases,
} from "./scripts/nessa-ui-paths.mjs"
import { pageClient } from "./src/desktop/widgets/app/sandbox/page-client"

const designSystemLinked = existsSync(resolve("node_modules/@nessa-ui/react"))

const designSystemEditorDependencies = designSystemLinked
  ? [
      "@nessa-ui/react > @tiptap/core",
      "@nessa-ui/react > @tiptap/react",
      "@nessa-ui/react > @tiptap/pm/model",
      "@nessa-ui/react > @tiptap/pm/state",
      "@nessa-ui/react > @tiptap/pm/view",
      "@nessa-ui/react > @tiptap/extension-code-block",
      "@nessa-ui/react > @tiptap/starter-kit",
      "@nessa-ui/react > @tiptap/markdown",
      "@nessa-ui/react > @tiptap/extension-task-list",
      "@nessa-ui/react > @tiptap/extension-task-item",
      "@nessa-ui/react > @tiptap/extension-table",
      "@nessa-ui/react > @tiptap/extension-image",
      // A modal dialog's scroll lock: its CommonJS build would load a second
      // React (see `server.deps.inline` below); bundled here it shares this one.
      "@nessa-ui/react > radix-ui > @radix-ui/react-dialog > react-remove-scroll",
    ]
  : []

export default defineConfig({
  plugins: [pageClient(resolve("packages/nessa-client/src/entrances/page.ts"))],
  resolve: {
    dedupe: [...sharedPackages, "yjs"],
    // The design system's import paths, from the one table
    // (`scripts/nessa-ui-paths.mjs`) that `vite.config.ts` uses too, against
    // the source as the `node_modules` link reaches it.
    alias: viteAliases(resolve(linkedSourceRoot)),
  },
  test: {
    include: ["src/**/*.test.ts", "src/**/*.test.tsx", "packages/**/*.test.ts"],
    // This deployment runs Node's test runner with a real local Workers runtime.
    exclude: [...configDefaults.exclude, "packages/github-webhooks/**"],
    ...(process.env.VITEST_JUNIT_OUT
      ? {
          reporters: ["default", ["junit", { outputFile: process.env.VITEST_JUNIT_OUT }]],
        }
      : {}),
    environment: "node",
    globalSetup: designSystemLinked ? ["scripts/vitest-vendor-pin.mjs"] : [],
    setupFiles: [
      "src/test/match-media.ts",
      "src/test/lazy-surfaces.ts",
      "src/test/agents-described.ts",
    ],
    deps: {
      optimizer: {
        web: {
          enabled: true,
          include: designSystemEditorDependencies,
        },
      },
    },
    server: {
      deps: {
        // Radix, and the Floating UI it positions popovers with, resolve React
        // through the vendored design system's own pnpm store, so left to
        // Node's resolver a component using `Slot` loads a second React and
        // every hook in it throws on a null dispatcher. Transformed here
        // instead, they go through the dedupe above. Everything from that
        // store is inlined, rather than each package as a test meets it; a
        // CommonJS build (react-remove-scroll's, under a modal menu or
        // dialog) is required by Node regardless and still loads its own,
        // unless the optimizer above bundles it, as it does for the dialog's.
        inline: [/radix-ui/, /@floating-ui/, /nessa_ui\/node_modules\//],
      },
    },
  },
})
