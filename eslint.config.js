import js from "@eslint/js"
import reactHooks from "eslint-plugin-react-hooks"
import globals from "globals"
import tseslint from "typescript-eslint"

import { clientEntrance } from "./scripts/eslint/client-entrance.mjs"
import { clientLayers } from "./scripts/eslint/client-layers.mjs"
import { composerNotices } from "./scripts/eslint/composer-notices.mjs"
import { inheritedLookups } from "./scripts/eslint/inherited-lookups.mjs"
import { noProseComments } from "./scripts/eslint/no-prose-comments.mjs"
import { eslintFiles, publishedClientFiles } from "./scripts/source-comments.mjs"
import { oneClock } from "./scripts/eslint/one-clock.mjs"
import { oneSurface } from "./scripts/eslint/one-surface.mjs"
import { oneTitlebar } from "./scripts/eslint/one-titlebar.mjs"

const nessa = {
  rules: {
    "client-entrance": clientEntrance,
    "client-layers": clientLayers,
    "composer-notices": composerNotices,
    "inherited-lookups": inheritedLookups,
    "one-clock": oneClock,
    "one-surface": oneSurface,
    "one-titlebar": oneTitlebar,
    "no-prose-comments": noProseComments,
  },
}

const drawnByAgentMarkdown =
  "it asks no site for a picture until it is pressed (src/conversation/ui/agent-markdown.tsx)."

const markdownSeam = [
  {
    selector:
      "JSXOpeningElement[name.name='FilePreview']:not(:has(> JSXAttribute[name.name='renderers']))",
    message: `Give FilePreview the agentFileRenderers: ${drawnByAgentMarkdown}`,
  },
  {
    selector:
      "JSXOpeningElement[name.name='FileBrowser']:not(:has(> JSXAttribute[name.name='renderers']))",
    message: `Give FileBrowser renderers whose markdown draws with agentMarkdownElements: ${drawnByAgentMarkdown}`,
  },
  {
    selector:
      "JSXOpeningElement[name.name=/^(Live)?DocumentEditor$/]:not(:has(> JSXAttribute[name.name='renderImage']))",
    message: `Give a document editor renderImage={agentDocumentImage}: ${drawnByAgentMarkdown}`,
  },
]

const tauriSeam = {
  "no-restricted-imports": [
    "error",
    {
      paths: [
        {
          name: "@tauri-apps/api",
          message: "Talk to the host through src/host/window.ts.",
        },
        {
          name: "@nessa-ui/react/reply-markdown",
          importNames: ["ReplyMarkdown"],
          message: `Draw Markdown with AgentMarkdown: ${drawnByAgentMarkdown}`,
        },
        {
          name: "@nessa-ui/react/message-markdown",
          importNames: ["MessageMarkdown"],
          message: `Draw Markdown with AgentMessageMarkdown: ${drawnByAgentMarkdown}`,
        },
      ],
      patterns: [
        {
          group: ["@tauri-apps/*"],
          message: "Talk to the host through src/host/window.ts.",
        },
      ],
    },
  ],
}

const evalErasableOnly = [
  "TSEnumDeclaration",
  "TSParameterProperty",
  "TSModuleDeclaration[declare!=true]",
  "TSImportEqualsDeclaration",
  "TSExportAssignment",
].map((selector) => ({
  selector,
  message: "Eval files run under Node type stripping: use erasable TypeScript only.",
}))

