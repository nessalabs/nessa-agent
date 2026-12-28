import type { MissingPart, PhoneInstall, StartsWith } from "./phones"

export type SetupPress =
  | { readonly kind: "link"; readonly says: string; readonly url: string }
  | { readonly kind: "download"; readonly says: string }
  | { readonly kind: "cancel"; readonly says: string }

export interface SetupStep {
  readonly name: string
  readonly note: string
  readonly state: "todo" | "later" | "moving" | "done"
  readonly percent?: number
  readonly press?: SetupPress
}

export interface Setup {
  readonly title: string
  readonly note: string
  readonly steps: readonly SetupStep[]
}

const megabytesNeeded = 10_000
const xcodeUrl = "https://apps.apple.com/app/xcode/id497799835"
const nodeUrl = "https://nodejs.org/en/download"

const xcodeLater: SetupStep = { name: "Xcode", note: "Next", state: "later" }
const xcodeDone: SetupStep = { name: "Xcode", note: "Ready", state: "done" }
const systemLater: SetupStep = { name: "iOS", note: "Next", state: "later" }

function systemSetup(
  install: PhoneInstall | undefined,
  freeMegabytes: number | undefined,
): Setup {
  const step = (rest: Omit<SetupStep, "name">): Setup["steps"] => [
    xcodeDone,
    { name: "iOS", ...rest },
  ]
  if (install?.failed !== undefined)
    return {
      title: "The download stopped",
      note: install.failed,
      steps: step({
        note: "Not downloaded",
        state: "todo",
        press: { kind: "download", says: "Try again" },
      }),
    }
  if (install) {
    const { percent } = install
    return {
      title: "Downloading iOS",
      note: "You can close this and keep chatting. It goes on by itself.",
      steps: step({
        note: percent === undefined ? "Starting" : `${percent}%`,
        state: "moving",
        ...(percent === undefined ? {} : { percent }),
        press: { kind: "cancel", says: "Cancel" },
      }),
    }
  }
  const short = freeMegabytes !== undefined && freeMegabytes < megabytesNeeded
  return {
    title: short ? "Not much space left" : "One thing left",
    note: short
      ? "Free some space on this Mac first, or the download may stop."
      : "Xcode is ready. It still needs the iOS that runs on the phone.",
    steps: step({
      note: short
        ? `About 10 GB, ${Math.floor(freeMegabytes / 1_000)} GB free`
        : "About 10 GB",
      state: "todo",
      press: { kind: "download", says: "Download" },
    }),
  }
}

export function setupOf(
  missing: Exclude<MissingPart, StartsWith>,
  install?: PhoneInstall,
  freeMegabytes?: number,
): Setup {
  switch (missing) {
    case "mac":
      return {
        title: "Simulators need a Mac",
        note: "Open Nessa on a Mac. Apple’s simulators run only there.",
        steps: [],
      }
    case "silicon":
      return {
        title: "This needs a Mac with Apple silicon",
        note: "Apple’s newest simulators don’t run on Intel Macs.",
        steps: [],
      }
    case "macos":
      return {
        title: "Update your Mac first",
        note: "Apple’s newest Xcode needs a newer macOS. This goes on by itself after the update.",
        steps: [
          {
            name: "macOS",
            note: "In System Settings, under General, Software Update",
            state: "todo",
          },
          xcodeLater,
          systemLater,
        ],
      }
    case "xcode":
      return {
        title: "Simulators come with Xcode",
        note: "Install it from the App Store. You can keep chatting, and this goes on by itself when it’s there.",
        steps: [
          {
            name: "Xcode",
            note: "Free, from Apple",
            state: "todo",
            press: { kind: "link", says: "Get Xcode", url: xcodeUrl },
          },
          systemLater,
        ],
      }
    case "xcode_opened":
      return {
        title: "Open Xcode once",
        note: "Agree to Apple’s terms and let it finish. It may ask for your Mac’s password.",
        steps: [
          {
            name: "Xcode",
            note: "In your Applications folder, not set up yet",
            state: "todo",
          },
          systemLater,
        ],
      }
    case "system":
      return systemSetup(install, freeMegabytes)
    case "node":
      return {
        title: "One thing left",
        note: "Nessa talks to the phone with Node.js. Restart Nessa if it isn’t noticed after you install it.",
        steps: [
          xcodeDone,
          { name: "iOS", note: "Ready", state: "done" },
          {
            name: "Node.js",
            note: "Free, from nodejs.org",
            state: "todo",
            press: { kind: "link", says: "Get Node.js", url: nodeUrl },
          },
        ],
      }
  }
}
