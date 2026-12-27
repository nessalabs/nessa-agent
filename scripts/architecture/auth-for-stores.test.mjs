import assert from "node:assert/strict"
import test from "node:test"
import { authForStoresFailures, namesAuthForStores } from "./auth-for-stores.mjs"

const OTHER = "crates/nessa-server/src/composition/local_auth.rs"
const OTHER_TEST = "crates/nessa-gateway/tests/product/owners.rs"
const USES = [
  "use nessa_auth::for_stores::StageGate;",
  "use nessa_auth::for_stores;",
  "use nessa_auth::{domain::Resource, for_stores::with_owner_membership};",
  "pub use nessa_auth::*;",
  "use nessa_auth as auth;",
  "fn f() { nessa_auth::for_stores::admission_revision(&a); }",
]

test("only nessa-auth-adapters may reference nessa_auth::for_stores", () => {
  for (const source of USES) {
    assert.equal(namesAuthForStores(OTHER, source), true, source)
    assert.equal(namesAuthForStores(OTHER_TEST, source), true, source)
    for (const allowed of [
      "crates/nessa-auth-adapters/src/local/registry.rs",
      "crates/nessa-auth-adapters/tests/revocation.rs",
      "crates/nessa-auth/src/for_stores.rs",
    ])
      assert.equal(namesAuthForStores(allowed, source), false, source)
  }
  for (const source of [
    "use nessa_auth::domain::Resource;",
    "use nessa_auth::{application::ports::AccessReader, domain::CredentialId};",
    "use nessa_conversation::for_stores::turn_span;",
    "// nessa_auth::for_stores::StageGate",
    'let s = "nessa_auth::for_stores::StageGate";',
  ])
    assert.equal(namesAuthForStores(OTHER, source), false, source)
  assert.match(authForStoresFailures([OTHER])[0], /^crates\/nessa-server\/src/)
})
