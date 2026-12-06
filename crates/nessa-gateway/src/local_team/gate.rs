use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GateEffect {
    Revoke(String),
    Open,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TurnGate {
    bound: Option<String>,
    revoking: BTreeMap<String, bool>,
    ended: bool,
}

impl TurnGate {
    pub fn takes_input(&self) -> bool {
        !self.ended && self.revoking.is_empty()
    }

    pub fn bound(&self) -> Option<&str> {
        self.bound.as_deref()
    }

    pub fn turn_starting(&mut self, execution: &str, effects: &mut Vec<GateEffect>) {
        if self.ended || self.bound.as_deref() == Some(execution) {
            return;
        }
        if let Some(previous) = self.bound.replace(execution.to_owned()) {
            self.ask(previous, effects);
        }
    }

    pub fn ending(&mut self, effects: &mut Vec<GateEffect>) {
        if self.ended {
            return;
        }
        self.ended = true;
        if let Some(previous) = self.bound.take() {
            self.ask(previous, effects);
        }
    }

    pub fn revoked(&mut self, execution: &str, effects: &mut Vec<GateEffect>) {
        if self.revoking.remove(execution).is_some() && self.takes_input() {
            effects.push(GateEffect::Open);
        }
    }

    pub fn revoke_failed(&mut self, execution: &str) {
        if let Some(asked) = self.revoking.get_mut(execution) {
            *asked = false;
        }
    }

    pub fn retry(&mut self, effects: &mut Vec<GateEffect>) {
        for (execution, asked) in &mut self.revoking {
            if !*asked {
                *asked = true;
                effects.push(GateEffect::Revoke(execution.clone()));
            }
        }
    }

    pub fn pending(&self) -> impl Iterator<Item = &str> {
        self.revoking.keys().map(String::as_str)
    }

    fn ask(&mut self, execution: String, effects: &mut Vec<GateEffect>) {
        if self.revoking.insert(execution.clone(), true).is_none() {
            effects.push(GateEffect::Revoke(execution));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    const TURNS: [&str; 4] = ["turn-1", "turn-2", "turn-3", "turn-4"];

    #[derive(Clone, Copy, Debug)]
    enum Step {
        StartNext,
        Revoked(usize),
        Failed(usize),
        Retry,
        End,
        Write,
    }

    const STEPS: [Step; 10] = [
        Step::StartNext,
        Step::Revoked(0),
        Step::Revoked(1),
        Step::Revoked(2),
        Step::Failed(0),
        Step::Failed(1),
        Step::Failed(2),
        Step::Retry,
        Step::End,
        Step::Write,
    ];

    #[derive(Clone, Default)]
    struct World {
        gate: TurnGate,
        started: usize,
        unrevoked: BTreeSet<&'static str>,
        asked: BTreeSet<&'static str>,
        dropped: BTreeSet<&'static str>,
    }

    fn apply(world: &mut World, step: Step, hold: bool) -> Result<(), String> {
        let mut effects = Vec::new();
        match step {
            Step::StartNext => {
                if world.started == TURNS.len() || world.gate.ended {
                    return Ok(());
                }
                if world.started > 0 {
                    world.unrevoked.insert(TURNS[world.started - 1]);
                }
                world.gate.turn_starting(TURNS[world.started], &mut effects);
                world.started += 1;
            }
            Step::Revoked(turn) => {
                if !world.asked.remove(TURNS[turn]) {
                    return Ok(());
                }
                world.unrevoked.remove(TURNS[turn]);
                world.gate.revoked(TURNS[turn], &mut effects);
            }
            Step::Failed(turn) => {
                if !world.asked.remove(TURNS[turn]) {
                    return Ok(());
                }
                world.dropped.insert(TURNS[turn]);
                world.gate.revoke_failed(TURNS[turn]);
            }
            Step::Retry => world.gate.retry(&mut effects),
            Step::End => {
                if !world.gate.ended && world.started > 0 {
                    world.unrevoked.insert(TURNS[world.started - 1]);
                }
                world.gate.ending(&mut effects);
            }
            Step::Write => {
                let open = if hold {
                    world.gate.takes_input()
                } else {
                    !world.gate.ended
                };
                if open {
                    if let (Some(turn), Some(earlier)) =
                        (world.gate.bound(), world.unrevoked.iter().next())
                    {
                        return Err(format!(
                            "NoInputPastAnUnrevokedTurn: input for {turn} while {earlier} is not revoked"
                        ));
                    }
                }
            }
        }
        for effect in effects {
            if let GateEffect::Revoke(turn) = effect {
                let turn = TURNS.iter().find(|each| **each == turn).copied().unwrap();
                world.dropped.remove(turn);
                world.asked.insert(turn);
            }
        }
        let pending: BTreeSet<&str> = world.gate.pending().collect();
        for turn in world.unrevoked.iter().chain(&world.dropped) {
            if !pending.contains(turn) {
                return Err(format!(
                    "RevokeRetried: {turn} is not revoked and no longer asked"
                ));
            }
        }
        Ok(())
    }

    fn walk(depth: usize, hold: bool) -> Result<usize, (Vec<Step>, String)> {
        let mut explored = 0;
        let mut frontier = vec![(World::default(), Vec::new())];
        for _ in 0..depth {
            let mut next = Vec::new();
            for (world, path) in frontier {
                for step in STEPS {
                    let mut world = world.clone();
                    let mut path: Vec<Step> = path.clone();
                    path.push(step);
                    apply(&mut world, step, hold).map_err(|why| (path.clone(), why))?;
                    explored += 1;
                    next.push((world, path));
                }
            }
            frontier = next;
        }
        Ok(explored)
    }

    #[test]
    fn spec_ttoken_008_a_local_team_turn_reaches_the_agent_only_after_the_last_turn_is_revoked() {
        let explored = walk(6, true).unwrap_or_else(|(path, why)| panic!("{why} at {path:?}"));
        assert!(explored > 1_000_000, "{explored}");
    }

    #[test]
    fn spec_ttoken_008_without_the_hold_the_walk_finds_input_past_an_unrevoked_turn() {
        let (path, why) = walk(6, false).expect_err("the negative control must fail");
        assert!(
            why.starts_with("NoInputPastAnUnrevokedTurn"),
            "{why} at {path:?}"
        );
    }

    #[test]
    fn spec_ttoken_008_a_failed_revoke_is_asked_again_and_the_end_revokes_the_bound_turn() {
        let mut gate = TurnGate::default();
        let mut effects = Vec::new();
        gate.turn_starting("turn-1", &mut effects);
        gate.turn_starting("turn-2", &mut effects);
        assert_eq!(effects, vec![GateEffect::Revoke("turn-1".to_owned())]);
        assert!(!gate.takes_input());
        gate.revoke_failed("turn-1");
        effects.clear();
        gate.retry(&mut effects);
        assert_eq!(effects, vec![GateEffect::Revoke("turn-1".to_owned())]);
        effects.clear();
        gate.revoked("turn-1", &mut effects);
        assert_eq!(effects, vec![GateEffect::Open]);
        effects.clear();
        gate.ending(&mut effects);
        assert_eq!(effects, vec![GateEffect::Revoke("turn-2".to_owned())]);
        assert!(!gate.takes_input());
    }
}
