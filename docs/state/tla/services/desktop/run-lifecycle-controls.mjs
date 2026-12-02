import assert from "node:assert/strict"
import { readFile } from "node:fs/promises"
import { resolve } from "node:path"
import { pathToFileURL } from "node:url"

const traceStates = (report) =>
  [...report.matchAll(/^\d+: <[^>]+>\n([\s\S]*?)\n@!@!@ENDMSG/gm)].map((match) =>
    match[1].replace(/\s+/g, " ").trim(),
  )

export async function verifyControls(
  model,
  controls,
  { describeState = (state) => state, selectSpec = (spec) => spec, witnesses = [] } = {},
) {
  const [renderer, java, jar] = process.argv.slice(2)
  assert(renderer && java && jar, "Supply RENDERER JAVA TLC_JAR")
  const { checkSpec, nodeCommandRunner } = await import(
    pathToFileURL(resolve(renderer, "dist/server/server/model-check/run.js"))
  )
  const [source, config] = await Promise.all(
    ["tla", "cfg"].map((ext) => readFile(new URL(model.href + "." + ext), "utf8")),
  )
  const spec = selectSpec(source)

  const verify = async (name, expected, spec, config, required) => {
    const runs = []
    const result = await checkSpec({
      spec,
      config,
      java: resolve(java),
      jar: resolve(jar),
      steps: {},
      nodeIds: [],
      signal: new AbortController().signal,
      run: {
        async run(...args) {
          const command = await nodeCommandRunner.run(...args)
          runs.push(command.stdout)
          return command
        },
      },
    })
    assert.equal(result.state, "broke", JSON.stringify({ name, result }))
    assert.deepEqual(
      result.findings.broke.map(({ rule }) => rule).sort(),
      [...expected].sort(),
      name,
    )
    assert.deepEqual(result.findings.unchecked, [], name)
    assert.equal(result.findings.stop, undefined, name)
    const trace = runs.find((output) =>
      output.includes("Invariant " + expected[0] + " is violated"),
    )
    assert(trace, name)
    const states = traceStates(trace)
    let cursor = 0
    for (const state of states) if (required[cursor]?.test(describeState(state))) cursor++
    assert.equal(cursor, required.length, JSON.stringify({ name, states }))
    console.log(JSON.stringify({ name, expected, states }))
  }
  for (const [name, claim, from, to, required, extraInvariant] of controls) {
    const expected = Array.isArray(claim) ? claim : [claim]
    assert.equal(
      spec.split(from).length,
      2,
      "Expected exactly one mutation site for " + name,
    )
    await verify(
      name,
      expected,
      spec.replace(from, to),
      extraInvariant ? config + "\nINVARIANT " + extraInvariant + "\n" : config,
      required,
    )
  }
  for (const [name, rule, required] of witnesses) {
    await verify(name, [rule], spec, config + "\nINVARIANT " + rule + "\n", required)
  }
}
