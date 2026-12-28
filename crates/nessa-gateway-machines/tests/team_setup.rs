use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use nessa_aws_setup::application::{
    Accounts, Desk, Evidence, GatewayOrigin, Opened, Release, ReleaseSource, Served, SetupAudit,
    StackError, Stage, Write,
};
use nessa_aws_setup::domain::{Lifetime, Profile, ProfileKind};
use nessa_aws_setup::infrastructure::{MemoryCloud, Template};
use nessa_contract_machines::methods::{
    AwsSetupApprove, AwsSetupBegin, AwsSetupClose, AwsSetupDelete, AwsSetupGet, AwsSetupGetGateway,
    AwsSetupGetTemplate, AwsSetupGoBack, AwsSetupListProfiles, AwsSetupPlan, AwsSetupRetry,
};
use nessa_gateway_frame::testing::{ask, Happened, Said};
use nessa_gateway_frame::testing::{owner, person};
use nessa_gateway_frame::Caller;
use nessa_gateway_machines::TeamSetupArea;
use serde_json::{json, Value};

#[derive(Clone)]
struct World {
    cloud: MemoryCloud,
    refusing: Arc<Mutex<Option<StackError>>>,
    unrecorded: Arc<Mutex<bool>>,
    kept: Arc<Mutex<Vec<Evidence>>>,
    names: usize,
}

impl World {
    fn new() -> Self {
        Self {
            cloud: MemoryCloud::empty(),
            refusing: Arc::default(),
            unrecorded: Arc::default(),
            kept: Arc::default(),
            names: 2,
        }
    }

    fn refused(&self) -> Result<(), StackError> {
        self.refusing.lock().unwrap().clone().map_or(Ok(()), Err)
    }

    fn area(&self) -> TeamSetupArea {
        let world = Arc::new(self.clone());
        let desk = Desk::new(
            world.clone(),
            world.clone(),
            Arc::new(Template::shipped().unwrap()),
            world,
            Duration::from_millis(1),
            Lifetime::new(1),
        );
        TeamSetupArea {
            desk: Some(Arc::new(desk)),
        }
    }
}

#[async_trait]
impl Accounts for World {
    async fn profiles(&self) -> Vec<Profile> {
        (0..self.names)
            .map(|at| Profile {
                name: format!("team-{at}"),
                region: (at == 0).then(|| "eu-west-1".to_owned()),
                kind: ProfileKind::SingleSignOn,
                signed_in: None,
            })
            .collect()
    }

    async fn open(&self, _: &Profile, _: &str) -> Result<Opened, StackError> {
        Ok(Opened {
            stacks: Arc::new(self.cloud.clone()),
            releases: Arc::new(self.cloud.clone()),
            origin: Arc::new(self.clone()),
        })
    }
}

#[async_trait]
impl GatewayOrigin for World {
    async fn served(&self) -> Result<Option<Served>, StackError> {
        self.refused()?;
        Ok(Some(Served {
            origin: "https://team.example.com".to_owned(),
            address: Some("203.0.113.10".to_owned()),
            recorded: true,
            issuer: Some("https://company.okta.com".to_owned()),
        }))
    }
}

#[async_trait]
impl ReleaseSource for World {
    async fn current(&self) -> Result<Release, StackError> {
        self.refused()?;
        Ok(Release {
            version: "1.1.0".to_owned(),
            bundle_url: "https://example.invalid/bundle".to_owned(),
            bundle_sha256: "1".repeat(64),
            sandbox: None,
        })
    }
}

impl SetupAudit for World {
    fn record(&self, evidence: &Evidence) -> Result<(), String> {
        if *self.unrecorded.lock().unwrap() {
            return Err("the disk is full".to_owned());
        }
        self.kept.lock().unwrap().push(evidence.clone());
        Ok(())
    }
}

fn caller() -> Caller {
    owner(person("ada", "o1"))
}

fn nothing(code: &'static str) -> Result<Value, Said> {
    Err((Happened::Nothing, code, None))
}

async fn begun(area: &TeamSetupArea) -> Value {
    let begin = json!({ "profile": "team-0" });
    ask::<AwsSetupBegin>(area, &caller(), begin).await.unwrap()["setup"].clone()
}

