use crate::{decide_title, TitleFacts, TitleFrom};

#[kani::proof]
fn proof_artstore_030() {
    let facts: TitleFacts = kani::any();
    let from = decide_title(facts);
    if from == TitleFrom::Heading {
        assert!(facts.heading && !facts.renamed);
    }
    if from == TitleFrom::Name {
        assert!(facts.renamed || !facts.heading);
    }
    kani::cover!(from == TitleFrom::Heading);
    kani::cover!(from == TitleFrom::Name && facts.renamed);
    kani::cover!(from == TitleFrom::Name && !facts.renamed);
}
