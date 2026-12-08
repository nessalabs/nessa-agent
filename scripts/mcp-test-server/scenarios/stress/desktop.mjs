import { PHRASES as SHARED_PHRASES, SAID as SHARED_SAID, CODE_LINES } from "./shared.mjs"

export const PHRASES = {
  webhook: "stress webhook witness",
  largePage: "stress large page publish",
  arrangeWindow: "stress arrange-window",
  showPanelTab: "stress show-panel-tab",
  openThread: "stress open-thread",
  focusPane: "stress focus-pane",
  closePane: "stress close-pane",
  panelTabs: "stress panel tabs",
  table: "stress table",
  runBlock: "stress run block",
  paste: "stress paste",
  attach: "stress attach",
  github: "stress github",
  githubRead: "stress repository read",
  githubShell: "stress shell github",
  restore: "stress restore",
  huddle: "stress huddle",
}

export const SAID = {
  webhook: "Webhook witness: ",
  control: "Controlled: ",
  panelTabs: "Panel tabs: ",
  table: "Tables: ",
  runBlock: "Runnable: ",
  paste: "Images: ",
  attach: "Attached: ",
  github: "GitHub: ",
  githubRead: "GitHub repository: ",
  githubShell: "GitHub in the shell: ",
  restored: "Restored history: ",
  huddle: "Talk board: ",
}

const STRESS = { ...SHARED_PHRASES, ...PHRASES }

const SAYS = { ...SHARED_SAID, ...SAID }

export const LARGE_PAGE_PATH = "stress-outputs/large-page.html"

export const LARGE_PAGE = `<!doctype html><title>Large</title><pre>${"0123456789abcdef\n".repeat(3_700)}</pre>`

export const TABLE_LINES = [
  "| Option | Price | Includes | Availability |",
  "| --- | --- | --- | --- |",
  "| Single ticket | $16.99 CAD | One screening, general admission (unassigned seating) | On sale since Sept 29; per-screening status unconfirmed |",
  "| Cine-Maniac Pass | $150 CAD | All Scotiabank screenings, `rush` priority, social events | |",
  "",
  "| Film | Venue | Date | Time | Runtime | Format | Language | Seats left |",
  "| --- | --- | --- | --- | ---: | --- | --- | ---: |",
  "| The Last Projectionist | Cineplex Scotiabank Theatre | Sat Oct 17 | 12:30 pm | 104 min | DCP | English | 42 |",
  "| Night Shift at the Lighthouse | CineCycle | Sat Oct 17 | 11:59 pm | 88 min | 16 mm | French, English subtitles | 9 |",
]

export const RUN_FENCES = [
  "```bash",
  "echo stress-run-$((6 * 7))",
  "```",
  "",
  "```console",
  "$ sleep 30",
  "(it waits)",
  "```",
]

export const RUN_PRINTS = "stress-run-42"

export const RUN_COMMAND = "echo stress-run-$((6 * 7))"

export const TABLE_HOLD_MS = 3000

export const MATH_LINES = [
  "Euler: $e^{i\\pi} + 1 = 0$, and $x^2$ stays in the line.",
  "",
  "$$",
  "\\int_0^1 x \\, dx = \\frac{1}{2}",
  "$$",
]

export const GITHUB_FINGERPRINTS = `node -e '${[
  'const c=require("crypto"),{execFileSync:x}=require("child_process")',
  'const p=(s)=>s?c.createHash("sha256").update(s).digest("hex").slice(0,16):"none"',
  "let g",
  'try{g=/^password=(.*)$/m.exec(x("git",["credential","fill"],{input:"protocol=https\\nhost=github.com\\n\\n",env:{...process.env,GIT_TERMINAL_PROMPT:"0",GIT_CONFIG_NOSYSTEM:"1",GIT_CONFIG_GLOBAL:"/dev/null"},stdio:["pipe","pipe","ignore"],timeout:10000}).toString())?.[1]}catch{}',
  'process.stdout.write("token="+p(process.env.GH_TOKEN)+" git="+p(g))',
].join(";")}'`

export const SHELL_REASON = "Print the GitHub sign-in fingerprints"

