import { productAreas, SHARED, shapesNamedBy } from "./areas.mjs"
import { constantName, rustMethodTypes } from "./method-types.mjs"
import { contractSource, sharedContractSource } from "./outputs.mjs"

const VALUES = "nessa_product_values"

function uses(text, wanted) {
  return wanted.filter((name) => new RegExp(`\\b${name}\\b`).test(text))
}

function use(module, names) {
  return names.length ? `use ${module}::{${names.join(", ")}};\n` : ""
}

export function rustContract({ defs, areas, limits, events, errorEnums }) {
  const asErrors = new Set(Object.values(errorEnums).flat())
  const places = [SHARED, ...productAreas]
  const shapes = Object.fromEntries(places.map((place) => [place, ""]))
  const namings = Object.fromEntries(places.map((place) => [place, ""]))
  const errorNamings = Object.fromEntries(places.map((place) => [place, ""]))
  const bounds = Object.fromEntries(places.map((place) => [place, ""]))
  const published = new Set()

  const pathFrom = (area) => (shape) =>
    areas[shape] === area ? `shapes::${shape}` : `${VALUES}::shapes::${shape}`

  const shapesFile = (place) => {
    const text = shapes[place]
    const own = place === SHARED ? "crate" : VALUES
    const borrowed = Object.keys(defs)
      .filter((shape) => areas[shape] === place)
      .flatMap((shape) => [...shapesNamedBy(defs[shape])])
      .filter((shape) => areas[shape] !== place)
    return `#![allow(clippy::enum_variant_names)]
${use("serde", uses(text, ["Deserialize", "Serialize"]))}${use("serde_json", /(?<!:)[<:] ?&?Value\b/.test(text) ? ["Value"] : [])}${use(`${VALUES}::shapes`, [...new Set(borrowed)].sort())}
${text.replaceAll('"PRESENT"', `"${own}::present"`)}`
  }

  const namesFile = (place, texts) => {
    const text = texts[place]
    const own = place === SHARED ? "crate" : VALUES
    const enums = Object.keys(defs).filter(
      (name) =>
        areas[name] === place &&
        new RegExp(`\\bfor ${name}\\b|^impl ${name}\\b`, "m").test(text),
    )
    return `${use("crate::shapes", enums.sort())}${use(own, uses(text, ["ErrorCode"]))}
${text}`
  }

  const eventsFile = (place) =>
    Object.keys(events)
      .filter((event) => events[event] === place)
      .map(
        (event) => `pub const ${constantName(event)}: &str = ${JSON.stringify(event)};\n`,
      )
      .join("")

  return {
    shape(name, rust) {
      if (!Object.hasOwn(areas, name)) throw new Error(`${name} has no area`)
      shapes[areas[name]] += rust
    },
    named(name, rust) {
      if (!Object.hasOwn(areas, name)) throw new Error(`${name} has no area`)
      const place = areas[name]
      if (!asErrors.has(name)) namings[place] += rust
      else
        errorNamings[place] +=
          `${rust}impl ErrorCode for ${name} { fn code(&self) -> &'static str { self.as_str() } }\n`
    },
    shared(rust) {
      shapes[SHARED] += rust
    },
    limit(rust) {
      const [, name] = /^pub const ([A-Z0-9_]+):/.exec(rust) ?? []
      if (name === undefined || rust.indexOf("pub const", 1) !== -1)
        throw new Error(`Not one limit: ${rust}`)
      if (!Object.hasOwn(limits, name))
        throw new Error(`areas.json does not place the limit ${name}`)
      published.add(name)
      bounds[limits[name]] += rust
    },
    files({ methods, facts, names, errorDetails }) {
      for (const name of Object.keys(limits))
        if (!published.has(name)) throw new Error(`areas.json places no limit ${name}`)
      const shared = [
        [`${sharedContractSource}/shapes.rs`, shapesFile(SHARED)],
        [`${sharedContractSource}/names.rs`, namesFile(SHARED, namings)],
        [`${sharedContractSource}/error_names.rs`, namesFile(SHARED, errorNamings)],
        [`${sharedContractSource}/limits.rs`, bounds[SHARED]],
        [`${sharedContractSource}/events.rs`, eventsFile(SHARED)],
      ]
      return productAreas.reduce((files, area) => {
        const source = contractSource(area)
        const own = Object.fromEntries(
          Object.entries(methods).filter(
            ([method]) => names.methods[method].area === area,
          ),
        )
        const text = rustMethodTypes({
          methods: own,
          facts,
          enums: errorEnums,
          errorDetails,
          path: pathFrom(area),
        })
        files.push(
          [`${source}/shapes.rs`, shapesFile(area)],
          [`${source}/names.rs`, namesFile(area, namings)],
          [`${source}/error_names.rs`, namesFile(area, errorNamings)],
          [
            `${source}/methods.rs`,
            `#![allow(clippy::enum_variant_names)]
${uses(text, ["Duration"]).length ? "use std::time::Duration;\n\n" : ""}${use(VALUES, uses(text, ["ErrorCode", "Method", "NoParams", "ProductLane", "ReadBack", "TimeLimit", "UnlistedCode", "WithDetails"]))}${use("serde", uses(text, ["Serialize"]))}${use("serde_json", uses(text, ["json", "Value"]))}
use crate::shapes;

${text}`,
          ],
          [`${source}/events.rs`, eventsFile(area)],
        )
        if (bounds[area]) files.push([`${source}/limits.rs`, bounds[area]])
        return files
      }, shared)
    },
  }
}
