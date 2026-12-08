//! Table tests for a Cedar policy file, and the mutants that check the table.
#![cfg_attr(not(test), deny(clippy::disallowed_methods, clippy::disallowed_types))]
#![deny(missing_docs)]

mod source;

use std::fmt;
use std::ops::Range;

pub use source::{policies, Condition, ConditionKind, Effect, Part, Policy};

/// What a policy set answers for a request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Decision {
    /// The request is allowed.
    Allow,
    /// The request is denied.
    Deny,
}

/// One named request and the answer the table expects for it. The answer
/// is what the product reads from the decision: [`Decision`] where it reads
/// only allow or deny, or the caller's own type where it reads more, such
/// as which rule refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<T, D = Decision> {
    /// The row's name in reports.
    pub name: String,
    /// What the caller's evaluator reads to decide the row.
    pub request: T,
    /// The answer the row expects.
    pub expected: D,
}

impl<T, D> Row<T, D> {
    /// A row named `name` expecting `expected` for `request`.
    pub fn new(name: impl Into<String>, request: T, expected: D) -> Self {
        Self {
            name: name.into(),
            request,
            expected,
        }
    }
}

/// How a mutant changes one policy.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Change {
    /// The policy is removed.
    Dropped,
    /// `permit` becomes `forbid`, or `forbid` becomes `permit`.
    Flipped,
    /// The policy's condition at this index is removed.
    ConditionDropped(usize),
    /// One top-level operand, given by its text, is removed from the
    /// condition at this index.
    OperandDropped(usize, String),
    /// One string member, given by its value, is removed from a set literal
    /// in the condition at this index.
    MemberDropped(usize, String),
}

/// A policy file with one policy changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mutant {
    /// The `@id` of the changed policy.
    pub policy: String,
    /// What was changed.
    pub change: Change,
    /// The whole changed policy file.
    pub source: String,
}

impl fmt::Display for Mutant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.change {
            Change::Dropped => write!(f, "{} dropped", self.policy),
            Change::Flipped => write!(f, "{} flipped", self.policy),
            Change::ConditionDropped(index) => {
                write!(f, "{} without condition {index}", self.policy)
            }
            Change::OperandDropped(index, ref operand) => {
                write!(
                    f,
                    "{} without `{operand}` in condition {index}",
                    self.policy
                )
            }
            Change::MemberDropped(index, ref member) => {
                write!(f, "{} without {member:?} in condition {index}", self.policy)
            }
        }
    }
}

/// The mutants of every `@id` policy in `src`.
pub fn mutants(src: &str) -> Vec<Mutant> {
    let mut found = Vec::new();
    for policy in policies(src) {
        let Some(id) = policy.id.clone() else {
            continue;
        };
        let mutant = |change, source| Mutant {
            policy: id.clone(),
            change,
            source,
        };
        found.push(mutant(Change::Dropped, splice(src, &policy.span, "")));
        found.push(mutant(
            Change::Flipped,
            splice(src, &policy.effect_span, policy.effect.flipped().keyword()),
        ));
        for (index, condition) in policy.conditions.iter().enumerate() {
            found.push(mutant(
                Change::ConditionDropped(index),
                splice(src, &condition.span, ""),
            ));
            for operand in &condition.operands {
                let text = src[operand.text.clone()]
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                found.push(mutant(
                    Change::OperandDropped(index, text),
                    splice(src, &operand.cut, ""),
                ));
            }
            for member in &condition.members {
                found.push(mutant(
                    Change::MemberDropped(index, source::unquote(&src[member.text.clone()])),
                    splice(src, &member.cut, ""),
                ));
            }
        }
    }
    found
}

fn splice(src: &str, range: &Range<usize>, with: &str) -> String {
    [&src[..range.start], with, &src[range.end..]].concat()
}

/// What the table did to one mutant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// These rows decided differently than on the original.
    Caught(Vec<String>),
    /// Every row decided as on the original.
    Survived,
    /// The mutant did not build; it tells nothing about the table.
    Invalid(String),
}

/// One mutant and its verdict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The mutant.
    pub mutant: Mutant,
    /// What the table did to it.
    pub verdict: Verdict,
}

/// The result of running a table against a policy file and its mutants.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Policies without an `@id`, by their first line.
    pub unnamed: Vec<String>,
    /// `@id`s more than one policy carries, so a mutant's policy and change
    /// would not name it alone.
    pub repeated: Vec<String>,
    /// Why the original failed: a build error, or the rows it decided wrongly.
    pub original_failures: Vec<String>,
    /// Every mutant's verdict.
    pub outcomes: Vec<Outcome>,
}

impl Report {
    /// The mutants no row caught.
    pub fn survivors(&self) -> Vec<&Mutant> {
        self.with(|verdict| matches!(verdict, Verdict::Survived))
    }

    /// The mutants that did not build.
    pub fn invalid(&self) -> Vec<&Mutant> {
        self.with(|verdict| matches!(verdict, Verdict::Invalid(_)))
    }

    /// The mutants some row caught.
    pub fn caught(&self) -> Vec<&Mutant> {
        self.with(|verdict| matches!(verdict, Verdict::Caught(_)))
    }

    fn with(&self, keep: impl Fn(&Verdict) -> bool) -> Vec<&Mutant> {
        self.outcomes
            .iter()
            .filter(|outcome| keep(&outcome.verdict))
            .map(|outcome| &outcome.mutant)
            .collect()
    }

    /// Panics unless every policy is named, the original passes, no mutant
    /// survives, and the mutants that did not build are exactly `invalid`,
    /// each given by its policy's `@id` and its change.
    pub fn assert_every_policy_caught(&self, invalid: &[(&str, Change)]) {
        self.assert_caught_but_equivalent(invalid, &[]);
    }