export function turns() {
  return {
    12: [
      {
        when: STRESS.webhook,
        steps: [{ do: "text", chunks: [SAYS.webhook, "${prompt.text}"] }, { do: "end" }],
      },
    ],
    16: [
      {
        when: STRESS.huddle,
        steps: [
          { do: "tool", tool: "talk_board", arguments: {} },
          { do: "text", chunks: [SAYS.huddle, "${prompt.text}"] },
          { do: "end" },
        ],
      },
    ],
    19: [
      {
        when: STRESS.paste,
        steps: [
          {
            do: "text",
            chunks: [SAYS.paste, "${prompt.images}", " for ", "${prompt.text}"],
          },
          { do: "end" },
        ],
      },
    ],
    20: [
      {
        when: STRESS.attach,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.attach,
              "${prompt.images}",
              " and ",
              "${prompt.files}",
              " for ",
              "${prompt.text}",
            ],
          },
          { do: "end" },
        ],
      },
    ],
    23: [
      {
        when: STRESS.runBlock,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.runBlock,
              "${prompt.text}",
              "\n\n",
              ...RUN_FENCES.map((line) => `${line}\n`),
            ],
          },
          { do: "end" },
        ],
      },
    ],
    24: [
      {
        when: STRESS.table,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.table,
              "${prompt.text}",
              "\n\n",
              ...TABLE_LINES.map((line) => `${line}\n`),
            ],
          },

          { do: "pause", ms: TABLE_HOLD_MS },
          {
            do: "text",
            continues: true,
            chunks: [
              "\n",
              ...CODE_LINES.map((line) => `${line}\n`),
              "\n",
              ...MATH_LINES.map((line) => `${line}\n`),
            ],
          },
          { do: "end" },
        ],
      },
    ],
    26: [
      {
        when: STRESS.github,
        steps: [
          {
            do: "text",
            chunks: [
              SAYS.github,
              "token=${credentials.githubToken} git=${credentials.gitPassword}",
            ],
          },
          { do: "end" },
        ],
      },
    ],
    27: [
      {
        when: STRESS.githubRead,
        steps: [
          {
            do: "tool",
            server: "nessa-github",
            tool: "read_repository",
            arguments: { owner: "nessalabs", repository: "nessa-agent" },
            save: "repository",
          },
          { do: "text", chunks: [SAYS.githubRead, "${repository.full_name}"] },
          { do: "end" },
        ],
      },
    ],
    28: [
      {
        when: STRESS.githubShell,
        steps: [
          {
            do: "tool",
            server: "nessa",
            tool: "shell",
            arguments: { command: GITHUB_FINGERPRINTS, reason: SHELL_REASON },
            save: "shell",
          },
          { do: "text", chunks: [SAYS.githubShell, "${shell.stdout}"] },
          { do: "end" },
        ],
      },
    ],
    42: [
      [STRESS.arrangeWindow, "arrange_window"],
      [STRESS.showPanelTab, "show_panel_tab"],
      [STRESS.openThread, "open_thread"],
      [STRESS.focusPane, "focus_pane"],
      [STRESS.closePane, "close_pane"],
    ].map(([when, tool]) => ({
      when,
      steps: [
        {
          do: "tool",
          server: "nessa-agents",
          tool,
          arguments: "${prompt.arguments}",
          save: "controlled",
          keepErrors: true,
        },
        { do: "text", chunks: [SAYS.control + "${controlled}"] },
        { do: "end" },
      ],
    })),
    43: [
      {
        when: STRESS.panelTabs,
        steps: [
          { do: "tool", tool: "talk_board", arguments: {} },
          { do: "tool", server: "panelpin", tool: "panel_pin", arguments: {} },
          { do: "text", chunks: [SAYS.panelTabs] },
          { do: "end" },
        ],
      },
    ],
    44: [
      {
        when: STRESS.restore,
        steps: [{ do: "text", chunks: [SAYS.restored, "${prompt.text}"] }, { do: "end" }],
      },
    ],
    58: [
      {
        when: STRESS.largePage,
        steps: [
          { do: "write", path: LARGE_PAGE_PATH, text: LARGE_PAGE },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "publish_file",
            arguments: { path: LARGE_PAGE_PATH },
            save: "page",
          },
          { do: "text", chunks: [SAYS.published, "${page.digest}"] },
          { do: "end" },
        ],
      },
    ],
  }
}
