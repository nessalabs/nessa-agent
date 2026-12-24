use nessa_contract_sessions::shapes::{
    ConversationPoint as WirePoint, ConversationReadEarlierParams,
};
use nessa_session_view::view::{ConversationBound, ConversationPartPosition, ConversationPoint};

use super::Between;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct NoBounds;

fn place(value: u64) -> Result<usize, NoBounds> {
    usize::try_from(value).map_err(|_| NoBounds)
}

fn point(value: WirePoint) -> Result<ConversationPoint, NoBounds> {
    let at = match value.at {
        Some(at) => Some(ConversationPartPosition {
            part: place(at.part)?,
            byte: place(at.byte)?,
        }),
        None => None,
    };
    Ok(ConversationPoint {
        execution_id: value.execution_id,
        at,
    })
}

fn bound(at: Option<WirePoint>, turn: Option<u64>) -> Result<Option<ConversationBound>, NoBounds> {
    match (at, turn) {
        (Some(at), None) => Ok(Some(ConversationBound::Point(point(at)?))),
        (None, Some(turn)) => Ok(Some(ConversationBound::Turn(place(turn)?))),
        (None, None) => Ok(None),
        (Some(_), Some(_)) => Err(NoBounds),
    }
}

pub(super) fn between(params: ConversationReadEarlierParams) -> Result<Between, NoBounds> {
    Ok(Between {
        before: bound(params.before, params.before_turn)?.ok_or(NoBounds)?,
        after: bound(params.after, params.from_turn)?,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{json, Value};

    use super::*;

    fn asked(more: Value) -> Result<Between, NoBounds> {
        let mut params = json!({ "conversationId": "chat" });
        let given = params.as_object_mut().unwrap();
        given.extend(more.as_object().unwrap().clone());
        between(serde_json::from_value(params).unwrap())
    }

    fn at(turn: &str) -> ConversationBound {
        ConversationBound::Point(ConversationPoint {
            execution_id: turn.to_owned(),
            at: Some(ConversationPartPosition { part: 2, byte: 3 }),
        })
    }

    #[test]
    fn spec_sessarea_089_each_end_is_a_point_or_a_turn() {
        let point = |turn: &str| json!({ "executionId": turn, "at": { "part": 2, "byte": 3 } });
        assert_eq!(
            asked(json!({ "before": point("b"), "after": point("a") })),
            Ok(Between {
                before: at("b"),
                after: Some(at("a")),
            })
        );
        assert_eq!(
            asked(json!({ "beforeTurn": 9, "fromTurn": 4 })),
            Ok(Between {
                before: ConversationBound::Turn(9),
                after: Some(ConversationBound::Turn(4)),
            })
        );
        assert_eq!(
            asked(json!({ "before": point("b") })),
            Ok(Between {
                before: at("b"),
                after: None,
            })
        );
    }

    #[test]
    fn spec_sessarea_089_an_end_named_twice_or_not_at_all_is_none() {
        let point = json!({ "executionId": "b" });
        for asks in [
            json!({}),
            json!({ "fromTurn": 4 }),
            json!({ "before": point, "beforeTurn": 9 }),
            json!({ "beforeTurn": 9, "after": point, "fromTurn": 4 }),
        ] {
            assert_eq!(asked(asks.clone()), Err(NoBounds), "{asks}");
        }
    }
}
