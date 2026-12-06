import assert from "node:assert/strict"
import test from "node:test"
import {
  linkedPackages,
  processStatics,
  tenantGlobalFailures,
} from "./tenant-globals.mjs"

const names = (source) => processStatics(source).map((each) => each.name)

test("every kind of static is found, wherever it is declared", () => {
  assert.deepEqual(
    names(`
      static A: LazyLock<Map> = LazyLock::new(Map::new);
      pub static B: OnceLock<String> = OnceLock::new();
      pub(crate) static C: Mutex<Vec<u8>> = Mutex::new(Vec::new());
      static D: AtomicU64 = AtomicU64::new(0);
      static mut E: usize = 0;
      static F: tokio::sync::RwLock<()> = tokio::sync::RwLock::const_new(());
      thread_local! {
          static G: Cell<usize> = const { Cell::new(0) };
      }
      fn inside() {
          static H: Semaphore = Semaphore::const_new(1);
      }
      static
          I : [u8; 2] = [0, 1];
    `),
    ["A", "B", "C", "D", "E", "F", "G", "H", "I"],
  )
})

test("a static under any spelling of its name is found by that name", () => {
  assert.deepEqual(
    names(`
      static r#CACHE: Mutex<Option<String>> = Mutex::new(None);
      static mut r#type: u8 = 0;
      static Größe: AtomicU64 = AtomicU64::new(0);
      lazy_static! { static ref TABLE: Mutex<Vec<u8>> = Mutex::new(Vec::new()); }
      static	TABBED
        : u8 = 0;
    `),
    ["CACHE", "type", "Größe", "TABLE", "TABBED"],
  )
})

test("a static the check cannot read fails instead of passing", () => {
  const source =
    "fn f() { let make = static move || 1; }\nmacro_rules! m { () => { static $name: u8 = 0; } }"
  assert.deepEqual(processStatics(source), [
    { unread: true, line: 1 },
    { unread: true, line: 2 },
  ])
  const failures = tenantGlobalFailures(new Map([["crates/cell/src/lib.rs", source]]), {
    roots: ["crates/cell/src"],
    allowed: {},
  })
  assert.equal(failures.length, 2)
  assert.match(
    failures[0],
    /^crates\/cell\/src\/lib\.rs:1: the keyword static here is not a declaration/,
  )
})

test("lifetimes, text and test items are not statics", () => {
  assert.deepEqual(
    names(`
      fn name(of: &'static str) -> &'static str { of }
      struct Held<T: 'static> { value: T, other: &'static T }
      fn r#static(statics: u8, static_value: u8, is_static: bool) {}
      // static COMMENTED: Mutex<()> = Mutex::new(());
      const TEXT: &str = "static QUOTED: Mutex<()> = Mutex::new(());";
      const RAW: &str = r#"static RAW: u8 = 0;"#;
      #[cfg(test)]
      static IN_TEST: Mutex<()> = Mutex::new(());
      #[cfg(test)]
      thread_local! {
          static COUNTED: Cell<usize> = const { Cell::new(0) };
      }
      #[cfg(test)]
      mod tests {
          static GATE: Mutex<()> = Mutex::new(());
      }
      static REAL: Mutex<()> = Mutex::new(());
    `),
    ["REAL"],
  )
})

test("a static is reported with its line", () => {
  assert.deepEqual(processStatics("\n\nstatic A: u8 = 0;\n"), [
    { name: "A", type: "u8", line: 3 },
  ])
})

const roots = ["crates/cell/src"]
const entry = { shares: "nothing", type: "u8", why: "compiled in" }
const gate = { ...entry, type: "Mutex<u8>" }

test("a listed static passes and a new one fails", () => {
  const sources = new Map([
    ["crates/cell/src/lib.rs", "static A: u8 = 0;\nstatic B: Mutex<u8> = Mutex::new(0);"],
  ])
  assert.deepEqual(
    tenantGlobalFailures(sources, {
      roots,
      allowed: { "crates/cell/src/lib.rs": { A: entry, B: gate } },
    }),
    [],
  )
  const failures = tenantGlobalFailures(sources, {
    roots,
    allowed: { "crates/cell/src/lib.rs": { A: entry } },
  })
  assert.equal(failures.length, 1)
  assert.match(failures[0], /^crates\/cell\/src\/lib\.rs:2: static B /)
})

test("a static of the same name in another file is not covered", () => {
  const sources = new Map([
    ["crates/cell/src/a.rs", "static A: u8 = 0;"],
    ["crates/cell/src/b.rs", "static A: u8 = 0;"],
  ])
  const failures = tenantGlobalFailures(sources, {
    roots,
    allowed: { "crates/cell/src/a.rs": { A: entry } },
  })
  assert.equal(failures.length, 1)
  assert.match(failures[0], /^crates\/cell\/src\/b\.rs:1/)
})