async fn reaches(area: &TeamSetupArea, step: &str) -> Value {
    for _ in 0..2_000 {
        let read = ask::<AwsSetupGet>(area, &caller(), json!({})).await;
        let setup = read.unwrap()["setup"].clone();
        if setup["step"] == step {
            return setup;
        }
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    panic!("the setup never reached {step}");
}

fn names(setup: &Value) -> Value {
    json!({ "setup": setup["setup"], "run": setup["run"] })
}

#[test]
fn every_method_of_the_aws_setup_has_its_handler() {
    let routes = World::new().area().routes();
    let manifest = include_str!("../../../protocol/product/manifest.json");
    let manifest: Value = serde_json::from_str(manifest).unwrap();
    for name in manifest["methods"].as_object().unwrap().keys() {
        assert_eq!(
            routes.answers(name),
            name.starts_with("awsSetup."),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_gateway_without_the_setup_says_that_and_that_nothing_happened() {
    let area = TeamSetupArea { desk: None };
    let press = json!({ "setup": 1, "run": 1 });
    let named = json!({ "setup": 1 });
    let refused = nothing("not_supported");
    let by = caller();
    assert_eq!(
        ask::<AwsSetupListProfiles>(&area, &by, json!({})).await,
        refused
    );
    assert_eq!(ask::<AwsSetupGet>(&area, &by, json!({})).await, refused);
    let begin = json!({ "profile": "team-0" });
    assert_eq!(ask::<AwsSetupBegin>(&area, &by, begin).await, refused);
    assert_eq!(
        ask::<AwsSetupPlan>(&area, &by, press.clone()).await,
        refused
    );
    assert_eq!(
        ask::<AwsSetupGoBack>(&area, &by, press.clone()).await,
        refused
    );
    assert_eq!(
        ask::<AwsSetupApprove>(&area, &by, press.clone()).await,
        refused
    );
    assert_eq!(
        ask::<AwsSetupDelete>(&area, &by, press.clone()).await,
        refused
    );
    assert_eq!(ask::<AwsSetupRetry>(&area, &by, press).await, refused);
    assert_eq!(
        ask::<AwsSetupClose>(&area, &by, named.clone()).await,
        refused
    );
    assert_eq!(ask::<AwsSetupGetGateway>(&area, &by, named).await, refused);
}

#[tokio::test]
async fn at_most_64_profiles_are_listed_and_the_rest_is_said() {
    let few = World::new().area();
    let few = ask::<AwsSetupListProfiles>(&few, &caller(), json!({})).await;
    let few = few.unwrap();
    assert_eq!(
        few["items"],
        json!([
            { "name": "team-0", "region": "eu-west-1", "kind": "singleSignOn" },
            { "name": "team-1", "kind": "singleSignOn" },
        ])
    );
    assert_eq!(few["truncated"], json!(false));
    let regions = few["regions"].as_array().unwrap();
    assert!(regions.contains(&json!({ "id": "us-west-2", "name": "Oregon" })));
    let many = World {
        names: 65,
        ..World::new()
    };
    let many = ask::<AwsSetupListProfiles>(&many.area(), &caller(), json!({})).await;
    let many = many.unwrap();
    assert_eq!(many["items"].as_array().unwrap().len(), 64);
    assert_eq!(many["truncated"], true);
}

#[tokio::test]
async fn a_setup_is_planned_by_who_pressed_and_shown_before_anything_is_applied() {
    let world = World::new();
    let area = world.area();
    let started = begun(&area).await;
    assert_eq!(started["step"], "looking");
    assert_eq!(started["release"], "1.1.0");
    let offered = reaches(&area, "offering").await;
    assert_eq!(offered["offer"], "create");
    let mut plan = names(&offered);
    plan["form"] = json!({
        "gatewayAddress": "team.example.com",
        "adminEmail": "admin@example.com",
        "sizes": { "gateway": "t3.medium", "database": "db.t4g.small", "twoZones": true },
        "signIn": { "issuer": "https://login.example.com", "clientId": "nessa" },
    });
    let planning = ask::<AwsSetupPlan>(&area, &caller(), plan).await.unwrap();
    assert_eq!(planning["setup"]["step"], "planning");
    let shown = reaches(&area, "shown").await;
    assert_eq!(shown["changes"][0]["logicalId"], "GatewayInstance");
    assert_eq!(shown["changes"][0]["action"], "add");
    assert_eq!(shown["form"]["sizes"]["gateway"], "t3.medium");
    assert_eq!(
        shown["form"]["signIn"],
        json!({ "issuer": "https://login.example.com", "clientId": "nessa" })
    );
    assert_eq!(shown["made"], json!([]));
    assert!(world.cloud.executions().is_empty());
    let back = ask::<AwsSetupGoBack>(&area, &caller(), names(&shown)).await;
    assert_eq!(back.unwrap()["setup"]["step"], "looking");
    reaches(&area, "offering").await;
    let kept = world.kept.lock().unwrap().clone();
    assert_eq!(kept[0].stage, Stage::Asked);
    assert!(matches!(kept[0].write, Write::Plan(_)));
    assert!(kept.iter().all(|kept| kept.by == "ada"));
}

#[tokio::test]
async fn the_file_is_told_with_the_sizes_that_were_asked_for() {
    let area = World::new().area();
    let own = ask::<AwsSetupGetTemplate>(&area, &caller(), json!({})).await;
    let own = own.unwrap()["template"].as_str().unwrap().to_owned();
    assert_eq!(own, Template::shipped().unwrap().body());
    let sizes = json!({ "gateway": "t3.large", "database": "db.t4g.small", "twoZones": true });
    let sized = ask::<AwsSetupGetTemplate>(&area, &caller(), json!({ "sizes": sizes })).await;
    let sized = sized.unwrap()["template"].as_str().unwrap().to_owned();
    let read: serde_json::Value = serde_json::from_str(&sized).unwrap();
    let parameters = &read["Parameters"];
    assert_eq!(parameters["GatewayInstanceType"]["Default"], "t3.large");
    assert_eq!(
        parameters["DatabaseInstanceClass"]["Default"],
        "db.t4g.small"
    );
    assert_eq!(parameters["DatabaseMultiAz"]["Default"], "true");
}

#[tokio::test]
async fn a_press_of_no_setup_or_of_an_earlier_view_changes_nothing() {
    let area = World::new().area();
    let none = json!({ "setup": 1, "run": 1 });
    let by = caller();
    let closed = nothing("aws_setup_not_open");
    assert_eq!(
        ask::<AwsSetupApprove>(&area, &by, none.clone()).await,
        closed
    );
    assert_eq!(
        ask::<AwsSetupDelete>(&area, &by, none.clone()).await,
        closed
    );
    assert_eq!(ask::<AwsSetupRetry>(&area, &by, none.clone()).await, closed);
    assert_eq!(
        ask::<AwsSetupGoBack>(&area, &by, none.clone()).await,
        closed
    );
    assert_eq!(ask::<AwsSetupPlan>(&area, &by, none).await, closed);
    begun(&area).await;
    let mut earlier = names(&reaches(&area, "offering").await);
    earlier["run"] = json!(earlier["run"].as_u64().unwrap() + 7);
    let moved_on = nothing("aws_setup_moved_on");
    assert_eq!(
        ask::<AwsSetupApprove>(&area, &by, earlier.clone()).await,
        moved_on
    );
    assert_eq!(
        ask::<AwsSetupDelete>(&area, &by, earlier.clone()).await,
        moved_on
    );
    assert_eq!(
        ask::<AwsSetupRetry>(&area, &by, earlier.clone()).await,
        moved_on
    );
    assert_eq!(
        ask::<AwsSetupGoBack>(&area, &by, earlier.clone()).await,
        moved_on
    );
    assert_eq!(ask::<AwsSetupPlan>(&area, &by, earlier).await, moved_on);
}

#[tokio::test]
async fn a_setup_that_cannot_begin_says_why() {
    let world = World::new();
    let area = world.area();
    let begin = |params| {
        let area = &area;
        async move { ask::<AwsSetupBegin>(area, &caller(), params).await }
    };
    let other = begin(json!({ "profile": "other" })).await;
    assert_eq!(other, nothing("aws_profile_unknown"));
    let nowhere = begin(json!({ "profile": "team-1" })).await;
    assert_eq!(nowhere, nothing("aws_region_needed"));
    for (error, code) in stack_errors() {
        *world.refusing.lock().unwrap() = Some(error);
        assert_eq!(begin(json!({ "profile": "team-0" })).await, nothing(code));
    }
    *world.refusing.lock().unwrap() = Some(StackError::SignedOut("ada".to_owned()));
    let signed_out = begin(json!({ "profile": "team-0" })).await;
    assert_eq!(signed_out, nothing("aws_signed_out"));
    let read = ask::<AwsSetupGet>(&area, &caller(), json!({})).await;
    assert_eq!(read.unwrap()["setup"], Value::Null);
}

fn stack_errors() -> [(StackError, &'static str); 3] {
    let why = || "arn:aws:iam::1:role/r".to_owned();
    [
        (StackError::Denied(why()), "aws_denied"),
        (StackError::Unavailable(why()), "aws_unavailable"),
        (StackError::Stuck(why()), "aws_stack_stuck"),
    ]
}

#[tokio::test]
async fn where_the_gateway_answers_is_told_for_the_open_setup_only() {
    let world = World::new();
    let area = world.area();
    let by = caller();
    let none = ask::<AwsSetupGetGateway>(&area, &by, json!({ "setup": 1 })).await;
    assert_eq!(none, nothing("aws_setup_not_open"));
    let setup = begun(&area).await["setup"].clone();
    let told = ask::<AwsSetupGetGateway>(&area, &by, json!({ "setup": setup })).await;
    assert_eq!(
        told.unwrap(),
        json!({
            "origin": "https://team.example.com",
            "pointAt": "203.0.113.10",
            "recorded": true,
            "issuer": "https://company.okta.com",
        })
    );
    let other = json!({ "setup": setup.as_u64().unwrap() + 1 });
    let other = ask::<AwsSetupGetGateway>(&area, &by, other).await;
    assert_eq!(other, nothing("aws_setup_moved_on"));
    for (error, code) in stack_errors() {
        *world.refusing.lock().unwrap() = Some(error);
        let refused = ask::<AwsSetupGetGateway>(&area, &by, json!({ "setup": setup })).await;
        assert_eq!(refused, nothing(code));
    }
}

async fn planning(world: &World) -> (TeamSetupArea, Value) {
    let area = world.area();
    begun(&area).await;
    let offered = reaches(&area, "offering").await;
    ask::<AwsSetupPlan>(&area, &caller(), names(&offered))
        .await
        .unwrap();
    let shown = reaches(&area, "shown").await;
    ask::<AwsSetupApprove>(&area, &caller(), names(&shown))
        .await
        .unwrap();
    reaches(&area, "following").await;
    (area, shown["setup"].clone())
}

#[tokio::test]
async fn a_setup_left_without_its_record_may_have_changed_something() {
    let unknown = Err((Happened::Unknown, "audit_unavailable", None));
    let world = World::new();
    let (area, setup) = planning(&world).await;
    *world.unrecorded.lock().unwrap() = true;
    let close = ask::<AwsSetupClose>(&area, &caller(), json!({ "setup": setup })).await;
    assert_eq!(close, unknown);
    let world = World::new();
    let (area, _) = planning(&world).await;
    *world.unrecorded.lock().unwrap() = true;
    let again = json!({ "profile": "team-0" });
    let again = ask::<AwsSetupBegin>(&area, &caller(), again).await;
    assert_eq!(again, unknown);
}

#[tokio::test]
async fn closing_ends_the_open_setup_and_closing_again_is_the_same() {
    let area = World::new().area();
    let setup = begun(&area).await["setup"].clone();
    let close = json!({ "setup": setup });
    for _ in 0..2 {
        let closed = ask::<AwsSetupClose>(&area, &caller(), close.clone()).await;
        assert_eq!(closed, Ok(json!({})));
        let read = ask::<AwsSetupGet>(&area, &caller(), json!({})).await;
        assert_eq!(read.unwrap()["setup"], Value::Null);
    }
}
