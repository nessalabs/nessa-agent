#!/usr/bin/env node
/** Compact composer errors, complete Copy payload, and identity-preserving recovery. */
import { mkdirSync } from "node:fs"
import { resolve } from "node:path"
import { openPage, withEngines } from "./lib/browser.mjs"
import { main } from "./lib/run.mjs"
import { css } from "./lib/selectors.mjs"

await main(
  { name: "send-failure", defaults: { engine: "chromium,webkit" } },
  async ({ options, rep, url }) => {
    await withEngines(options, rep, async (engine, browser) => {
      for (const surface of ["conversation", "overview"])
        for (const width of [360, 1000]) {
          const target = new URL(
            "/verification/desktop/fixtures/send-failure/index.html",
            url,
          )
          target.searchParams.set("surface", surface)
          const opened = await openPage(browser, { url: target.href, width, height: 800 })
          const page = opened.page
          // A chat says it under the message that did not go, in two or
          // three words; the overview's pill, with no transcript, on a card.
          const inChat = surface === "conversation"
          const selector = inChat ? css.unsent : css.sendFailure
          const retry = inChat ? "Send again" : "Send Again"
          const dismiss = inChat ? "Dismiss" : "Discard"
          try {
            const notice = page.locator(selector)
            await notice.waitFor()
            const detail = await page.evaluate(() => window.__sendFailure)
            const text = await notice.innerText()
            if (
              (inChat
                ? !text.includes("Couldn’t send") || text.includes(detail.code)
                : // The card names it and says why in words; the code is in Copy.
                  !text.includes("Error sending")) ||
              text.includes(detail.diagnostic)
            )
              throw new Error(`failure is verbose or says the wrong thing: ${text}`)
            const placement = await page.evaluate(
              ({ selector, inChat, message }) => {
                const row = document.querySelector(selector)
                const field = document.querySelector("textarea")
                const bubble = document.querySelector(`${message}[data-role="user"]`)
                if (!row || !field) return false
                const box = row.getBoundingClientRect()
                if (box.bottom > field.getBoundingClientRect().top) return false
                return !inChat || (bubble?.contains(row) && box.top > 0)
              },
              { selector, inChat, message: css.message },
            )
            if (!placement)
              throw new Error(
                inChat
                  ? "failure is not under its message"
                  : "failure is not above the composer",
              )
            const overflow = await page.evaluate(
              (selector) =>
                [
                  ...document.querySelectorAll(
                    `${selector}, ${selector} button, .workspace-bubble`,
                  ),
                ].some((element) => {
                  const box = element.getBoundingClientRect()
                  return box.left < 0 || box.right > innerWidth + 1
                }),
              selector,
            )
            if (overflow)
              throw new Error("recovery controls or message overflow the actual viewport")

            await page
              .getByRole("button", { name: "Copy error details", exact: true })
              .click()
            await page.waitForFunction(() => window.__sendFailure.copied.length > 0)
            const copied = await page.evaluate(() => window.__sendFailure.copied)
            if (copied !== `${detail.code}\n${detail.diagnostic}`)
              throw new Error("Copy lost diagnostic detail")
            if (options.shots) {
              mkdirSync(options.shots, { recursive: true })
              await page.screenshot({
                path: resolve(options.shots, `${engine}-${surface}-${width}.png`),
              })
            }
            await page.getByRole("button", { name: retry, exact: true }).click()
            await page.waitForFunction(() => window.__sendFailure.attempts === 2)
            await notice.waitFor()
            if (
              surface === "conversation" &&
              (await page.locator(`${css.message}[data-role="user"]`).count()) !== 1
            )
              throw new Error("retry duplicated the failed message")
            await page.getByRole("button", { name: dismiss, exact: true }).click()
            await notice.waitFor({ state: "detached" })
            if (
              inChat &&
              (await page.locator(`${css.message}[data-role="user"]`).count()) !== 0
            )
              throw new Error("Dismiss left the message that did not go")
            rep.add({
              name: "compact-recovery",
              engine,
              surface,
              width,
              failures: [],
              detail: inChat
                ? "under its message; two words; full Copy payload; retry once; dismiss"
                : "above composer; full Copy payload; retry once; discard",
            })
          } finally {
            await opened.close()
          }
        }
      // A downloads list that could not be read: the line about it shows
      // only where a download is the fix, and a gateway that cannot run the
      // agent says so in one sentence.
      for (const readiness of ["not-installed", "not-configured"]) {
        const target = new URL(
          "/verification/desktop/fixtures/send-failure/index.html",
          url,
        )
        target.searchParams.set("surface", "setup")
        target.searchParams.set("offers", "failed")
        target.searchParams.set("readiness", readiness)
        const opened = await openPage(browser, {
          url: target.href,
          width: 360,
          height: 800,
        })
        try {
          const page = opened.page
          const setup = page.getByRole("region", { name: "Claude setup" })
          const title =
            readiness === "not-installed"
              ? "Download Claude to use it in Nessa."
              : "Claude can’t run on this gateway."
          await setup.getByText(title, { exact: true }).waitFor()
          const warning = setup.getByText("Couldn’t check downloads.", { exact: true })
          if (readiness === "not-installed") await warning.waitFor()
          const shown = await warning.count()
          if (shown !== (readiness === "not-installed" ? 1 : 0))
            throw new Error(
              `downloads line ${shown ? "shown" : "missing"} for ${readiness}`,
            )
          const text = await setup.innerText()
          if (/Downloading a runtime|Retry to check|not configured to run/.test(text))
            throw new Error(`setup card is verbose: ${text}`)
          const geometry = await setup.evaluate((region) => {
            const card = region.querySelector(".agent-action-card") ?? region
            const box = card.getBoundingClientRect()
            if (box.left < 0 || box.right > innerWidth + 1) return "card leaves viewport"
            for (const element of card.querySelectorAll("button, p")) {
              const own = element.getBoundingClientRect()
              if (own.left < box.left - 1 || own.right > box.right + 1)
                return `"${element.textContent}" leaves the card`
            }
            return card.scrollWidth > card.clientWidth + 1 ? "card overflows" : null
          })
          if (geometry) throw new Error(`setup card geometry: ${geometry}`)
          await setup.getByRole("button", { name: "Retry", exact: true }).waitFor()
          if (options.shots) {
            mkdirSync(options.shots, { recursive: true })
            await setup.screenshot({
              path: resolve(
                options.shots,
                `${engine}-setup-${readiness}-offers-failed.png`,
              ),
            })
          }
          rep.add({
            name: "setup-downloads-unread",
            engine,
            readiness,
            width: 360,
            failures: [],
            detail:
              readiness === "not-installed"
                ? "one short downloads line beside the download advice; Retry"
                : "one sentence; no downloads line; Retry",
          })
        } finally {
          await opened.close()
        }
      }
      for (const surface of ["setup", "first-use", "downloads"]) {
        const downloads = surface === "downloads"
        const firstUse = surface === "first-use"
        const attempts = firstUse || downloads ? 0 : 1
        const target = new URL(
          `/verification/desktop/fixtures/send-failure/index.html?surface=${surface}`,
          url,
        )
        const opened = await openPage(browser, {
          url: target.href,
          width: 360,
          height: 800,
        })
        try {
          const page = opened.page
          const setup = page.getByRole("region", {
            name: downloads ? "Agent downloads" : "Claude setup",
          })
          const download = page.getByRole("button", {
            name: "Download Claude · 117 MB",
            exact: true,
          })
          await download.waitFor()
          // A production-sized label beside Retry must wrap inside
          // the card, never run past it or the viewport.
          const geometry = await setup.evaluate((region) => {
            const card = region.querySelector(".agent-action-card") ?? region
            const box = card.getBoundingClientRect()
            if (box.left < 0 || box.right > innerWidth + 1) return "card leaves viewport"
            for (const button of card.querySelectorAll("button")) {
              const own = button.getBoundingClientRect()
              if (own.left < box.left - 1 || own.right > box.right + 1)
                return `"${button.textContent}" leaves the card`
              if (button.scrollWidth > button.clientWidth + 1)
                return `"${button.textContent}" is clipped`
            }
            return card.scrollWidth > card.clientWidth + 1 ? "card overflows" : null
          })
          if (geometry) throw new Error(`setup card geometry: ${geometry}`)
          await download.click()
          await page
            .getByText("Downloading and verifying Claude.", { exact: false })
            .waitFor()
          const progress = setup.getByRole("progressbar", {
            name: "Downloading and verifying Claude",
          })
          await progress.waitFor({ state: "visible" })
          if (
            (await progress.getAttribute("value")) !== null ||
            (await progress.getAttribute("aria-valuenow")) !== null
          )
            throw new Error("download invents a numeric completion value")
          const spinner = progress.locator("svg")
          const initialTransform = await spinner.evaluate(
            (icon) => getComputedStyle(icon).transform,
          )
          await page.waitForFunction(
            ({ label, initialTransform }) => {
              const icon = document.querySelector(
                `[role="progressbar"][aria-label="${label}"] svg`,
              )
              return (
                icon &&
                getComputedStyle(icon).animationName !== "none" &&
                getComputedStyle(icon).transform !== initialTransform
              )
            },
            { label: "Downloading and verifying Claude", initialTransform },
          )
          await page.emulateMedia({ reducedMotion: "reduce" })
          if (
            (await spinner.evaluate((icon) => getComputedStyle(icon).animationName)) !==
            "none"
          )
            throw new Error("download indicator ignores reduced motion")
          await page.emulateMedia({ reducedMotion: "no-preference" })
          await setup.getByText("Archive size · 117 MB", { exact: true }).waitFor()
          const fits = await progress.evaluate((bar) => {
            const box = bar.getBoundingClientRect()
            return (
              box.width > 0 &&
              box.height > 0 &&
              box.left >= 0 &&
              box.right <= innerWidth + 1
            )
          })
          if (!fits) throw new Error("download progress leaves the viewport")
          if (options.shots) {
            mkdirSync(options.shots, { recursive: true })
            await setup.screenshot({
              path: resolve(options.shots, `${engine}-${surface}-download-progress.png`),
            })
          }
          let state = await page.evaluate(() => ({
            attempts: window.__sendFailure.attempts,
            installs: window.__sendFailure.installs,
          }))
          if (state.attempts !== attempts || state.installs.join() !== "claude")
            throw new Error("setup retargeted or automatically retried a send")
          await page.evaluate(() => window.__sendFailure.releaseInstall())
          await progress.waitFor({ state: "detached" })
          if (downloads) {
            await setup.getByText("Installed", { exact: true }).waitFor()
            const state = await page.evaluate(() => window.__sendFailure)
            if (state.attempts !== 0 || state.installs.join() !== "claude")
              throw new Error("downloads completion replayed work")
            rep.add({
              name: "agent-downloads-progress",
              engine,
              width: 360,
              failures: [],
              detail:
                "indeterminate progress; archive size; removed after install; no replay",
            })
            continue
          }
          await page
            .getByRole("button", { name: "Sign in to Claude", exact: true })
            .click()
          if (firstUse) await setup.waitFor({ state: "detached" })
          else
            await page
              .getByText("Ready. Send your message when you are ready.", { exact: true })
              .waitFor()
          state = await page.evaluate(() => ({
            attempts: window.__sendFailure.attempts,
            installs: window.__sendFailure.installs,
          }))
          if (state.attempts !== attempts)
            throw new Error("setup completion automatically replayed the message")
          if (options.shots && !firstUse) {
            await setup.screenshot({
              path: resolve(options.shots, `${engine}-selected-agent-setup.png`),
            })
          }
          if (!firstUse) {
            await page.getByRole("button", { name: "Send again", exact: true }).click()
            await page.locator(css.unsent).waitFor({ state: "detached" })
            if ((await page.locator(`${css.message}[data-role="user"]`).count()) !== 1)
              throw new Error("setup retry duplicated the message")
          }
          rep.add({
            name: firstUse ? "first-use-setup" : "selected-agent-setup",
            engine,
            width: 360,
            failures: [],
            detail:
              "selected runtime only; progress; sign-in; no automatic message replay",
          })
        } finally {
          await opened.close()
        }
      }
    })
  },
)
