#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub struct Here<V> {
    pub newest: V,
    pub has_live: bool,
    pub was_live: bool,
    pub waiting: Option<V>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum TakeAsk<V> {
    Unasked,
    Over(V),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum TakeDecision<V> {
    Create,
    AlreadyIn(V),
    Add { over: V, merge: Option<V> },
    Unpublished,
    Stale(V),
}

pub fn decide_take<V: Copy + PartialEq>(here: Option<Here<V>>, ask: TakeAsk<V>) -> TakeDecision<V> {
    let Some(here) = here else {
        return TakeDecision::Create;
    };
    if here.has_live {
        return TakeDecision::AlreadyIn(here.newest);
    }
    if let TakeAsk::Over(version) = ask {
        if version != here.newest {
            return TakeDecision::Stale(here.newest);
        }
    }
    match (here.was_live, ask) {
        (true, _) => TakeDecision::Add {
            over: here.newest,
            merge: here.waiting,
        },
        (false, TakeAsk::Over(_)) => TakeDecision::Add {
            over: here.newest,
            merge: Some(here.newest),
        },
        (false, TakeAsk::Unasked) => TakeDecision::Unpublished,
    }
}

pub fn merging<D: PartialEq, V>(newest: &D, taken_over: Option<(&D, V)>) -> Option<V> {
    taken_over.and_then(|(digest, version)| (digest == newest).then_some(version))
}
