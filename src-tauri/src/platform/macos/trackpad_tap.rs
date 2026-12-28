use objc2_app_kit::{
    NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
    NSHapticFeedbackPerformer,
};

use crate::platform::TrackpadTap;

pub(super) fn perform(tap: TrackpadTap) {
    let pattern = match tap {
        TrackpadTap::Full => NSHapticFeedbackPattern::LevelChange,
        TrackpadTap::List => NSHapticFeedbackPattern::Generic,
        TrackpadTap::Row | TrackpadTap::End => NSHapticFeedbackPattern::Alignment,
    };
    NSHapticFeedbackManager::defaultPerformer()
        .performFeedbackPattern_performanceTime(pattern, NSHapticFeedbackPerformanceTime::Now);
}
