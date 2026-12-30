#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct TitleFacts {
    pub renamed: bool,
    pub first_line: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleFrom {
    FirstLine,
    Name,
}

pub fn decide_title(facts: TitleFacts) -> TitleFrom {
    if facts.first_line && !facts.renamed {
        TitleFrom::FirstLine
    } else {
        TitleFrom::Name
    }
}
