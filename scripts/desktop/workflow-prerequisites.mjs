const hostedNonLinux = new Set([
  "macos-latest",
  "macos-15",
  "macos-15-intel",
  "macos-26",
  "macos-26-intel",
  "windows-latest",
  "windows-2022",
  "windows-2025",
  "windows-2025-vs2026",
  "windows-11-arm",
  "windows-11-vs2026-arm",
  "xcode-27",
])
const hostCommand = /app:build|desktop:smoke|check-desktop\.mjs/
const sharedInstaller =
  /^bash[ \t]+scripts\/desktop\/install-linux-build-deps\.sh(?:[ \t]+[\w-]+)*$/

function fields(text, fieldLines, location) {
  const lines = [...text.matchAll(fieldLines)]
  const result = new Map()
  for (const [index, line] of lines.entries()) {
    const property = /^(["']?)([A-Za-z][\w-]*)\1[ \t]*:(?:[ \t]+(.*)|)$/.exec(line[1])
    if (!property || result.has(property[2])) {
      throw new Error(`${location}: unsupported or duplicate field ${line[1]}`)
    }
    result.set(property[2], {
      value: property[3]?.trim() ?? "",
      body: text.slice(line.index + line[0].length, lines[index + 1]?.index),
    })
  }
  return result
}

function singleLineValue(value) {
  if (value.startsWith("#")) return ""
  if (value.startsWith('"')) return /^"([^"\\]*)"(?:[ \t]+#.*)?$/.exec(value)?.[1]
  if (value.startsWith("'"))
    return /^'((?:[^']|'')*)'(?:[ \t]+#.*)?$/.exec(value)?.[1].replaceAll("''", "'")
  return value.replace(/[ \t]+#.*$/, "").trimEnd()
}

function scalar(field, indent) {
  const value = singleLineValue(field.value)
  const block = /^[|>]([1-9]?)[+-]?$/.exec(value ?? "")
  if (block && /^[|>]/.test(field.value)) {
    const lines = field.body
      .split("\n")
      .slice(1)
      .filter((line) => !/^ *#/.test(line) || /^ */.exec(line)[0].length > indent)
    while (lines.at(-1)?.trim() === "") lines.pop()
    const content = lines.filter((line) => line.trim() !== "")
    if (content.length === 0) return ""
    const margin = block[1] ? indent + Number(block[1]) : /^ */.exec(content[0])[0].length
    if (margin <= indent || content.some((line) => !line.startsWith(" ".repeat(margin))))
      return undefined
    const dedented = lines.map((line) => line.slice(margin))
    if (value.startsWith("|")) return dedented.join("\n")
    return dedented.reduce((text, line, index) => {
      if (index === 0) return line
      const previous = dedented[index - 1]
      return (
        text +
        (line && previous && !/^\s/.test(line) && !/^\s/.test(previous) ? " " : "\n") +
        line
      )
    }, "")
  }
  if (/^[|>]/.test(field.value)) return undefined
  const continuation = field.body.split("\n").filter((line) => /^\s*[^\s#]/.test(line))
  if (continuation.length === 0) return value
  if (continuation.some((line) => /^ */.exec(line)[0].length <= indent)) return undefined
  if (field.value.startsWith('"')) {
    const source = (field.value + field.body.trimEnd())
      .replace(/\\\n[ \t]*/g, "")
      .replace(/\n[ \t]*/g, " ")
    return singleLineValue(source)
  }
  if (!value || field.value.startsWith("'") || /^(?:[|>&*!{\[])/.test(value))
    return undefined
  const lines = field.body.split("\n").slice(1)
  while (lines.at(-1)?.trim() === "") lines.pop()
  return lines
    .filter((line) => !/^\s*#/.test(line))
    .reduce(
      (text, line) =>
        line.trim() === ""
          ? text + "\n"
          : text + (text.endsWith("\n") ? "" : " ") + line.trim(),
      value,
    )
}

function classifyRun(command) {
  const script = command.replace(/\\\n/g, "")
  return {
    builds: hostCommand.test(script.replace(/["'\\]/g, "")),
    installs: sharedInstaller.test(script.trim()),
  }
}

const skipsLinux = new Set([
  "runner.os != 'Linux'",
  "!cancelled() && runner.os != 'Linux'",
])

function sharedStepList(stepList, anchors) {
  if (!stepList) return undefined
  const value = singleLineValue(stepList.value)
  const reference = /^([&*])([A-Za-z][A-Za-z0-9_-]*)$/.exec(value ?? "")
  if (value === "") return stepList
  if (!reference) return undefined
  const [, kind, anchor] = reference
  if (kind === "&") {
    if (anchors.has(anchor)) return undefined
    anchors.set(anchor, stepList)
    return stepList
  }
  return /^\s*[^\s#]/m.test(stepList.body) ? undefined : anchors.get(anchor)
}

export function checkLinuxBuildPrerequisites(jobs, name) {
  const seen = new Set()
  const anchors = new Map()
  for (const [job, body] of jobs) {
    const location = `${name}:${job}`
    if (seen.has(job)) throw new Error(`${location} is a duplicate job`)
    seen.add(job)
    if (/^ {0,3}[^ #\t\n]/m.test(body.slice(body.indexOf("\n") + 1))) {
      throw new Error(`${location} has an unsupported job boundary`)
    }
    const jobFields = fields(body, /^ {4}([^ #\s][^\n]*)$/gm, location)
    if (!jobFields.has("steps") && jobFields.has("uses")) continue
    const stepList = sharedStepList(jobFields.get("steps"), anchors)
    if (!stepList) {
      throw new Error(`${location} has an unsupported steps list`)
    }
    const [preamble, ...steps] = stepList.body.split(/(?=^ {6}-(?:[ \t]|$))/m)
    if (/^\s*[^#\s]/m.test(preamble)) {
      throw new Error(`${location} has an unsupported step boundary`)
    }
    const runner = jobFields.get("runs-on")
    const nonLinux = runner && hostedNonLinux.has(scalar(runner, 4))
    let installed = false
    for (const [index, step] of steps.entries()) {
      const stepLocation = `${location} step ${index + 1}`
      if (!/^ {6}-(?: [^ \t\n]|[ \t]*(?:#[^\n]*)?$)/m.test(step)) {
        throw new Error(`${stepLocation} has an unsupported step boundary`)
      }
      const stepFields = fields(
        step,
        /^(?: {6}- (?!#)| {8})([^ #\s][^\n]*)$/gm,
        stepLocation,
      )
      const run = stepFields.get("run")
      if (!run && stepFields.has("uses")) continue
      if (!run || /^(?:[&*!])/.test(run.value)) {
        throw new Error(`${stepLocation} has an unsupported run field`)
      }
      const command = scalar(run, 8)
      if (command === undefined)
        throw new Error(`${stepLocation} has an unsupported run scalar`)
      const guard = stepFields.get("if")
      const condition =
        guard && scalar(guard, 8)?.replace(/^\$\{\{\s*(.*?)\s*\}\}$/, "$1")
      const { builds, installs } = classifyRun(command)
      if (builds && !nonLinux && !skipsLinux.has(condition) && !installed) {
        throw new Error(`${location} builds the host without the list`)
      }
      if (installs && (!guard || condition === "runner.os == 'Linux'")) installed = true
    }
  }
}
