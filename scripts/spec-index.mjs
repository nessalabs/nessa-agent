#!/usr/bin/env node
import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join, relative, resolve } from "node:path"
import { pathToFileURL } from "node:url"

import { parseFeatureRules } from "./architecture/feature-rules.mjs"
import { CHECK_FN_PATTERN, crateFromPath, KANI_PROOF_PATTERN } from "./spec-scope.mjs"
import { REPLAY_SOURCES, replays } from "./state-docs/replays/index.mjs"

const TS_RULE_TAG = /\[([A-Z][A-Z0-9]*-[0-9]+)\|/g
const TS_TEST_FILE = /\.(test|spec)\.(ts|tsx|mjs|js)$/

function toPosix(path) {
  return path.replace(/\\/g, "/")
}

function isRustTestFile(file) {
  return file.endsWith(".rs") && /(?:^|\/)tests\//.test(file)
}

function walkFiles(dir, predicate, out = []) {
  if (!existsSync(dir)) return out
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (
      entry.name === "node_modules" ||
      entry.name === "target" ||
      entry.name === ".git" ||
      entry.name === "dist"
    ) {
      continue
    }
    const full = join(dir, entry.name)
    if (entry.isDirectory()) {
      walkFiles(full, predicate, out)
    } else if (predicate(entry.name, full)) {
      out.push(full)
    }
  }
  return out
}

function parseFeatureFile(relPath, content) {
  return { file: relPath, ...parseFeatureRules(content) }
}

function addMapSet(map, key, value) {
  let set = map.get(key)
  if (!set) {
    set = new Set()
    map.set(key, set)
  }
  set.add(value)
}

function normalizeStatePath(raw) {
  if (!raw || typeof raw !== "string") return null
  const cleaned = toPosix(raw.trim())
  if (!cleaned) return null
  return cleaned.startsWith("docs/state/") ? cleaned : `docs/state/${cleaned}`
}

export async function loadStateCatalog(root, checkout = process.env.NESSA_DOCS_ROOT) {
  if (!checkout) return null
  const distServer = join(resolve(checkout), "dist/server")
  if (!existsSync(join(distServer, "server/catalog.js"))) return null
  const moduleAt = (path) => import(pathToFileURL(join(distServer, path)).href)
  const [{ loadCatalog }, { nodeRepositoryFiles }] = await Promise.all([
    moduleAt("server/catalog.js"),
    moduleAt("server/files.js"),
  ])
  return loadCatalog(nodeRepositoryFiles(), root)
}

function indexCatalogDocuments(catalog) {
  const knownStateFiles = new Set()
  const pageIdByStateFile = new Map()
  const pageIdsByModelFile = new Map()
  if (!catalog?.documents) {
    return { knownStateFiles, pageIdByStateFile, pageIdsByModelFile }
  }
  for (const page of catalog.documents.values()) {
    const summary = page?.summary
    if (!summary?.id) continue
    const docPath = normalizeStatePath(summary.file)
    if (docPath) knownStateFiles.add(docPath)
    if (!summary.model) continue
    if (docPath) pageIdByStateFile.set(docPath, summary.id)
    const specPath = normalizeStatePath(summary.model.spec)
    const configPath = normalizeStatePath(summary.model.config)
    if (specPath) addMapSet(pageIdsByModelFile, specPath, summary.id)
    if (configPath) addMapSet(pageIdsByModelFile, configPath, summary.id)
  }
  return { knownStateFiles, pageIdByStateFile, pageIdsByModelFile }
}

function replayEntries(pageIdsByModelFile) {
  return replays.map((entry) => {
    const sources = Array.isArray(entry.sources)
      ? entry.sources
      : entry.source
        ? [entry.source]
        : []
    const spec = normalizeStatePath(entry.spec)
    const config = normalizeStatePath(entry.config)
    const pages = new Set()
    if (spec) {
      for (const pageId of pageIdsByModelFile.get(spec) ?? []) pages.add(pageId)
    }
    if (config) {
      for (const pageId of pageIdsByModelFile.get(config) ?? []) pages.add(pageId)
    }
    if (pages.size === 0 && entry.id) {
      pages.add(entry.id)
    }
    return {
      id: entry.id ?? entry.name,
      pages: [...pages].sort(),
      spec,
      config,
      sources,
    }
  })
}

