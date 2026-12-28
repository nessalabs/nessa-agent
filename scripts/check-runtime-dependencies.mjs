#!/usr/bin/env node
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import { CRATE_LAYERS } from "./architecture/crate-layers.mjs"
import {
  DATABASE_FREE_CRATES,
  STORE_FREE_CRATES,
  databaseTreeArguments,
  databaseViolations,
  storeViolations,
} from "./architecture/database-free-crates.mjs"
import {
  PACKAGE_DENYLISTS,
  PORTABLE_RUST_PACKAGES,
  builtPackages,
  builtTreeArguments,
  rustDependencyGraphViolations,
} from "./architecture/rust-dependency-graphs.mjs"
import { verifyRuntimeDependencyFixture } from "./architecture/runtime-dependencies-fixture.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..")

function metadata(extraArguments = []) {
  return JSON.parse(
    execFileSync(
      "cargo",
      ["metadata", "--locked", "--format-version", "1", ...extraArguments],
      { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
    ),
  )
}

if (process.argv.includes("--verify-fixture")) verifyRuntimeDependencyFixture()

const configurations = [
  ["default features", []],
  ["all features", ["--all-features"]],
]
const { crates } = JSON.parse(readFileSync(join(root, CRATE_LAYERS), "utf8"))
const failures = []
for (const [configuration, arguments_] of configurations) {
  for (const violation of rustDependencyGraphViolations(
    metadata(arguments_),
    PORTABLE_RUST_PACKAGES,
    PACKAGE_DENYLISTS,
    (name) =>
      builtPackages(
        execFileSync("cargo", builtTreeArguments(name, arguments_), {
          cwd: root,
          encoding: "utf8",
          maxBuffer: 64 * 1024 * 1024,
        }),
      ),
  ))
    failures.push(`${configuration}: ${violation}`)
  const treeOf = (name) =>
    execFileSync("cargo", databaseTreeArguments(name, arguments_), {
      cwd: root,
      encoding: "utf8",
    })
  for (const violation of [
    ...DATABASE_FREE_CRATES.flatMap((name) =>
      databaseViolations(name, treeOf(name), crates),
    ),
    ...Object.entries(STORE_FREE_CRATES).flatMap(([name, refused]) =>
      storeViolations(name, treeOf(name), refused),
    ),
  ])
    failures.push(`${configuration}: ${violation}`)
}

if (failures.length > 0) {
  console.error("Rust dependency graph check failed:\n")
  for (const failure of failures) console.error(`  ${failure}`)
  process.exit(1)
}

console.log(
  `portable Rust dependency check passed for ${PORTABLE_RUST_PACKAGES.join(", ")} (default and all features)`,
)
console.log(
  `no database in ${DATABASE_FREE_CRATES.join(", ")} (default and all features)`,
)
console.log(`no session store in ${Object.keys(STORE_FREE_CRATES).join(", ")}`)
