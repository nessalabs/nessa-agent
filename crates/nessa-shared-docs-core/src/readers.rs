use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyStep<'a, P> {
    Give(&'a P),
    TakeBack(&'a P),
}

pub fn next_key_step<'a, P: Ord>(
    joined: &'a BTreeSet<P>,
    readers: &'a BTreeSet<P>,
) -> Option<KeyStep<'a, P>> {
    readers
        .difference(joined)
        .next()
        .map(KeyStep::TakeBack)
        .or_else(|| joined.difference(readers).next().map(KeyStep::Give))
}
