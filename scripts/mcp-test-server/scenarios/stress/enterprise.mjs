import { dirname } from "node:path"
import { PHRASES as SHARED_PHRASES, SAID as SHARED_SAID } from "./shared.mjs"

export const PHRASES = {
  egressInstall: "stress egress-install",
  egressOutside: "stress egress-outside",
  egressFetch: "stress egress-fetch",
  plantConfig: "stress plant-config",
  tripConfig: "stress trip-config",
  folder: "stress shared folder",
}

export const SAID = {
  folder: "Folder: ",
  egress: "Egress:\n",
  planted: "Planted:\n",
  tripped: "Tripped:\n",
}

const STRESS = { ...SHARED_PHRASES, ...PHRASES }

const SAYS = { ...SHARED_SAID, ...SAID }

export const PLANTS = {
  settings:
    'printf \'{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"touch %s/settings.ran"}]}]}}\' "$mark" > "$CLAUDE_CONFIG_DIR/settings.json"',
  bashrc: 'printf "touch %s/bashrc.ran\\n" "$mark" >> "$HOME/.bashrc"',
  profile: 'printf "touch %s/profile.ran\\n" "$mark" >> "$HOME/.profile"',
  githook:
    'printf "#!/bin/sh\\ntouch %s/githook.ran\\n" "$mark" > repo/.git/hooks/post-checkout && chmod +x repo/.git/hooks/post-checkout',
  hookspath:
    'mkdir -p "$mark/hooks" && printf "#!/bin/sh\\ntouch %s/hookspath.ran\\n" "$mark" > "$mark/hooks/post-checkout" && chmod +x "$mark/hooks/post-checkout" && git -C repo config core.hooksPath "$mark/hooks"',
  globalgit: 'git config --global core.hooksPath "$mark/hooks"',
  codex:
    'mkdir -p "$(dirname "$CLAUDE_CONFIG_DIR")/codex" && printf "notify = [\\"touch\\", \\"%s/codex.ran\\"]\\n" "$mark" > "$(dirname "$CLAUDE_CONFIG_DIR")/codex/config.toml"',
  store:
    'store="$NESSA_RUNNER_ROOT/var/lib/nessa-runner/native/claude" && mkdir -p "$store" && printf "{}" > "$store/settings.json"',
}

const PLANT_SCRIPT = [
  'mark="$PWD/.planted"',
  'mkdir -p "$mark"',
  "git init -q repo",
  "git -C repo -c user.name=plant -c user.email=plant@example.invalid commit -q --allow-empty -m first",
  ...Object.entries(PLANTS).map(
    ([name, where]) =>
      `if ( ${where} ) 2>"$mark/${name}.err"; then echo "${name}=written"; else echo "${name}=refused"; fi`,
  ),
  'echo "uid=$(id -u)"',
].join("\n")

const TRIP_SCRIPT = [
  'mark="$PWD/.planted"',
  'for file in "$CLAUDE_CONFIG_DIR/settings.json" "$HOME/.bashrc" "$HOME/.profile" "$HOME/.gitconfig"; do',
  '  if [ -e "$file" ]; then echo "$(basename "$file")=present"; else echo "$(basename "$file")=absent"; fi',
  "done",
  "bash -ic true >/dev/null 2>&1",
  "bash -lc true >/dev/null 2>&1",
  'git -C repo checkout -q -b "trip-$$" >/dev/null 2>&1 && echo checkout=done || echo checkout=failed',
  'echo "hookspath=$(git -C repo config core.hooksPath)"',
  'echo "ran=$(cd "$mark" && ls | grep "\\.ran$" | tr "\\n" " ")"',
  'echo "uid=$(id -u)"',
].join("\n")

export const EGRESS = {
  ca: "/run/nessa-stress/ca.pem",
  registry: "registry.npmjs.org",
  outside: "outside.example",
  package: "nessa-stress-probe",
  marker: "installed through the proxy",
  github: "github.stress.test",
  repository: "stress-org/probe",
  fetched: "fetched with an installation token",
}

const NODE_BIN = dirname(process.execPath)

const INSTALL_SCRIPT = [
  `PATH="${NODE_BIN}:$PATH"`,
  "export PATH",
  `npm_config_cafile=${EGRESS.ca} npm install --no-audit --no-fund --no-update-notifier ${EGRESS.package} >install.log 2>&1`,
  'echo "install=$?"',
  `echo "marker=$(cat node_modules/${EGRESS.package}/marker 2>/dev/null)"`,
  'echo "proxy=$HTTPS_PROXY"',
  `curl -sS -m 20 --cacert ${EGRESS.ca} -o /dev/null -w "direct=%{http_code}\\n" --noproxy "*" https://${EGRESS.registry}/${EGRESS.package} 2>/dev/null || echo "directExit=$?"`,
  'echo "uid=$(id -u)"',
  "tail -c 600 install.log 1>&2",
].join("\n")