export default tseslint.config(
  {
    ignores: [
      "dist",
      "src-tauri",
      ".vendor",
      "node_modules",
      "scripts",
      "packages/**/src/generated/**",
      "packages/github-webhooks/dist/**",
      "packages/github-webhooks/.wrangler/**",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  {
    files: eslintFiles,
    ignores: publishedClientFiles,
    linterOptions: { noInlineConfig: true },
    plugins: { nessa },
    rules: { "nessa/no-prose-comments": "error" },
  },
  {
    files: [
      "src/conversation/ui/access-request-card.tsx",
      "src/desktop/devices/ui/add-gateway.tsx",
      "src/desktop/split-panes/adapters/dom/drag.ts",
      "src/desktop/ui/header-picture.tsx",
    ],
    linterOptions: { noInlineConfig: false },
  },
  {
    files: ["verification/**/*.mjs"],
    languageOptions: {
      globals: { ...globals.node, ...globals.browser },
    },
    plugins: { nessa },
    rules: {
      "nessa/inherited-lookups": "error",
      "@typescript-eslint/no-unused-vars": [
        "error",
        { argsIgnorePattern: "^_", varsIgnorePattern: "^_" },
      ],
    },
  },
  {
    files: ["verification/eval/**/*.ts"],
    languageOptions: {
      globals: { ...globals.node },
    },
    plugins: { nessa },
    rules: {
      "nessa/inherited-lookups": "error",
      "nessa/one-clock": "error",
      "@typescript-eslint/no-unused-vars": [
        "error",
        { argsIgnorePattern: "^_", varsIgnorePattern: "^_" },
      ],
    },
  },
  {
    files: ["verification/eval/src/time.ts", "verification/eval/**/*.test.ts"],
    rules: {
      "nessa/one-clock": "off",
    },
  },
  {
    files: ["verification/eval/**/*.{ts,mjs}"],
    ignores: [
      "verification/eval/src/process.ts",
      "verification/eval/**/*.test.ts",
      "verification/eval/**/*.test.mjs",
    ],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          paths: ["node:child_process", "child_process"].map((name) => ({
            name,
            message: "Start processes through verification/eval/src/process.ts.",
          })),
        },
      ],
      "no-restricted-syntax": [
        "error",
        {
          selector: "ImportExpression[source.value=/^(?:node:)?child_process$/]",
          message: "Start processes through verification/eval/src/process.ts.",
        },
        ...evalErasableOnly,
      ],
    },
  },
  {
    files: ["verification/eval/src/process.ts", "verification/eval/**/*.test.ts"],
    rules: {
      "no-restricted-syntax": ["error", ...evalErasableOnly],
    },
  },
  {
    files: ["src/**/*.{ts,tsx}", "packages/**/*.{ts,tsx}"],
    languageOptions: {
      globals: { ...globals.browser },
    },
    plugins: {
      "react-hooks": reactHooks,
      nessa,
    },
    rules: {
      "react-hooks/rules-of-hooks": "error",
      "react-hooks/exhaustive-deps": "error",
      "nessa/inherited-lookups": "error",
      "nessa/one-clock": "error",
      "@typescript-eslint/no-unused-vars": [
        "error",
        { argsIgnorePattern: "^_", varsIgnorePattern: "^_" },
      ],
      "@typescript-eslint/no-non-null-assertion": "error",
      ...tauriSeam,
    },
  },
  {
    files: ["src/desktop/**/*.{ts,tsx}"],
    ignores: [
      "src/desktop/ui/cover.ts",
      "src/desktop/ui/surface-switch.ts",
      "src/**/*.{test,stories}.{ts,tsx}",
    ],
    rules: { "nessa/one-surface": "error" },
  },
  {
    files: ["src/desktop/**/*.{ts,tsx}"],
    rules: { "nessa/one-titlebar": "error" },
  },
  {
    files: [
      "src/clock/**",
      "src/conversation/adapters/browser/wall-clock.ts",
      "src/composition/**",
      "packages/*/src/composition/**",
      "src/**/*.{test,stories}.{ts,tsx}",
      "packages/**/*.test.{ts,tsx}",
      "src/**/testing.{ts,tsx}",
      "src/**/fixture/**",
      "src/**/fake-*.ts",
      "src/messages-preview.tsx",
      "src/transcript-preview.tsx",
      "src/desktop/workspace/adapters/dom/focus.ts",
      "packages/nessa-client/examples/student-workspace/app/main.tsx",
    ],
    rules: {
      "nessa/one-clock": "off",
    },
  },
  {
    files: [
      "src/desktop/adapters/use-window-tooltips.ts",
      "src/desktop/voice/adapters/webrtc-transport.ts",
      "src/desktop/voice/ui/voice-glow.tsx",
      "src/desktop/workspace/ui/transcript/tool-disclosure.ts",
      "src/desktop/workspace/ui/transcript/transcript.tsx",
    ],
    rules: {
      "nessa/one-clock": "off",
    },
  },
  {
    files: ["src/host/startup-actions.js"],
    languageOptions: {
      globals: { ...globals.browser },
    },
    rules: {
      "@typescript-eslint/no-unused-vars": "off",
    },
  },
  {
    files: ["src/host/window.ts", "src/host/ipc.ts"],
    rules: {
      "no-restricted-imports": "off",
    },
  },
  {
    files: ["src/**/*.tsx"],
    rules: { "no-restricted-syntax": ["error", ...markdownSeam] },
  },
  {
    files: [
      "src/conversation/ui/agent-markdown.tsx",
      "src/conversation/ui/agent-message-markdown.tsx",
      "src/conversation/ui/agent-file-renderers.tsx",
    ],
    rules: {
      "no-restricted-imports": [
        "error",
        { patterns: tauriSeam["no-restricted-imports"][1].patterns },
      ],
    },
  },
  {
    files: ["src/**/main.tsx"],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          ...tauriSeam["no-restricted-imports"][1],
          paths: [
            ...tauriSeam["no-restricted-imports"][1].paths,
            {
              name: "react-dom/client",
              message:
                "Draw a window through recordedWindow (src/diagnostics/recorded-window.ts), so its errors reach the log.",
            },
          ],
        },
      ],
    },
  },
  {
    files: ["src/**/*.test.ts", "packages/**/*.test.ts"],
    rules: {
      "@typescript-eslint/no-non-null-assertion": "off",
    },
  },
  {
    files: ["packages/**/*.{ts,tsx}"],
    rules: {
      "no-restricted-imports": "off",
      "react-hooks/rules-of-hooks": "off",
      "react-hooks/exhaustive-deps": "off",
    },
  },
  {
    files: ["src/desktop/ui/composer.tsx"],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          paths: [
            ...tauriSeam["no-restricted-imports"][1].paths,
            {
              name: "@nessa-ui/react/status-label",
              message:
                "The composer has no status line. Give the control it concerns a ComposerNote: its tooltip says it.",
            },
          ],
          patterns: tauriSeam["no-restricted-imports"][1].patterns,
        },
      ],
      "no-restricted-syntax": [
        "error",
        {
          selector:
            "JSXAttribute[name.name='role'][value.value=/^(status|alert|log|note)$/]",
          message:
            "The composer has no status line. Give the control it concerns a ComposerNote: its tooltip says it.",
        },
        {
          selector:
            "JSXAttribute[name.name='role'] Literal[value=/^(status|alert|log|note)$/]",
          message:
            "The composer has no status line. Give the control it concerns a ComposerNote: its tooltip says it.",
        },
        {
          selector: "JSXOpeningElement[name.name='output']",
          message:
            "The composer has no status line. Give the control it concerns a ComposerNote: its tooltip says it.",
        },
        {
          selector: "TemplateElement[value.raw=/notice/i]",
          message:
            "The composer has no notices. Give the control it concerns a ComposerNote: its tooltip says it.",
        },
        {
          selector: "JSXAttribute[name.name='aria-live']",
          message:
            "The composer has no status line. Give the control it concerns a ComposerNote: its tooltip says it.",
        },
        {
          selector: "Literal[value=/notice/i]",
          message:
            "The composer has no notices. Give the control it concerns a ComposerNote: its tooltip says it.",
        },
      ],
    },
  },
  {
    files: ["packages/nessa-client/src/**/*.{ts,tsx,mts,cts}"],
    ignores: ["**/*.test.*", "packages/nessa-client/src/generated/**"],
    linterOptions: { noInlineConfig: true },
    languageOptions: { parser: tseslint.parser },
    plugins: { nessa },
    rules: { "nessa/client-layers": "error" },
  },
  {
    files: ["**/*.{ts,tsx,mts,cts,js,mjs}"],
    plugins: { nessa },
    rules: { "nessa/client-entrance": "error" },
  },
  {
    files: [
      "packages/nessa-client/src/presentation/**/*.ts",
      "packages/nessa-client/src/protocol/**/*.ts",
    ],
    ignores: [
      "**/*.test.ts",
      "packages/nessa-client/src/protocol/validate.ts",
      "packages/nessa-client/src/protocol/product-shape.ts",
      "packages/nessa-client/src/protocol/attachment-validate.ts",
    ],
    rules: {
      "no-restricted-syntax": [
        "error",
        {
          selector:
            "CallExpression[callee.object.name='Object'][callee.property.name='keys']",
          message:
            "An answer's keys are the product schema's: let checkedAnswer check them, or fitsProductShape for a value inside one.",
        },
      ],
    },
  },
  {
    files: ["src/panel/ui/app.tsx"],
    rules: {
      "no-restricted-syntax": [
        "error",
        ...markdownSeam,
        {
          selector:
            "CallExpression[callee.property.name='useEffect'], CallExpression[callee.name='useEffect']",
          message: "app.tsx renders the panel chrome. Effects belong in a hook.",
        },
      ],
      "nessa/composer-notices": "error",
    },
  },
  {
    files: ["src/**/model/**/*.ts", "packages/**/model/**/*.ts"],
    ignores: ["**/*.test.ts"],
    rules: {
      "no-restricted-imports": [
        "error",
        {
          paths: [
            {
              name: "react",
              message: "Domain model files must be pure and cannot import React.",
            },
            {
              name: "react-dom",
              message: "Domain model files must be pure and cannot import React DOM.",
            },
            ...tauriSeam["no-restricted-imports"][1].paths,
          ],
          patterns: [
            {
              group: ["react/*", "react-dom/*"],
              message: "Domain model files must be pure and cannot import React.",
            },
            ...tauriSeam["no-restricted-imports"][1].patterns,
            {
              group: ["node:*"],
              message:
                "Domain model files must be pure and cannot import Node built-ins.",
            },
            {
              group: [
                "**/ui",
                "**/ui/*",
                "**/ui/**",
                "**/adapters",
                "**/adapters/*",
                "**/adapters/**",
              ],
              message: "Domain model files cannot depend on ui/ or adapters/.",
            },
          ],
        },
      ],
      "no-restricted-syntax": ["error", ...evalErasableOnly],
    },
  },
)
