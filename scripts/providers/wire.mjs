import { readFileSync } from "node:fs"
import Ajv2020 from "ajv/dist/2020.js"
import { loadProductProtocol } from "../product-protocol/load-product.mjs"

function load(path) {
  return JSON.parse(
    readFileSync(new URL("../../protocol/" + path, import.meta.url), "utf8"),
  )
}

const ajv = new Ajv2020({ strict: false })
ajv.addSchema(loadProductProtocol().schema)
const validateFrame = ajv.compile(load("providers/v1.json"))
const validateContent = ajv.getSchema("nessa://protocol/providers/v1#/$defs/content")
const { frames, content } = load("providers/vectors.json")
function frame(name) {
  return structuredClone(frames.find((entry) => entry.name === name).frame)
}

export { content, frame, validateContent, validateFrame }