test("a static's type is read whole", () => {
  const types = (source) => processStatics(source).map((each) => each.type)
  assert.deepEqual(
    types(`
      static A: OnceLock<Mutex<HashMap<String, Validator>>> = OnceLock::new();
      static B: LazyLock<Result<(Schema, PolicySet), ()>> = LazyLock::new(|| load());
      static C: fn(u8) -> Option<u8> = pick;
      static D: [Upgrade; 3] = [one(), two(), three()];
      static E: std::sync::OnceLock<
          Catalog,
      > = std::sync::OnceLock::new();
      extern "C" { static F: CFStringRef; }
      thread_local! { static G: Cell<usize> = const { Cell::new(0) }; }
    `),
    [
      "OnceLock<Mutex<HashMap<String, Validator>>>",
      "LazyLock<Result<(Schema, PolicySet), ()>>",
      "fn(u8) -> Option<u8>",
      "[Upgrade; 3]",
      "std::sync::OnceLock< Catalog, >",
      "CFStringRef",
      "Cell<usize>",
    ],
  )
})

test("a second static of a listed name in the same file fails", () => {
  const failures = tenantGlobalFailures(
    new Map([
      [
        "crates/cell/src/lib.rs",
        "fn a() { static P: u8 = 0; }\nfn b() { static P: Mutex<Option<String>> = Mutex::new(None); }",
      ],
    ]),
    { roots, allowed: { "crates/cell/src/lib.rs": { P: entry } } },
  )
  assert.equal(failures.length, 1)
  assert.match(failures[0], /^crates\/cell\/src\/lib\.rs:2: a second static P /)
})

test("a listed static that became something else fails", () => {
  const failures = tenantGlobalFailures(
    new Map([
      [
        "crates/cell/src/lib.rs",
        "static A: Mutex<Vec<String>> = Mutex::new(Vec::new());",
      ],
    ]),
    { roots, allowed: { "crates/cell/src/lib.rs": { A: entry } } },
  )
  assert.equal(failures.length, 1)
  assert.match(failures[0], /is a Mutex<Vec<String>>, and .* lists it as a u8/)
})

test("an entry for a static that is gone fails", () => {
  const failures = tenantGlobalFailures(
    new Map([["crates/cell/src/lib.rs", "const A: u8 = 0;"]]),
    { roots, allowed: { "crates/cell/src/lib.rs": { A: entry } } },
  )
  assert.equal(failures.length, 1)
  assert.match(failures[0], /which is not there/)
})

test("an entry needs a known share and a reason", () => {
  const sources = new Map([["crates/cell/src/lib.rs", "static A: u8 = 0;"]])
  for (const broken of [
    { shares: "nothing", type: "u8", why: " " },
    { shares: "everything", type: "u8", why: "compiled in" },
    { type: "u8", why: "compiled in" },
  ]) {
    const failures = tenantGlobalFailures(sources, {
      roots,
      allowed: { "crates/cell/src/lib.rs": { A: broken } },
    })
    assert.equal(failures.length, 1, JSON.stringify(broken))
    assert.match(failures[0], /needs shares/)
  }
})

test("only product code of the cell's crates is read", () => {
  const sources = new Map([
    ["crates/cell/src/lib.rs", ""],
    ["crates/cell/src/tests.rs", "static GATE: Mutex<()> = Mutex::new(());"],
    ["crates/cellar/src/lib.rs", "static A: u8 = 0;"],
    ["crates/phone/src/lib.rs", "static A: u8 = 0;"],
  ])
  assert.deepEqual(
    tenantGlobalFailures(sources, {
      roots,
      tests: new Set(["crates/cell/src/tests.rs"]),
      allowed: {},
    }),
    [],
  )
})

test("the cell's crates are what its package links, not what its tests use", () => {
  const packages = [
    {
      name: "nessa-server",
      dependencies: [
        { name: "gateway", kind: null },
        { name: "harness", kind: "dev" },
        { name: "codegen", kind: "build" },
        { name: "tokio", kind: null },
      ],
    },
    { name: "gateway", dependencies: [{ name: "store", kind: null }] },
    { name: "store", dependencies: [{ name: "gateway", kind: "dev" }] },
    { name: "harness", dependencies: [] },
    { name: "codegen", dependencies: [] },
    { name: "phone", dependencies: [{ name: "store", kind: null }] },
  ]
  assert.deepEqual([...linkedPackages(packages)].sort(), [
    "gateway",
    "nessa-server",
    "store",
  ])
})
