import assert from "node:assert/strict"
import { readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { basename, join } from "node:path"
import type { Page } from "playwright"
import type { CheckContext } from "../src/api.ts"
import { waitFor } from "../src/index.ts"
import { openSettingsTab } from "../src/window-settings.ts"
import { pretendAccountCloud } from "./pretend-account-cloud.ts"
import { walkThroughSignIn } from "./sign-in-answer.ts"

const PASSPHRASE = "eval account key window passphrase"
const DATABASE = "account-key.db"
const STEP_MS = 20_000
export const keyRow = '[data-setting="who-can-unlock"]'

export async function rowSays(page: Page, words: string, abort: AbortSignal) {
  await waitFor(
    () => page.locator(keyRow).innerText(),
    (text) => text.includes(words),
    AbortSignal.any([abort, AbortSignal.timeout(STEP_MS)]),
    `the row says ${words}`,
  )
}

export const press = (page: Page, name: string) =>
  page.getByRole("button", { name, exact: true }).click({ timeout: STEP_MS })

type Context = Pick<CheckContext, "world" | "people" | "abort">

export async function withAccountKey(
  { world, people, abort }: Context,
  check: (account: Awaited<ReturnType<typeof signedIn>>) => Promise<void>,
  { offersHelp = false, makesKey = true } = {},
) {
  const cloud = await pretendAccountCloud(world.server.directory)
  if (offersHelp) cloud.keys.offersHelp()
  try {
    await check(await signedIn({ world, people, abort }, cloud, makesKey))
  } finally {
    await cloud.close()
  }
}

async function signedIn(
  { world, people, abort }: Context,
  { config, devices, keys, copies }: Awaited<ReturnType<typeof pretendAccountCloud>>,
  makesKey: boolean,
) {
  const restarted = async () => {
    await world.server.restart({ env: { NESSA_CLOUD_APP: config } })
    return people.owner.app()
  }
  const files = (isOne: (path: string) => boolean) =>
    readdirSync(world.server.directory, { recursive: true, encoding: "utf8" })
      .filter(isOne)
      .map((entry) => join(world.server.directory, entry))
  const databases = () => files((path) => path.includes(DATABASE))
  const newCode = async () => {
    const isBusy = (error: unknown) => String(error).includes("busy")
    const made = await waitFor(
      () =>
        owner.account.createVaultRecoveryCode().catch((error: unknown) => {
          if (isBusy(error)) return undefined
          throw error
        }),
      (made) => made !== undefined,
      abort,
      "the vault to be free",
    )
    assert.ok(made)
    const { code } = made
    await owner.account.confirmVaultRecoveryCode({ code })
    return code
  }
  const signsIn = async () => {
    const { signIn } = await owner.cloud.signIn()
    assert.ok(signIn?.url !== undefined)
    await walkThroughSignIn(signIn.url)
    await waitFor(
      () => owner.cloud.getStatus(),
      (status) => status.state === "connected",
      abort,
      "the pretend Nessa Cloud to be connected",
    )
  }
  let owner = await restarted()
  await owner.account.createVault({ passphrase: PASSPHRASE })
  await signsIn()
  const code = await newCode()
  if (makesKey) await owner.cloud.createAccountKey({}, { requestId: "make" })
  return {
    code,
    devices,
    keys,
    copies,
    newCode,
    owner: () => owner,
    keeps: () => databases().map((path) => [path, readFileSync(path)] as const),
    forgets: async (all: readonly (readonly [string, Buffer])[] = []) => {
      await owner.account.lockVault()
      assert.ok(databases().length > 0, "the gateway keeps a database")
      for (const path of databases()) rmSync(path, { force: true })
      for (const [path, kept] of all) writeFileSync(path, kept, { mode: 0o600 })
      owner = await restarted()
      await owner.account.unlockVault({ passphrase: PASSPHRASE })
    },
    becomesAnotherComputer: async () => {
      const signedIn = devices.names
      await owner.cloud.disconnect()
      await waitFor(
        async () => devices.names,
        (names) => names.length === signedIn.length - 1,
        abort,
        "the pretend Nessa Cloud to end the sign-in",
      )
      await owner.account.lockVault()
      const vaults = files((path) => basename(path) === "vault")
      assert.equal(vaults.length, 1, "the gateway keeps one vault")
      const github = files((path) => ["github", "github-relay"].includes(basename(path)))
      for (const path of [...vaults, ...github, ...databases()])
        rmSync(path, { force: true, recursive: true })
      owner = await restarted()
      await owner.account.createVault({ passphrase: PASSPHRASE })
      await signsIn()
    },
    inSettings: async (
      check: (page: Page) => Promise<void>,
      before: (page: Page) => Promise<void> = async () => {},
    ) => {
      const { page, errors, close } = await people.owner.window("chromium", {
        host: "desktop",
      })
      try {
        await before(page)
        await openSettingsTab(page, abort, "Connections", "Accounts")
        await check(page)
        assert.deepEqual(errors(), [])
      } finally {
        await close()
      }
    },
  }
}
