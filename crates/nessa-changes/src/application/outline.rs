use crate::domain::{GuideOutline, GuideRef, SequenceOutline};
use nessa_protocol::product::generated::{ChangeGuide, FileRef, Sequence};
use serde_json::Value;

/// The guide `value` as its checks see it; `None` when it is not a
/// `ChangeGuide` at all.
pub fn outline(value: &Value) -> Option<GuideOutline> {
    let bytes = serde_json::to_vec(value).ok()?.len();
    let guide: ChangeGuide = serde_json::from_value(value.clone()).ok()?;
    let reference = |file: &FileRef| GuideRef {
        path: file.path.clone(),
        lines: file.lines.as_ref().map(|lines| (lines.start, lines.end)),
    };
    let mut refs: Vec<GuideRef> = guide
        .parts
        .iter()
        .flat_map(|part| part.files.iter().map(reference))
        .collect();
    if let Some(smaller) = &guide.smaller {
        refs.extend(
            smaller
                .groups
                .iter()
                .flat_map(|group| group.files.iter().map(reference)),
        );
    }
    let sequence = |sequence: &Sequence| SequenceOutline {
        actors: sequence
            .actors
            .iter()
            .map(|actor| actor.id.clone())
            .collect(),
        steps: sequence
            .steps
            .iter()
            .map(|step| (step.from.clone(), step.to.clone()))
            .collect(),
    };
    let flow = &guide.overview.flow;
    let sequences = flow
        .before
        .iter()
        .chain(flow.after.iter())
        .map(sequence)
        .collect();
    Some(GuideOutline {
        parts: guide.parts.len(),
        refs,
        sequences,
        bytes,
        rest: guide
            .smaller
            .as_ref()
            .is_some_and(|smaller| smaller.rest.is_some()),
    })
}
