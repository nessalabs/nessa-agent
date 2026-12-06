use std::sync::Arc;

use nessa_model_egress::application::contract_tests::token::{
    verifier_suite, TestSigner, DEPLOYMENT,
};
use nessa_model_egress::application::{TokenMint, TokenVerifier};

#[test]
fn ed25519_tokens_hold_the_contract() {
    let signer = TestSigner::generate();
    let other = TestSigner::generate();
    let check = signer.check();
    verifier_suite(
        Arc::new(TokenMint::new(Arc::new(signer))),
        Arc::new(TokenMint::new(Arc::new(other))),
        Arc::new(TokenVerifier::new(Arc::new(check), DEPLOYMENT)),
    );
}
