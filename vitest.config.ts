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
      "@nessa-ui/react > radix-ui > @radix-ui/react-dialog > react-remove-scroll",
    ]
  : []

export default defineConfig({
  plugins: [pageClient(resolve("packages/nessa-client/src/entrances/page.ts"))],
  resolve: {
    dedupe: [...sharedPackages, "yjs"],
    alias: viteAliases(resolve(linkedSourceRoot)),
  },
  test: {
    include: ["src/**/*.test.ts", "src/**/*.test.tsx", "packages/**/*.test.ts"],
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
      "src/test/resize-observer.ts",
      "src/test/lazy-surfaces.ts",
      "src/test/agents-described.ts",
      "packages/nessa-client/src/protocol/product-shapes-at-once.ts",
    ],
    deps: {
      optimizer: {
        client: {
          enabled: true,
          include: designSystemEditorDependencies,
        },
      },
    },
    server: {
      deps: {
        inline: [/radix-ui/, /@floating-ui/, /nessa_ui\/node_modules\//],
      },
    },
  },
})
