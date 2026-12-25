#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Way {
    Next,
    Yes,
    No,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Took(Way),
    PassedBy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Run,
    PassBy,
}

pub fn turn(before: impl IntoIterator<Item = (Way, Ended)>) -> Turn {
    let taken = before
        .into_iter()
        .any(|(link, ended)| ended == Ended::Took(link));
    if taken {
        Turn::Run
    } else {
        Turn::PassBy
    }
}