    /// As [`Report::assert_every_policy_caught`], except that the mutants
    /// that survive are exactly `equivalent`: changes no request the product
    /// can make tells apart from the original, each given by its policy's
    /// `@id`, its change and why no request can tell them apart.
    pub fn assert_caught_but_equivalent(
        &self,
        invalid: &[(&str, Change)],
        equivalent: &[(&str, Change, &str)],
    ) {
        let mut problems = Vec::new();
        problems.extend(self.unnamed.iter().map(|first| format!("no @id: {first}")));
        problems.extend(
            self.repeated
                .iter()
                .map(|id| format!("@id on more than one policy: {id}")),
        );
        problems.extend(self.original_failures.iter().cloned());
        problems.extend(
            equivalent
                .iter()
                .filter(|(_, _, reason)| reason.trim().is_empty())
                .map(|(policy, change, _)| {
                    format!("declared equivalent without a reason: {policy} {change:?}")
                }),
        );
        problems.extend(
            equivalent
                .iter()
                .enumerate()
                .filter(|(at, (policy, change, _))| {
                    equivalent[..*at]
                        .iter()
                        .any(|(earlier, same, _)| earlier == policy && same == change)
                })
                .map(|(_, (policy, change, _))| {
                    format!("declared equivalent twice: {policy} {change:?}")
                }),
        );
        let declared = |mutant: &Mutant| {
            equivalent
                .iter()
                .any(|(policy, change, _)| *policy == mutant.policy && *change == mutant.change)
        };
        problems.extend(
            self.survivors()
                .iter()
                .filter(|mutant| !declared(mutant))
                .map(|mutant| format!("survived: {mutant}")),
        );
        problems.extend(
            equivalent
                .iter()
                .filter(|(policy, change, _)| {
                    !self
                        .survivors()
                        .iter()
                        .any(|mutant| mutant.policy == *policy && mutant.change == *change)
                })
                .map(|(policy, change, reason)| {
                    format!(
                        "declared equivalent ({reason}), but caught or no mutant: {policy} {change:?}"
                    )
                }),
        );
        let expected = |mutant: &Mutant| {
            invalid
                .iter()
                .any(|(policy, change)| *policy == mutant.policy && *change == mutant.change)
        };
        for outcome in &self.outcomes {
            if let Verdict::Invalid(error) = &outcome.verdict {
                if !expected(&outcome.mutant) {
                    problems.push(format!("did not build: {}: {error}", outcome.mutant));
                }
            }
        }
        problems.extend(
            invalid
                .iter()
                .filter(|(policy, change)| {
                    !self
                        .invalid()
                        .iter()
                        .any(|mutant| mutant.policy == *policy && mutant.change == *change)
                })
                .map(|(policy, change)| {
                    format!("expected not to build, but did or is no mutant: {policy} {change:?}")
                }),
        );
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }
}

/// Asserts that `rows` hold at least one row named `scenario`, and that `evaluator` decides each as expected.
pub fn assert_scenario<E, T, D: PartialEq + fmt::Debug>(
    evaluator: &E,
    rows: &[Row<T, D>],
    scenario: &str,
    decide: impl Fn(&E, &Row<T, D>) -> D,
) {
    let named: Vec<&Row<T, D>> = rows.iter().filter(|row| row.name == scenario).collect();
    assert!(!named.is_empty(), "no row for {scenario}");
    for row in named {
        assert_eq!(decide(evaluator, row), row.expected, "{scenario}");
    }
}

/// Runs `rows` on `src` and on each of its mutants, and reports which mutants the rows catch.
pub fn check<E, Err: fmt::Debug, T, D: PartialEq + fmt::Debug>(
    src: &str,
    build: impl Fn(&str) -> Result<E, Err>,
    rows: &[Row<T, D>],
    decide: impl Fn(&E, &Row<T, D>) -> D,
) -> Report {
    let found = policies(src);
    let mut repeated: Vec<String> = found
        .iter()
        .enumerate()
        .filter_map(|(at, policy)| {
            let id = policy.id.as_ref()?;
            found[..at]
                .iter()
                .any(|earlier| earlier.id.as_ref() == Some(id))
                .then(|| id.clone())
        })
        .collect();
    repeated.sort();
    repeated.dedup();
    let mut report = Report {
        unnamed: found
            .iter()
            .filter(|policy| policy.id.is_none())
            .map(|policy| first_line(&src[policy.span.clone()]))
            .collect(),
        repeated,
        ..Report::default()
    };
    let original = match build(src) {
        Ok(original) => original,
        Err(error) => {
            report
                .original_failures
                .push(format!("the original does not build: {error:?}"));
            return report;
        }
    };
    report.original_failures = rows
        .iter()
        .filter_map(|row| {
            let decided = decide(&original, row);
            (decided != row.expected).then(|| {
                format!(
                    "row {} expected {:?} and the original decided {decided:?}",
                    row.name, row.expected
                )
            })
        })
        .collect();
    if !report.original_failures.is_empty() {
        return report;
    }
    report.outcomes = mutants(src)
        .into_iter()
        .map(|mutant| {
            let verdict = match build(&mutant.source) {
                Err(error) => Verdict::Invalid(format!("{error:?}")),
                Ok(evaluator) => {
                    let caught: Vec<String> = rows
                        .iter()
                        .filter(|row| decide(&evaluator, row) != row.expected)
                        .map(|row| row.name.clone())
                        .collect();
                    if caught.is_empty() {
                        Verdict::Survived
                    } else {
                        Verdict::Caught(caught)
                    }
                }
            };
            Outcome { mutant, verdict }
        })
        .collect();
    report
}

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().trim().to_owned()
}

#[cfg(test)]
mod tests;
