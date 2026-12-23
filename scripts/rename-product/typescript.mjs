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

export function typescriptEdits({ root, projects, declared }) {
  const edits = []
  const missed = []
  for (const project of projects) {
    const service = serviceFor(root, project)
    const program = service.getProgram()
    const covered = new Map()
    for (const { file, names } of declared) {
      const path = join(root, file)
      if (!program.getSourceFile(path)) continue
      for (const { start, from, to } of names) {
        const known = covered.get(`${file}:${start}`)
        if (known === to) continue
        const places = service.findRenameLocations(path, start, false, false, {
          providePrefixAndSuffixTextForRename: true,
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
            to: prefixText + to + suffixText,
          })
        }
      }
    }
    service.dispose()
  }
  return { edits, missed }
}