export function buildSpecIndex(root, { catalog = null } = {}) {
  const featuresByFile = new Map()
  const featuresByPrefix = new Map()
  const featuresByRule = new Map()
  const featuresByModelPage = new Map()

  for (const abs of walkFiles(join(root, "design/features"), (name) =>
    name.endsWith(".md"),
  )) {
    const rel = toPosix(relative(root, abs))
    const parsed = parseFeatureFile(rel, readFileSync(abs, "utf8"))
    featuresByFile.set(rel, parsed)
    for (const prefix of parsed.prefixes) addMapSet(featuresByPrefix, prefix, rel)
    for (const rule of parsed.rules) addMapSet(featuresByRule, rule.id, rel)
    for (const page of parsed.modelPages) addMapSet(featuresByModelPage, page, rel)
  }

  const { knownStateFiles, pageIdByStateFile, pageIdsByModelFile } =
    indexCatalogDocuments(catalog)

  const rustCratesByRule = new Map()
  const rustCratesByPrefix = new Map()
  const rustRuleIdsByCrate = new Map()
  const rustRuleIdsByFile = new Map()
  const rustProofCratesByPrefix = new Map()
  const rustProofFiles = new Set()
  const kaniCrates = new Set()

  const rustRoots = [join(root, "crates"), join(root, "src-tauri")]
  for (const rustRoot of rustRoots) {
    for (const abs of walkFiles(rustRoot, (name) => name.endsWith(".rs"))) {
      const rel = toPosix(relative(root, abs))
      const crate = crateFromPath(rel)
      if (!crate) continue
      const text = readFileSync(abs, "utf8")
      if (KANI_PROOF_PATTERN.test(text)) {
        kaniCrates.add(crate)
        rustProofFiles.add(rel)
      }

      CHECK_FN_PATTERN.lastIndex = 0
      let match
      while ((match = CHECK_FN_PATTERN.exec(text)) !== null) {
        const [, kind, prefixLower, num] = match
        const prefix = prefixLower.toUpperCase()
        const ruleId = `${prefix}-${num}`
        addMapSet(rustRuleIdsByCrate, crate, ruleId)
        addMapSet(rustRuleIdsByFile, rel, ruleId)
        if (kind === "proof") {
          addMapSet(rustProofCratesByPrefix, prefix, crate)
          rustProofFiles.add(rel)
          kaniCrates.add(crate)
        } else {
          addMapSet(rustCratesByRule, ruleId, crate)
          addMapSet(rustCratesByPrefix, prefix, crate)
        }
      }
    }
  }

  const tsTestsByRule = new Map()
  const tsTestsByPrefix = new Map()
  const tsRuleIdsByFile = new Map()

  for (const dir of ["src", "packages", "verification"]) {
    for (const abs of walkFiles(join(root, dir), (name) => TS_TEST_FILE.test(name))) {
      const rel = toPosix(relative(root, abs))
      const text = readFileSync(abs, "utf8")
      TS_RULE_TAG.lastIndex = 0
      let match
      while ((match = TS_RULE_TAG.exec(text)) !== null) {
        const ruleId = match[1]
        const prefix = ruleId.split("-")[0]
        addMapSet(tsTestsByRule, ruleId, rel)
        addMapSet(tsTestsByPrefix, prefix, rel)
        addMapSet(tsRuleIdsByFile, rel, ruleId)
      }
    }
  }

  const indexedReplays = replayEntries(pageIdsByModelFile)
  const ownedReplaySources = new Set(indexedReplays.flatMap((entry) => entry.sources))
  const sharedReplaySources = REPLAY_SOURCES.filter(
    (source) => !ownedReplaySources.has(source),
  )

  return {
    hasCatalog: Boolean(catalog?.documents),
    knownStateFiles,
    featuresByFile,
    featuresByPrefix,
    featuresByRule,
    featuresByModelPage,
    pageIdByStateFile,
    pageIdsByModelFile,
    rustCratesByRule,
    rustCratesByPrefix,
    rustRuleIdsByCrate,
    rustRuleIdsByFile,
    rustProofCratesByPrefix,
    rustProofFiles,
    kaniCrates: [...kaniCrates].sort(),
    tsTestsByRule,
    tsTestsByPrefix,
    tsRuleIdsByFile,
    replays: indexedReplays,
    sharedReplaySources,
  }
}

