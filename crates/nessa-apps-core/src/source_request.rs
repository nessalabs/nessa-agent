#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceAsk<Source> {
    pub source: Source,
    pub blocked: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeldRequest<Source> {
    pub ask: SourceAsk<Source>,
    pub finished: bool,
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
    blocked_now: bool,
) -> RequestStep {
    match held {
        None => RequestStep::Apply,
        Some(held) if held.ask != *ask => RequestStep::Reused,
        Some(held) if held.finished => RequestStep::Answer,
        Some(held) if held.ask.blocked == blocked_now => RequestStep::Resume,
        Some(_) => RequestStep::Replaced,
    }
}

#[cfg(test)]
mod tests {
    use super::{next_step, HeldRequest, RequestStep, SourceAsk};

    fn ask(source: &str, blocked: bool) -> SourceAsk<&str> {
        SourceAsk { source, blocked }
    }

    #[test]
    fn spec_plugin_006_retried_block_answered() {
        let held = |finished| HeldRequest {
            ask: ask("example.com", true),
            finished,
        };
        for (held, asked, blocked_now, step) in [
            (None, ask("example.com", true), false, RequestStep::Apply),
            (None, ask("example.com", true), true, RequestStep::Apply),
            (
                Some(held(true)),
                ask("example.com", true),
                false,
                RequestStep::Answer,
            ),
            (
                Some(held(true)),
                ask("example.com", true),
                true,
                RequestStep::Answer,
            ),
            (
                Some(held(false)),
                ask("example.com", true),
                true,
                RequestStep::Resume,
            ),
            (
                Some(held(false)),
                ask("example.com", true),
                false,
                RequestStep::Replaced,
            ),
            (
                Some(held(true)),
                ask("example.org", true),
                true,
                RequestStep::Reused,
            ),
            (
                Some(held(false)),
                ask("example.com", false),
                true,
                RequestStep::Reused,
            ),
        ] {
            assert_eq!(
                next_step(held.as_ref(), &asked, blocked_now),
                step,
                "{held:?} {asked:?} {blocked_now}"
            );
        }
    }
}
