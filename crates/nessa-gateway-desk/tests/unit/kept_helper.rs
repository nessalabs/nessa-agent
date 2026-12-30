use super::*;
use nessa_processes::ProcessFacts;
use std::collections::HashMap;

struct FakeProcesses {
    facts: HashMap<u32, ProcessFacts>,
}

impl Processes for FakeProcesses {
    fn facts(&self, pid: u32) -> Option<ProcessFacts> {
        self.facts.get(&pid).cloned()
    }

    fn own_uid(&self) -> u32 {
        1000
    }
}

fn facts(started: u64) -> ProcessFacts {
    ProcessFacts {
        parent: 1,
        started,
        uid: 1000,
        cwd: None,
    }
}

#[test]
fn valid_signal_pid_rejects_zero_one_and_overflow() {
    assert_eq!(valid_signal_pid(0), None);
    assert_eq!(valid_signal_pid(1), None);
    assert_eq!(valid_signal_pid((i32::MAX as u32) + 1), None);
    assert_eq!(valid_signal_pid(u32::MAX), None);
    assert_eq!(valid_signal_pid(2), Some(2));
    assert_eq!(valid_signal_pid(i32::MAX as u32), Some(i32::MAX));
}

#[test]
fn kill_verified_refuses_pid_reuse_missing_start_time_and_invalid_pids() {
    let mut map = HashMap::new();
    map.insert(42, facts(100));
    map.insert(1, facts(100));
    let processes = FakeProcesses { facts: map };

    let mut signaled = Vec::new();
    assert!(!kill_verified(
        &processes,
        AttachedProcess {
            pid: 0,
            started: Some(100),
        },
        |pid| signaled.push(pid),
    ));
    assert!(!kill_verified(
        &processes,
        AttachedProcess {
            pid: 1,
            started: Some(100),
        },
        |pid| signaled.push(pid),
    ));
    assert!(!kill_verified(
        &processes,
        AttachedProcess {
            pid: u32::MAX,
            started: Some(100),
        },
        |pid| signaled.push(pid),
    ));
    assert!(!kill_verified(
        &processes,
        AttachedProcess {
            pid: 42,
            started: None,
        },
        |pid| signaled.push(pid),
    ));
    assert!(!kill_verified(
        &processes,
        AttachedProcess {
            pid: 42,
            started: Some(99),
        },
        |pid| signaled.push(pid),
    ));
    assert!(!kill_verified(
        &processes,
        AttachedProcess {
            pid: 99,
            started: Some(100),
        },
        |pid| signaled.push(pid),
    ));
    assert!(signaled.is_empty());

    assert!(kill_verified(
        &processes,
        AttachedProcess {
            pid: 42,
            started: Some(100),
        },
        |pid| signaled.push(pid),
    ));
    assert_eq!(signaled, vec![42]);
}
