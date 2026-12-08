import { css } from "../selectors.mjs"

export const approvalDeadline = {
  page: "verification/desktop/fixtures/approval-deadline/index.html",
  session: "Armed review",

  reason:
    "No human answered in time. Continue without this tool or try another approach.",
  notice: (reason) => `Denied automatically: ${reason}`,

  waitSeconds: 10,
}

export const usageLimit = {
  page: "verification/desktop/fixtures/usage-limit/index.html",
  desktop: "#desktop",
  panel: "#panel",
  card: "[data-usage-limit]",
  detail: "[data-usage-limit-detail]",
  toggle: "Auto-continue this project's threads when limits reset",
}

export const providerSignIn = {
  page: "verification/desktop/fixtures/provider-sign-in/index.html",
  panelPage: "verification/desktop/fixtures/provider-sign-in/panel.html",
  card: ".provider-sign-in",
  button: ".provider-sign-in [data-action=sign-in]",
  retry: ".provider-sign-in button.is-quiet",
  failure: ".provider-sign-in [role=status]",
}

export const modePublication = {
  more: ["button", { name: "More options", exact: true }],
  approval: ["button", { name: /Tool approval/ }],
  autoLabel: ["button", { name: /Tool approval.*Auto/ }],
  askLabel: ["button", { name: /Tool approval.*Ask/ }],
  page: "verification/desktop/fixtures/mode-publication/index.html",
  panel: "[data-mode-panel]",
  value: "[data-mode-value]",
  auto: "[data-tray-focus=mode-auto]",
  ask: "[data-tray-focus=mode-ask]",
}

export const turnOutcomes = {
  page: "verification/desktop/fixtures/turn-outcomes/index.html",
  title: "Nessa: turn outcomes",
  desktop: "#root",
  panel: "#panel",

  terminal: "[data-turn-terminal]",

  notice: "[data-interaction-notice]",

  question: (id) => `${css.pane} [data-question="${id}"]`,
  choice: "[data-slot='questionnaire-choice']",
}