export function planSpecForDiff(
  changedFiles,
  index,
  { affectedRustCrates = [], featurePaths = [] } = {},
) {
  const features = new Set()
  const ruleIds = new Set()
  const rulePrefixes = new Set()
  const expandedPrefixes = new Set()
  const rustCrates = new Set()
  const tsTestFiles = new Set()
  const kaniCrates = new Set()
  const modelPages = new Set()
  const replayModels = new Set()
  let allModels = false

  const kaniSet = new Set(index.kaniCrates)
  const sharedReplaySet = new Set(index.sharedReplaySources ?? [])

  const addFeature = (rel, { includeRules = true } = {}) => {
    const feat = index.featuresByFile.get(rel)
    if (!feat) return
    features.add(rel)
    if (includeRules) {
      for (const rule of feat.rules) {
        ruleIds.add(rule.id)
        rulePrefixes.add(rule.prefix)
        expandedPrefixes.add(rule.prefix)
      }
    }
    for (const page of feat.modelPages) modelPages.add(page)
  }

  for (const rel of featurePaths) addFeature(rel)

  const directCrateSet = new Set()
  for (const file of changedFiles) {
    if (file.startsWith("design/features/") && file.endsWith(".md")) {
      addFeature(file)
      continue
    }

    if (file.startsWith("scripts/state-docs/")) {
      allModels = true
      for (const replay of index.replays) replayModels.add(replay.id)
      continue
    }

    if (file.startsWith("docs/state/")) {
      const matchedPages = new Set()
      const byDoc = index.pageIdByStateFile?.get(file)
      if (byDoc) matchedPages.add(byDoc)
      for (const byModel of index.pageIdsByModelFile?.get(file) ?? []) {
        matchedPages.add(byModel)
      }
      for (const replay of index.replays) {
        if (replay.spec === file || replay.config === file) {
          replayModels.add(replay.id)
          for (const pageId of replay.pages) matchedPages.add(pageId)
        }
      }
      if (matchedPages.size > 0) {
        for (const pageId of matchedPages) {
          modelPages.add(pageId)
          for (const feat of index.featuresByModelPage.get(pageId) ?? []) {
            addFeature(feat)
          }
        }
      } else if (!index.hasCatalog || !index.knownStateFiles?.has(file)) {
        allModels = true
      }
      continue
    }

    const crate = crateFromPath(file)
    if (crate) {
      if (isRustTestFile(file)) {
        const fileRules = index.rustRuleIdsByFile?.get(file)
        if (fileRules && fileRules.size > 0) {
          rustCrates.add(crate)
          for (const id of fileRules) {
            ruleIds.add(id)
            rulePrefixes.add(id.split("-")[0])
          }
        } else {
          const crateRules = index.rustRuleIdsByCrate.get(crate)
          if (crateRules) {
            rustCrates.add(crate)
            for (const id of crateRules) {
              ruleIds.add(id)
              rulePrefixes.add(id.split("-")[0])
            }
          }
        }
        if (index.rustProofFiles?.has(file)) {
          kaniCrates.add(crate)
        }
      } else {
        directCrateSet.add(crate)
      }
    }

    if (index.tsRuleIdsByFile.has(file)) {
      tsTestFiles.add(file)
      for (const id of index.tsRuleIdsByFile.get(file)) {
        const prefix = id.split("-")[0]
        ruleIds.add(id)
        rulePrefixes.add(prefix)
        expandedPrefixes.add(prefix)
        for (const feat of index.featuresByRule.get(id) ?? []) {
          addFeature(feat, { includeRules: false })
        }
      }
    }

    if (sharedReplaySet.has(file)) {
      for (const replay of index.replays) replayModels.add(replay.id)
    }

    for (const replay of index.replays) {
      if (replay.sources.includes(file)) {
        replayModels.add(replay.id)
        for (const pageId of replay.pages) modelPages.add(pageId)
      }
    }
  }

  for (const crate of new Set([...directCrateSet, ...affectedRustCrates])) {
    if (kaniSet.has(crate)) kaniCrates.add(crate)
  }

  for (const crate of directCrateSet) {
    const crateRules = index.rustRuleIdsByCrate.get(crate)
    if (crateRules) {
      rustCrates.add(crate)
      for (const id of crateRules) {
        const prefix = id.split("-")[0]
        ruleIds.add(id)
        rulePrefixes.add(prefix)
        expandedPrefixes.add(prefix)
        for (const feat of index.featuresByRule.get(id) ?? []) {
          addFeature(feat, { includeRules: false })
        }
      }
    }
  }

  for (const prefix of expandedPrefixes) {
    for (const crate of index.rustCratesByPrefix.get(prefix) ?? []) rustCrates.add(crate)
    for (const crate of index.rustProofCratesByPrefix.get(prefix) ?? [])
      kaniCrates.add(crate)
    for (const tsFile of index.tsTestsByPrefix.get(prefix) ?? []) tsTestFiles.add(tsFile)
  }

  for (const page of modelPages) {
    for (const replay of index.replays) {
      if (replay.pages.includes(page) || replay.id === page) replayModels.add(replay.id)
    }
  }

  return {
    features: [...features].sort(),
    ruleIds: [...ruleIds].sort(),
    rulePrefixes: [...rulePrefixes].sort(),
    rustCrates: [...rustCrates].sort(),
    tsTestFiles: [...tsTestFiles].sort(),
    kaniCrates: [...kaniCrates].sort(),
    modelPages: [...modelPages].sort(),
    replayModels: [...replayModels].sort(),
    allModels,
  }
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const root = process.cwd()
  const files = process.argv.slice(2)
  const catalog = await loadStateCatalog(root)
  const index = buildSpecIndex(root, { catalog })
  const plan = planSpecForDiff(files, index)
  process.stdout.write(`${JSON.stringify(plan, null, 2)}\n`)
}
