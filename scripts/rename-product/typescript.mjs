import { existsSync, readFileSync } from "node:fs"
import { dirname, join, relative } from "node:path"
import ts from "typescript"

export const typescriptProjects = [
  "tsconfig.json",
  "packages/nessa-client/tsconfig.json",
  "verification/eval/tsconfig.json",
]

function serviceFor(root, project) {
  const path = join(root, project)
  const config = ts.getParsedCommandLineOfConfigFile(
    path,
    {},
    {
      ...ts.sys,
      onUnRecoverableConfigFileDiagnostic(problem) {
        throw new Error(ts.flattenDiagnosticMessageText(problem.messageText, "\n"))
      },
    },
  )
  const snapshots = new Map()
  const host = {
    ...ts.sys,
    useCaseSensitiveFileNames: () => ts.sys.useCaseSensitiveFileNames,
    getCompilationSettings: () => config.options,
    getScriptFileNames: () => config.fileNames,
    getScriptVersion: () => "1",
    getScriptSnapshot(file) {
      if (!snapshots.has(file))
        snapshots.set(
          file,
          existsSync(file)
            ? ts.ScriptSnapshot.fromString(readFileSync(file, "utf8"))
            : undefined,
        )
      return snapshots.get(file)
    },
    getCurrentDirectory: () => dirname(path),
    getDefaultLibFileName: ts.getDefaultLibFilePath,
  }
  return ts.createLanguageService(host)
}

function nameAt(program, path, position) {
  const tree = program.getSourceFile(path)
  const visit = (node) =>
    ts.forEachChild(node, (child) =>
      child.getStart(tree) <= position && position < child.getEnd()
        ? (visit(child) ?? child)
        : undefined,
    )
  return visit(tree)
}

function isMember(program, path, position) {
  const { parent } = nameAt(program, path, position)
  return ts.isTypeElement(parent) || ts.isObjectLiteralElement(parent)
}

function keyBefore(program, path, position) {
  const name = nameAt(program, path, position)
  return name && ts.isShorthandPropertyAssignment(name.parent) ? `${name.text}: ` : ""
}

export function typescriptEdits({ root, projects, declared }) {
  const edits = []
  const missed = []
  const read = new Set()
  for (const project of projects) {
    const service = serviceFor(root, project)
    const program = service.getProgram()
    for (const { fileName } of program.getSourceFiles())
      read.add(relative(root, fileName))
    const covered = new Map()
    for (const { file, names } of declared) {
      const path = join(root, file)
      if (!program.getSourceFile(path)) continue
      for (const { start, from, to } of names) {
        const known = covered.get(`${file}:${start}`)
        if (known === to) continue
        const member = isMember(program, path, start)
        const places = service.findRenameLocations(path, start, false, false, {
          providePrefixAndSuffixTextForRename: member,
        })
        if (!places) {
          missed.push({ project, file, start, from, to })
          continue
        }
        for (const { fileName, textSpan, prefixText = "", suffixText = "" } of places) {
          const place = relative(root, fileName)
          if (place.startsWith("..") || place.includes("node_modules/")) continue
          covered.set(`${place}:${textSpan.start}`, to)
          edits.push({
            file: place,
            start: textSpan.start,
            end: textSpan.start + textSpan.length,
            from,
            to: `${member ? prefixText : keyBefore(program, fileName, textSpan.start)}${to}${suffixText}`,
          })
        }
      }
    }
    service.dispose()
  }
  for (const { file, names } of declared)
    if (!read.has(file))
      missed.push({ file, ...names[0], why: "no project reads this file" })
  return { edits, missed, read }
}
