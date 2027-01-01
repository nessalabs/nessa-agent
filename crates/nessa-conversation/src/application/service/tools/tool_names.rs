pub const READ_TURN_TOOL: &str = "read_turn";
pub const ASK_OWNER_TOOL: &str = "ask_owner";
pub const REQUEST_ACCESS_TOOL: &str = "request_access";
pub const READ_BOOKMARKS_TOOL: &str = "bookmarks.read";
pub const CHANGE_BOOKMARKS_TOOL: &str = "bookmarks.change";
pub const LOAD_SKILL_TOOL: &str = "load_skill";
pub const READ_CHANGES_TOOL: &str = "read_changes";
pub const SET_CHANGE_GUIDE_TOOL: &str = "set_change_guide";
pub const CLOSE_THREAD_TOOL: &str = "close_thread";
pub const CREATE_THREAD_TOOL: &str = "create_thread";
pub const PUBLISH_FILE_TOOL: &str = "publish_file";
pub const EDIT_ARTIFACT_TOOL: &str = "edit_artifact";
pub const SHOW_INVESTIGATION_TOOL: &str = "show_investigation";
pub const READ_ARTIFACT_TOOL: &str = "read_artifact";
pub const LIST_ARTIFACT_COMMENTS_TOOL: &str = "list_artifact_comments";
pub const LIST_ARTIFACTS_TOOL: &str = "list_artifacts";
pub const REPLY_TO_ARTIFACT_COMMENT_TOOL: &str = "reply_to_artifact_comment";
pub const UPDATE_PLAN_TOOL: &str = nessa_session_view::plan::PLAN_TOOL;
pub const SHOW_VIEW_TOOL: &str = nessa_session_view::agent_view::VIEW_TOOL;
pub const SHOW_NUMBER_TOOL: &str = nessa_session_view::agent_view::FIGURE_TOOL;
pub const SUGGEST_TOOLS_TOOL: &str = "suggest_tools";
pub const SET_TIMER_TOOL: &str = nessa_session_view::agent_view::TIMER_TOOL;
pub const READ_FIELD_TOOL: &str = "read_field";
pub const TYPE_TEXT_TOOL: &str = "type_text";
pub const SHOW_CARD_TOOL: &str = "show_card";
pub const CLICK_TOOL: &str = "click";
pub const LOOK_TOOL: &str = "look_at_screen";
pub const POINT_TOOLS: [&str; 2] = [LOOK_TOOL, SHOW_CARD_TOOL];
pub const SCREEN_TOOLS: [&str; 5] = [
    READ_FIELD_TOOL,
    TYPE_TEXT_TOOL,
    SHOW_CARD_TOOL,
    CLICK_TOOL,
    LOOK_TOOL,
];
macro_rules! screen_writing {
    () => {
        "What you write in a block in your answer that opens with ```screen and closes with ``` shows on their screen line by line, while you write it: the quickest way to draw, point or say something there. One line is one thing. `say Plugins is right there.` puts words on a small card. `point 132,444` moves Nessa's pointer there, and the card follows. `line blue 390,470 500,290 610,470` draws through two or more spots. `box brown 475,640 525,760`, `circle`, `underline` and `arrow` take two corners, or where an arrow starts and ends, and a few words after a | as a label. Colors are ink, gray, white, blue, green, yellow, red and brown, and can be left out. `choice Tomorrow at 7 | Before the sun is on them` is one of up to five answers to press, which comes back as their next message. `sign Uptown trains`, then `stop Q #FCCC0A | 96 St | 4 min` for each line, then `from the MTA's live times` make a station sign. `text larger`, `text smaller` or a size from 13 to 28, such as `text 19`, changes the words on their cards from now on, when they ask for that. Spots go from 0 to 1000 across and down in the newest picture of their screen you have; to draw or point without one, call look_at_screen first. The chat shows a small picture of it. show_card does more: words to copy, a drawing in steps, a guess or an answer in their own words."
    };
}
pub const SCREEN_OFFERED_ALL: &str = concat!("The person held the keys to send this from the app they are in. In this turn you can read the field they were in with read_field, type there with type_text, click for them with click, take a new picture of their screen with look_at_screen, and show things on it.", " ", screen_writing!());
pub const SCREEN_OFFERED_POINT: &str = concat!("The person sent this from Nessa's small panel, over the app they are in. In this turn you can take a picture of their screen with look_at_screen, and show things on it. Typing and clicking for them works in messages they send by holding the keys.", " ", screen_writing!());
pub const SCREEN_MISSED: &str = "From what you last wrote for their screen, this did not show: ";
pub const SCREEN_SHOWN: &str = "When they asked, this card was on their screen, put there by you in this chat or by an agent in another one; what they say may be about it. Its spots are counted like those in a picture of the screen, and it may be gone by now: ";
pub const POST_MESSAGE_TOOL: &str = "post_message";
pub const LIST_THREADS_TOOL: &str = "list_threads";
pub const SEND_MESSAGE_TOOL: &str = "send_message";
