use nessa_builders::domain::{BuildersProblem, PagesProblem};
use nessa_builders::infrastructure::stand_in::Fault;

use super::support::{caller, two_builders, BOTH};

#[tokio::test]
async fn spec_pagebuild_017_puts_a_copy_back() {
    for via in BOTH {
        let both = two_builders(via).await;
        let old = both.service.add_save(&both.page);
        let listed = both.maya.builders.saves(&both.page, None).await.unwrap();
        assert_eq!(listed.items[0].save, old);

        let me = caller();
        let put = || {
            both.dana
                .builders
                .restore_save(&me, "one", &both.page, &old, 1)
        };
        both.dana
            .pages
            .fail_next("restore_save", [Fault::AnswerLost]);
        assert_eq!(
            put().await.unwrap_err(),
            BuildersProblem::Pages(PagesProblem::Unconfirmed)
        );
        let kept = put().await.unwrap().replaced.unwrap();
        let listed = both.maya.builders.saves(&both.page, None).await.unwrap();
        let ids: Vec<_> = listed.items.iter().map(|save| save.save.clone()).collect();
        assert_eq!(ids, [kept.save, old]);
    }
}

#[tokio::test]
async fn spec_pagebuild_017_changed_meanwhile() {
    for via in BOTH {
        let both = two_builders(via).await;
        let old = both.service.add_save(&both.page);
        let refused = both
            .dana
            .builders
            .restore_save(&caller(), "one", &both.page, &old, 7)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::Pages(PagesProblem::Changed));
    }
}

#[tokio::test]
async fn spec_pagebuild_017_a_copy_that_is_gone() {
    for via in BOTH {
        let both = two_builders(via).await;
        let refused = both
            .dana
            .builders
            .restore_save(&caller(), "one", &both.page, "save_x", 1)
            .await
            .unwrap_err();
        assert_eq!(refused, BuildersProblem::SaveNotFound);
        let not_a_page = both
            .dana
            .builders
            .restore_save(&caller(), "two", "page_x", "save_x", 1)
            .await
            .unwrap_err();
        assert_eq!(not_a_page, BuildersProblem::PageNotFound);
    }
}
