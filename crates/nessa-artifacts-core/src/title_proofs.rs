use crate::{decide_title, TitleFacts, TitleFrom};

#[kani::proof]
fn proof_artstore_030() {
    let facts: TitleFacts = kani::any();
    let from = decide_title(facts);
    if from == TitleFrom::FirstLine {
        assert!(facts.first_line && !facts.renamed);
    }
    if from == TitleFrom::Name {
        assert!(facts.renamed || !facts.first_line);
    }
    kani::cover!(from == TitleFrom::FirstLine);
    kani::cover!(from == TitleFrom::Name && facts.renamed);
    kani::cover!(from == TitleFrom::Name && !facts.renamed);
}
