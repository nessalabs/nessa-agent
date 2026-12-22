#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceAsk<Source> {
    pub source: Source,
    pub blocked: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(kani, derive(kani::Arbitrary))]
pub enum RequestState {
    Unfinished,
    Finished,
    Replaced,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeldRequest<Source> {
    pub ask: SourceAsk<Source>,
    pub state: RequestState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RequestStep {
    Apply,
    Resume,
    Answer,
    Replaced,
    Reused,
}

impl RequestStep {
    pub fn changes_the_rule(self) -> bool {
        self == Self::Apply
    }
}

pub fn next_step<Source: PartialEq>(
    held: Option<&HeldRequest<Source>>,
    ask: &SourceAsk<Source>,
) -> RequestStep {
    match held {
        None => RequestStep::Apply,
        Some(held) if held.ask != *ask => RequestStep::Reused,
        Some(held) => match held.state {
            RequestState::Unfinished => RequestStep::Resume,
            RequestState::Finished => RequestStep::Answer,
            RequestState::Replaced => RequestStep::Replaced,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{next_step, HeldRequest, RequestState, RequestStep, SourceAsk};

    fn ask(source: &str, blocked: bool) -> SourceAsk<&str> {
        SourceAsk { source, blocked }
    }

    #[test]
    fn spec_plugin_006_retried_block_answered() {
        let same = ask("example.com", true);
        assert_eq!(next_step(None, &same), RequestStep::Apply);
        for (state, step) in [
            (RequestState::Unfinished, RequestStep::Resume),
            (RequestState::Finished, RequestStep::Answer),
            (RequestState::Replaced, RequestStep::Replaced),
        ] {
            let held = HeldRequest { ask: same, state };
            assert_eq!(next_step(Some(&held), &same), step, "{state:?}");
            for other in [ask("example.org", true), ask("example.com", false)] {
                assert_eq!(
                    next_step(Some(&held), &other),
                    RequestStep::Reused,
                    "{state:?} {other:?}"
                );
            }
        }
    }
}
