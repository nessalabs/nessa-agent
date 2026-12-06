import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

import { radixIndexViolations } from "./radix-index.mjs"

const historicalUnhex32 = `
fn unhex32(text: &str) -> Result<[u8; 32], SandboxStoreError> {
    let corrupt = || SandboxStoreError::Corrupt(format!("not a sha256: {text}"));
    if text.len() != 64 {
        return Err(corrupt());
    }
    let mut bytes = [0u8; 32];
    for (index, slot) in bytes.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).map_err(|_| corrupt())?;
    }
    Ok(bytes)
}
`

test("unhex32 as sql_store.rs stood in 7f8b41e1 is refused", () => {
  const violations = radixIndexViolations(historicalUnhex32)
  assert.equal(violations.length, 1)
  assert.match(violations[0], /from_str_radix\(&text\[index \* 2\.\.index \* 2 \+ 2\]\)/)
  assert.match(violations[0], /text\.get/)
})

test("an ASCII proof after the index does not count, and one before it does", () => {
  assert.equal(
    radixIndexViolations(`
      fn late(text: &str) -> Option<u8> {
          let n = u8::from_str_radix(&text[0..2], 16).ok()?;
          let _ = text.bytes();
          Some(n)
      }
    `).length,
    1,
  )
  assert.deepEqual(
    radixIndexViolations(`
      fn early(text: &str) -> Option<u8> {
          if !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
              return None;
          }
          u8::from_str_radix(&text[0..2], 16).ok()
      }
    `),
    [],
  )
})

test("a proof in a comment, or in another function, is not a proof", () => {
  assert.equal(
    radixIndexViolations(`
      fn commented(text: &str) -> Option<u8> {
          // text.bytes()
          u8::from_str_radix(&text[0..2], 16).ok()
      }
      fn neighbor(text: &str) -> bool { text.is_ascii() }
    `).length,
    1,
  )
})

test("a method that is named but does not reject non-ASCII text is not a proof", () => {
  for (const guard of [
    "if text.bytes().len() != 64 { return None; }",
    "let _ = text.is_ascii();",
    "let _ = text.bytes().count();",
    "if !text.is_char_boundary(0) { return None; }",
  ])
    assert.equal(
      radixIndexViolations(`
        fn named(text: &str) -> Option<u8> {
            ${guard}
            u8::from_str_radix(&text[0..2], 16).ok()
        }
      `).length,
      1,
      guard,
    )
})

test("a guard on a binding that is later replaced is not a proof", () => {
  assert.equal(
    radixIndexViolations(`
      fn replaced(text: &str, other: &str) -> Option<u8> {
          if !text.is_ascii() {
              return None;
          }
          let text = other;
          u8::from_str_radix(&text[0..2], 16).ok()
      }
    `).length,
    1,
  )
})

test("a where clause does not end the function, so a neighbor's guard is not borrowed", () => {
  assert.equal(
    radixIndexViolations(`
      fn guarded(text: &str) -> bool { if !text.is_ascii() { return false; } true }
      fn parse<T>(text: &str, _: T) -> Option<u8>
      where
          T: Copy,
      {
          u8::from_str_radix(&text[0..2], 16).ok()
      }
    `).length,
    1,
  )
})

test("a slice outside any function has no proof", () => {
  assert.equal(
    radixIndexViolations(`const FIRST: u8 = u8::from_str_radix(&TEXT[0..2], 16);`).length,
    1,
  )
})

test("an ASCII guard in a condition, or an assert, is a proof", () => {
  assert.deepEqual(
    radixIndexViolations(`
      fn by_if(text: &str) -> Option<u8> {
          if text.is_ascii() {
              return u8::from_str_radix(&text[0..2], 16).ok();
          }
          None
      }
      fn by_assert(text: &str) -> u8 {
          assert!(text.is_ascii());
          u8::from_str_radix(&text[0..2], 16).unwrap()
      }
    `),
    [],
  )
})

test("taking the range with get, or decoding the whole word, is not an index", () => {
  assert.deepEqual(
    radixIndexViolations(`
      fn by_get(hex: &str) -> Option<u8> {
          u8::from_str_radix(hex.get(0..2)?, 16).ok()
      }
      fn whole(hex: &str) -> Option<u32> {
          u32::from_str_radix(hex, 16).ok()
      }
    `),
    [],
  )
})

test("the tree's hex decoders that already prove ASCII stay quiet", () => {
  for (const path of [
    "crates/nessa-auth/src/domain/pairing/value_objects/values.rs",
    "crates/nessa-gateway/src/product/org_attest.rs",
    "crates/nessa-model-egress/src/infrastructure/signer.rs",
    "crates/nessa-protocol/src/sandbox_runner_cli.rs",
    "crates/nessa-sandbox-runner/src/domain/proxy_request.rs",
    "crates/nessa-sandbox/src/infrastructure/sql_store.rs",
  ])
    assert.deepEqual(radixIndexViolations(readFileSync(path, "utf8")), [], path)
})
