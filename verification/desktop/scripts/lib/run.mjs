/**
 * The shape every check's main takes: parse options, resolve the page,
 * run, print the result, stop what was started, exit with the status
 * (`statusOf`: a broken contract is 1 whatever else could not run).
 *
 * `resolve` is how the page is found: `target` (the dev server, a
 * production preview, or `--url`) unless the check starts its own. Whatever
 * it resolves with is handed to `body` as `target`, and its `close` runs
 * at the end whatever happened.
 */
import { cli, report, resultOfThrown, withEvidenceSanitizer } from "./cli.mjs"
import { bindReporter } from "./page-lines.mjs"
import { target } from "./server.mjs"

export async function main(meta, body, resolve = target, sanitize) {
  const status = await withEvidenceSanitizer(sanitize, () => run(meta, body, resolve))
  process.exit(status)
}

async function run(meta, body, resolve) {
  const options = cli(meta)
  const rep = report(meta.name, options)
  bindReporter(rep)
  let page
  try {
    page = await resolve(options)
    await body({ options, rep, url: page.url, mode: page.mode, target: page })
  } catch (error) {
    // What was collected before it stays; the error is one more result.
    rep.add(resultOfThrown({ name: meta.name }, error))
  }
  try {
    await page?.close()
  } catch (error) {
    rep.add({
      ...resultOfThrown({ name: `${meta.name} cleanup` }, error),
      cannotRun: false,
    })
  }
  return rep.finish({ target: page ? { url: page.url, mode: page.mode } : undefined })
}