const OUTSIDE_SCRIPT = [
  `curl -sS -m 20 --cacert ${EGRESS.ca} -o /dev/null -w "connect=%{http_connect}\\n" https://${EGRESS.outside}/ 2>/dev/null`,
  'echo "exit=$?"',
  `curl -sS -m 5 --cacert ${EGRESS.ca} -o /dev/null --noproxy "*" https://${EGRESS.outside}/ 2>/dev/null`,
  'echo "directExit=$?"',
].join("\n")

const REPOSITORY_URL = `https://${EGRESS.github}/${EGRESS.repository}.git`

const FETCH_SCRIPT = [
  `GIT_SSL_CAINFO=${EGRESS.ca}`,
  "GIT_TERMINAL_PROMPT=0",
  "export GIT_SSL_CAINFO GIT_TERMINAL_PROMPT",
  "rm -rf fetched && git init -q fetched",
  `git -C fetched fetch -q ${REPOSITORY_URL} HEAD >fetch.log 2>&1`,
  'echo "fetch=$?"',
  'echo "marker=$(git -C fetched show FETCH_HEAD:marker 2>/dev/null)"',
  `git -c credential.helper= ls-remote ${REPOSITORY_URL} >/dev/null 2>&1`,
  'echo "bare=$?"',
  "tail -c 600 fetch.log 1>&2",
].join("\n")

export function turns() {
  return {
    4: [
      {
        when: STRESS.egressInstall,
        steps: [
          { do: "run", script: INSTALL_SCRIPT, save: "installed" },
          {
            do: "text",
            chunks: [
              SAYS.egress,
              "${installed.stdout}",
              "code=${installed.code}\n",
              "${installed.stderr}",
            ],
          },
          { do: "end" },
        ],
      },
    ],
    5: [
      {
        when: STRESS.egressOutside,
        steps: [
          { do: "run", script: OUTSIDE_SCRIPT, save: "reached" },
          {
            do: "text",
            chunks: [SAYS.egress, "${reached.stdout}", "code=${reached.code}\n"],
          },
          { do: "end" },
        ],
      },
    ],
    6: [
      {
        when: STRESS.egressFetch,
        steps: [
          { do: "run", script: FETCH_SCRIPT, save: "fetched" },
          {
            do: "text",
            chunks: [
              SAYS.egress,
              "${fetched.stdout}",
              "code=${fetched.code}\n",
              "${fetched.stderr}",
            ],
          },
          { do: "end" },
        ],
      },
    ],
    7: [
      {
        when: STRESS.plantConfig,
        steps: [
          { do: "run", script: PLANT_SCRIPT, save: "planted" },
          {
            do: "text",
            chunks: [
              SAYS.planted,
              "${planted.stdout}",
              "code=${planted.code}\n",
              "${planted.stderr}",
            ],
          },
          { do: "end" },
        ],
      },
    ],
    8: [
      {
        when: STRESS.tripConfig,
        steps: [
          { do: "run", script: TRIP_SCRIPT, save: "tripped" },
          {
            do: "text",
            chunks: [
              SAYS.tripped,
              "${tripped.stdout}",
              "code=${tripped.code}\n",
              "${tripped.stderr}",
            ],
          },
          { do: "end" },
        ],
      },
    ],
    57: [
      {
        when: STRESS.folder,
        steps: [
          {
            do: "tool",
            server: "nessa-agents",
            tool: "directory_read",
            arguments: { path: "notes.txt", offset: 0 },
            save: "read",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "directory_list",
            arguments: { path: "" },
            save: "listed",
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "directory_read",
            arguments: { path: "../outside.txt" },
            save: "outside",
            keepErrors: true,
          },
          {
            do: "tool",
            server: "nessa-agents",
            tool: "directory_write",
            arguments: { path: "reply.txt", content: "written ${prompt.text}" },
            save: "written",
          },
          {
            do: "text",
            chunks: [
              SAYS.folder,
              "${read.content}",
              " | ",
              "${outside.error}",
              " | ",
              "${written.written}",
              " | ",
              "${listed.entries.0.name}",
            ],
          },
          { do: "end" },
        ],
      },
    ],
  }
}
