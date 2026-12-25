#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct TitleFacts {
    pub renamed: bool,
    pub heading: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleFrom {
    Heading,
    Name,
}

pub fn decide_title(facts: TitleFacts) -> TitleFrom {
    if facts.heading && !facts.renamed {
        TitleFrom::Heading
    } else {
        TitleFrom::Name
    }
}
