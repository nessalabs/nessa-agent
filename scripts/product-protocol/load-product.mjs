import { existsSync, readFileSync } from "node:fs"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"

export const SHARED_AREA = "shared"
export const PRODUCT_META_PATH = "protocol/product/meta.json"
export const PRODUCT_AREAS_DIR = "protocol/product/areas"

const DEFAULT_ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "../..")

function readJson(path) {
  return JSON.parse(readFileSync(path, "utf8"))
}

function assertObject(value, label) {
  if (!value || typeof value !== "object" || Array.isArray(value))
    throw new Error(`${label} must be a JSON object`)
  return value
}

function assertOnlyKeys(object, allowed, label) {
  for (const key of Object.keys(object)) {
    if (!allowed.includes(key)) throw new Error(`Unknown key ${key} in ${label}`)
  }
}

function mergeSection(target, source, section, area, owners) {
  if (source === undefined) return
  assertObject(source, `${area} ${section}`)
  for (const [key, value] of Object.entries(source)) {
    if (Object.hasOwn(target, key)) {
      const first = owners ? owners[key] : "an earlier area"
      throw new Error(`Duplicate ${section} key ${key} in ${area} (already in ${first})`)
    }
    target[key] = value
    if (owners) owners[key] = area
  }
}

export function loadProductMeta(root = DEFAULT_ROOT) {
  const meta = assertObject(readJson(resolve(root, PRODUCT_META_PATH)), PRODUCT_META_PATH)
  assertOnlyKeys(meta, ["schema", "manifest", "names", "methodFacts"], PRODUCT_META_PATH)
  assertObject(meta.schema, `${PRODUCT_META_PATH} schema`)
  assertObject(meta.manifest, `${PRODUCT_META_PATH} manifest`)
  assertObject(meta.names, `${PRODUCT_META_PATH} names`)
  assertObject(meta.methodFacts, `${PRODUCT_META_PATH} methodFacts`)
  assertObject(meta.names.areas, `${PRODUCT_META_PATH} names.areas`)
  return meta
}

export function loadProductAreaNames(root = DEFAULT_ROOT) {
  return Object.keys(loadProductMeta(root).names.areas)
}

export function areaFilePath(area, filename) {
  return `${PRODUCT_AREAS_DIR}/${area}/${filename}`
}

export function loadProductProtocol(root = DEFAULT_ROOT) {
  const meta = loadProductMeta(root)
  const productAreas = Object.keys(meta.names.areas)
  const allAreas = [SHARED_AREA, ...productAreas]

  const defs = {}
  const shapeOwners = {}
  const manifestMethods = {}
  const manifestMethodOwners = {}
  const manifestEvents = {}
  const manifestEventOwners = {}
  const nameNouns = {}
  const nameNounOwners = {}
  const nameMethods = {}
  const nameMethodOwners = {}
  const nameEvents = {}
  const nameEventOwners = {}
  const factMethods = {}
  const factMethodOwners = {}
  const errorDetails = {}
  const errorDetailOwners = {}
  const errorGroups = {}
  const errorGroupOwners = {}
  const surfaceHints = {}
  const surfaceHintOwners = {}

  for (const area of allAreas) {
    const schemaPath = resolve(root, areaFilePath(area, "schema.json"))
    const areaSchema = assertObject(readJson(schemaPath), schemaPath)
    assertOnlyKeys(areaSchema, ["$defs"], schemaPath)
    mergeSection(defs, areaSchema.$defs, "schema.$defs", area, shapeOwners)

    const manifestPath = resolve(root, areaFilePath(area, "manifest.json"))
    const areaManifest = assertObject(readJson(manifestPath), manifestPath)
    assertOnlyKeys(areaManifest, ["methods", "events"], manifestPath)
    mergeSection(
      manifestMethods,
      areaManifest.methods,
      "manifest.methods",
      area,
      manifestMethodOwners,
    )
    mergeSection(
      manifestEvents,
      areaManifest.events,
      "manifest.events",
      area,
      manifestEventOwners,
    )

    const namesPath = resolve(root, areaFilePath(area, "names.json"))
    const areaNames = assertObject(readJson(namesPath), namesPath)
    assertOnlyKeys(areaNames, ["nouns", "methods", "events"], namesPath)
    mergeSection(nameNouns, areaNames.nouns, "names.nouns", area, nameNounOwners)
    mergeSection(nameMethods, areaNames.methods, "names.methods", area, nameMethodOwners)
    mergeSection(nameEvents, areaNames.events, "names.events", area, nameEventOwners)

    const factsPath = resolve(root, areaFilePath(area, "method-facts.json"))
    const areaFacts = assertObject(readJson(factsPath), factsPath)
    assertOnlyKeys(areaFacts, ["methods", "errorDetails", "errorGroups"], factsPath)
    mergeSection(
      factMethods,
      areaFacts.methods,
      "method-facts.methods",
      area,
      factMethodOwners,
    )
    mergeSection(
      errorDetails,
      areaFacts.errorDetails,
      "method-facts.errorDetails",
      area,
      errorDetailOwners,
    )
    mergeSection(
      errorGroups,
      areaFacts.errorGroups,
      "method-facts.errorGroups",
      area,
      errorGroupOwners,
    )

    const hintsPath = resolve(root, areaFilePath(area, "surface-hints.json"))
    if (existsSync(hintsPath)) {
      const areaHints = assertObject(readJson(hintsPath), hintsPath)
      mergeSection(surfaceHints, areaHints, "surface-hints", area, surfaceHintOwners)
    }
  }

  return {
    meta,
    areas: productAreas,
    allAreas,
    shapeOwners,
    schema: { ...meta.schema, $defs: defs },
    manifest: { ...meta.manifest, methods: manifestMethods, events: manifestEvents },
    names: {
      ...meta.names,
      nouns: nameNouns,
      methods: nameMethods,
      events: nameEvents,
    },
    factTable: {
      ...meta.methodFacts,
      errorDetails,
      errorGroups,
      methods: factMethods,
    },
    surfaceHints,
  }
}

export function loadSurfaceCatalog(root = DEFAULT_ROOT) {
  const productAreas = loadProductAreaNames(root)
  const excluded = []
  const methods = []
  for (const area of productAreas) {
    const file = resolve(root, areaFilePath(area, "surface-catalog.generated.json"))
    const part = assertObject(readJson(file), file)
    assertOnlyKeys(part, ["excluded", "methods"], file)
    if (!Array.isArray(part.excluded) || !Array.isArray(part.methods))
      throw new Error(`${file} must contain excluded and methods arrays`)
    excluded.push(...part.excluded)
    methods.push(...part.methods)
  }
  return { excluded, methods }
}
