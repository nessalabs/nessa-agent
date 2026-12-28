import { isDeepStrictEqual } from "node:util"
import {
  closedDialog,
  keyDialog,
  OUTSIDE_PRINCIPAL,
  OUTSIDE_SCOPES,
  outsideKeysOf,
} from "../../../src/desktop/installed-apps/model/outside-keys.ts"

const SPEC = "docs/state/tla/services/desktop/workspace/OutsideAppKeys.tla"
const CONFIG = "docs/state/tla/services/desktop/workspace/OutsideAppKeys.cfg"
const NO_ACTIONS = Object.fromEntries(OUTSIDE_SCOPES.map((scope) => [scope, []]))

function requestIdForKey(madeBy, key) {
  for (const [req, ownedKey] of Object.entries(madeBy)) {
    if (ownedKey === key) return req
  }
  return "none"
}

function credentialFor(key, index) {
  return {
    id: key,
    principalId: `${OUTSIDE_PRINCIPAL}${key}:Outside app`,
    revokedAtSeconds: null,
    issuedAtSeconds: index + 1,
    grants: [{ action: "machines.read" }, { action: "agents.read" }],
  }
}

function stepWith(reducer) {
  return (prev, next, impl) => {
    if (isDeepStrictEqual(prev, next)) return { action: "noop", state: impl }

    if (prev.dialog.phase === "closed" && next.dialog.phase === "naming") {
      const opened = reducer(impl.dialog, { type: "open" })
      const named = reducer(opened, { type: "named", name: "Outside app" })
      return { action: "Open", state: { ...impl, dialog: named } }
    }

    if (prev.dialog.phase === "naming" && next.dialog.phase === "issuing") {
      const dialog = reducer(impl.dialog, { type: "make", requestId: next.dialog.req })
      return { action: `Make:${next.dialog.req}`, state: { ...impl, dialog } }
    }

    if (prev.dialog.phase !== "closed" && next.dialog.phase === "closed") {
      const dialog = reducer(impl.dialog, { type: "close" })
      return { action: "Close", state: { ...impl, dialog } }
    }

    const revokedKey = Object.keys(next.key).find(
      (k) => prev.key[k] === "active" && next.key[k] === "revoked",
    )
    if (revokedKey) {
      const credentials = impl.credentials.map((entry) =>
        entry.id === revokedKey ? { ...entry, revokedAtSeconds: 1 } : entry,
      )
      return { action: `Revoke:${revokedKey}`, state: { ...impl, credentials } }
    }

    if (next.answers.length < prev.answers.length) {
      const answer = prev.answers.find(
        (entry) => !next.answers.some((left) => isDeepStrictEqual(left, entry)),
      )
      const requestId = requestIdForKey(prev.madeBy, answer.key)
      const dialog = reducer(impl.dialog, {
        type: "issued",
        version: answer.version,
        requestId,
        ...(answer.secret ? { secret: `secret-${answer.key}` } : {}),
      })
      const shown = { ...impl.shown }
      if (
        impl.dialog.phase !== "showing" &&
        dialog.phase === "showing" &&
        dialog.secret !== undefined
      ) {
        shown[answer.key] = (shown[answer.key] ?? 0) + 1
      }
      return {
        action: `Answer:${answer.key}@v${answer.version}${answer.secret ? ":secret" : ""}`,
        state: { ...impl, dialog, shown },
      }
    }

    if (
      next.answers.length > prev.answers.length ||
      !isDeepStrictEqual(prev.key, next.key) ||
      !isDeepStrictEqual(prev.madeBy, next.madeBy)
    ) {
      const activatedKey = Object.keys(next.key).find(
        (k) => prev.key[k] === "none" && next.key[k] === "active",
      )
      const credentials = activatedKey
        ? [...impl.credentials, credentialFor(activatedKey, impl.credentials.length)]
        : impl.credentials
      return { action: "Issue", state: { ...impl, credentials } }
    }

    throw new Error(
      `Unmapped OutsideAppKeys transition: ${JSON.stringify({ prev, next })}`,
    )
  }
}

function brokenIssuedIgnoresVersion(state, event) {
  if (event.type === "issued") {
    return {
      phase: "showing",
      version: state.version,
      name: state.phase === "closed" ? "Outside app" : state.name,
      ...(event.secret === undefined ? {} : { secret: event.secret }),
    }
  }
  return keyDialog(state, event)
}

export const outsideAppKeysReplay = {
  id: "desktop-workspace-outside-app-keys",
  name: "OutsideAppKeys",
  spec: SPEC,
  config: CONFIG,
  sources: ["src/desktop/installed-apps/model/outside-keys.ts"],
  defaultSeed: 42,
  init: (tla) => ({
    dialog: closedDialog,
    shown: Object.fromEntries(Object.keys(tla.shown).map((key) => [key, 0])),
    credentials: [],
  }),
  step: stepWith(keyDialog),
  observe: (impl) => ({
    phase: impl.dialog.phase,
    version: impl.dialog.version,
    req: impl.dialog.phase === "issuing" ? impl.dialog.requestId : "none",
    shown: impl.shown,
    activeKeys: outsideKeysOf(impl.credentials, new Set(), NO_ACTIONS)
      .map((entry) => entry.credentialId)
      .sort(),
  }),
  expect: (tla) => ({
    phase: tla.dialog.phase,
    version: tla.dialog.version,
    req: tla.dialog.phase === "issuing" ? tla.dialog.req : "none",
    shown: tla.shown,
    activeKeys: Object.entries(tla.key)
      .filter(([, status]) => status === "active")
      .map(([key]) => key)
      .sort(),
  }),
  negativeControls: [
    {
      name: "issued-ignores-dialog-version",
      description:
        "Accepts any issued answer while the dialog is issuing, ignoring dialog version and requestId (breaks ShowingIsThisRequest).",
      step: stepWith(brokenIssuedIgnoresVersion),
    },
  ],
}
