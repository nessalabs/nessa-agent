import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { join, resolve } from "node:path"

import { appInfoPlist, panelTargetDirectory, stageApp } from "./panel-bundle.mjs"

export const MESSAGES_BUNDLE = "Nessa Messages.app"
export const MESSAGES_EXECUTABLE = "Nessa Messages"
export const MESSAGES_BINARY = "nessa-messages"
const CRATE = "nessa-messages-helper"

export function messagesInfoPlist(nessa) {
  return appInfoPlist({
    config: {
      ...nessa,
      productName: MESSAGES_EXECUTABLE,
      identifier: `${nessa.identifier}.messages`,
    },
    executable: MESSAGES_EXECUTABLE,
    extraKeys: [
      "<key>LSUIElement</key>",
      "<true/>",
      "<key>NSAppleEventsUsageDescription</key>",
      "<string>Nessa Messages asks Messages to send a text when you press Send in Nessa.</string>",
    ].join("\n  "),
  })
}

export function assembleMessagesBundle({
  out,
  root = resolve(import.meta.dirname, "../.."),
  environment = process.env,
  run = execFileSync,
} = {}) {
  const target = environment.TAURI_ENV_TARGET_TRIPLE?.trim() || undefined
  const debug = environment.TAURI_ENV_DEBUG === "true"
  run(
    "cargo",
    [
      "build",
      "-p",
      CRATE,
      ...(debug ? [] : ["--release"]),
      ...(target ? ["--target", target] : []),
    ],
    { cwd: root, stdio: "inherit" },
  )
  const tauri = join(root, "src-tauri")
  return stageApp({
    bundle: join(out, MESSAGES_BUNDLE),
    executable: MESSAGES_EXECUTABLE,
    binary: join(
      panelTargetDirectory(environment, root),
      ...(target ? [target] : []),
      debug ? "debug" : "release",
      MESSAGES_BINARY,
    ),
    plist: messagesInfoPlist(
      JSON.parse(readFileSync(join(tauri, "tauri.conf.json"), "utf8")),
    ),
    tauri,
    entitlements: join(tauri, "Entitlements.messages.plist"),
    hardened: true,
    environment,
    run,
  })
}
