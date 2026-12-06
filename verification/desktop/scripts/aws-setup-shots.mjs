#!/usr/bin/env node
import { existsSync, mkdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { attempt } from "./lib/cli.mjs"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { awsSetupPage, awsSetupStates, openAwsSetup } from "./lib/aws-setup-fixture.mjs"

const meta = {
  name: "aws-setup-shots",
  summary: "Devices › Add a cloud › AWS: each page of the setup, shot beside the mock",
  defaults: { engine: "chromium" },
  options: {
    mock: { type: "string" },
    only: { type: "string" },
  },
  help: `
Usage: node verification/desktop/scripts/aws-setup-shots.mjs --shots <dir> [--mock <dir>]

Shoots each state of fixtures/aws-setup/ at 1280×860: the real window's
Devices view over a stand-in for the gateway's AWS setup. With --mock naming
a folder of the mock's shots (mock-<state>.png), each is put beside its
build shot.

  cloud listed profiles looking foreign create refused review working verifying stopped
  ready update review-update undone removable not-serving`,
}

const size = { width: 1280, height: 860 }

async function appShot(browser, url, name, path) {
  const opened = await openPage(browser, {
    url: new URL(awsSetupPage(name), url).href,
    width: size.width,
    height: size.height,
    dsf: 2,
  })
  try {
    await openAwsSetup(opened.page, name)
    await opened.page.mouse.move(4, 4)
    await opened.page.screenshot({ path })
  } finally {
    await opened.close()
  }
}

async function beside(browser, left, right, path) {
  const context = await browser.newContext({
    viewport: { width: size.width * 2 + 24, height: size.height + 40 },
    deviceScaleFactor: 1,
  })
  try {
    const p = await context.newPage()
    const img = (file) => `data:image/png;base64,${readFileSync(file).toString("base64")}`
    await p.setContent(`<body style="margin:0;background:#222;color:#ddd;font:14px system-ui">
      <div style="display:flex;gap:24px"><figure style="margin:0"><figcaption style="height:40px;line-height:40px">Mock</figcaption><img width="${size.width}" src="${img(left)}"></figure>
      <figure style="margin:0"><figcaption style="height:40px;line-height:40px">Build</figcaption><img width="${size.width}" src="${img(right)}"></figure></div></body>`)
    await p.screenshot({ path, fullPage: true })
  } finally {
    await context.close()
  }
}

await main(meta, async ({ options, rep, url }) => {
  const shots = options.shots
  if (!shots) throw new Error("--shots <dir> is required")
  mkdirSync(shots, { recursive: true })
  const only = options.only?.split(",")
  await withEngines(options, rep, async (engine, browser) => {
    for (const name of Object.keys(awsSetupStates).filter(
      (each) => !only || only.includes(each),
    ))
      await attempt(rep, { engine, name }, async () => {
        const app = join(shots, `${name}.png`)
        await appShot(browser, url, name, app)
        const mocked = options.mock && join(options.mock, `mock-${name}.png`)
        if (mocked && existsSync(mocked))
          await beside(browser, mocked, app, join(shots, `beside-${name}.png`))
        return { shot: app }
      })
  })
})
