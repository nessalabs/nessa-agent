use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::sync::Arc;
#[cfg(feature = "test-support")]
use std::time::Duration;

use futures_util::future::BoxFuture;
use nessa_gateway_frame_core::{Does, Said};
use nessa_product_values::{ErrorCode, Method, ProductLane, TimeLimit};
use serde_json::{Map, Value};

use crate::caller::Caller;
use crate::handle::{Handle, Refused};

#[derive(Clone, Default)]
pub struct Routes {
    by_name: BTreeMap<&'static str, Route>,
}

impl Routes {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn on<M: Method, A: Handle<M> + 'static>(self, area: &Arc<A>) -> Self {
        self.on_limited::<M, A>(area, M::ANSWERED_WITHIN)
    }

    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn on_within<M: Method, A: Handle<M> + 'static>(
        self,
        area: &Arc<A>,
        deadline: Duration,
    ) -> Self {
        self.on_limited::<M, A>(area, TimeLimit::Always(deadline))
    }

    fn on_limited<M: Method, A: Handle<M> + 'static>(
        mut self,
        area: &Arc<A>,
        answered_within: TimeLimit,
    ) -> Self {
        self.put(Route {
            answered_within,
            start: Some(Arc::new(Typed {
                area: area.clone(),
                method: PhantomData::<fn() -> M>,
            })),
            ..Route::bare::<M>()
        });
        self
    }

    #[must_use]
    pub fn not_set_up<M: Method>(mut self) -> Self {
        self.put(Route::bare::<M>());
        self
    }

    #[must_use]
    pub fn join(mut self, other: Self) -> Self {
        for route in other.by_name.into_values() {
            self.put(route);
        }
        self
    }

    #[must_use]
    pub fn set_up(mut self, area: Self) -> Self {
        for (name, route) in area.by_name {
            let waits = |route: &Route| route.start.is_none();
            assert!(
                self.by_name.get(name).is_some_and(waits),
                "{name} is not a method that waits to be set up"
            );
            self.by_name.insert(name, route);
        }
        self
    }

    pub fn answers(&self, method: &str) -> bool {
        self.by_name.contains_key(method)
    }

    pub fn waits(&self, method: &str) -> bool {
        self.find(method).is_some_and(|route| route.start.is_none())
    }

    pub fn waiting(&self) -> Vec<&'static str> {
        let waits = self.by_name.values().filter(|route| route.start.is_none());
        waits.map(|route| route.name).collect()
    }

    pub(crate) fn find(&self, method: &str) -> Option<&Route> {
        self.by_name.get(method)
    }

    fn put(&mut self, route: Route) {
        let name = route.name;
        assert!(
            !matches!(route.lane, ProductLane::RecordReads),
            "{name} is a record read, which the socket still answers"
        );
        assert!(
            self.by_name.insert(name, route).is_none(),
            "{name} has two handlers"
        );
    }
}

#[derive(Clone)]
pub(crate) struct Route {
    pub(crate) name: &'static str,
    pub(crate) does: Does,
    pub(crate) lane: ProductLane,
    pub(crate) answered_within: TimeLimit,
    pub(crate) start: Option<Arc<dyn Start>>,
}

impl Route {
    fn bare<M: Method>() -> Self {
        Self {
            name: M::NAME,
            does: if M::CHANGES {
                Does::Changes
            } else {
                Does::Reads
            },
            lane: M::LANE,
            answered_within: M::ANSWERED_WITHIN,
            start: None,
        }
    }
}

pub(crate) enum Worked {
    Answered(Value),
    Refused(Reason),
    Broke,
}

pub(crate) struct Reason {
    pub(crate) said: Said,
    pub(crate) code: &'static str,
    pub(crate) details: Option<Value>,
}

pub(crate) struct Unreadable;

pub(crate) trait Start: Send + Sync {
    fn start(
        &self,
        caller: Caller,
        params: Value,
    ) -> Result<BoxFuture<'static, Worked>, Unreadable>;
}

struct Typed<M, A> {
    area: Arc<A>,
    method: PhantomData<fn() -> M>,
}

impl<M: Method, A: Handle<M> + 'static> Start for Typed<M, A> {
    fn start(
        &self,
        caller: Caller,
        params: Value,
    ) -> Result<BoxFuture<'static, Worked>, Unreadable> {
        let params = match params {
            Value::Null => Value::Object(Map::new()),
            Value::Object(named) => Value::Object(named),
            _ => return Err(Unreadable),
        };
        let params = serde_json::from_value::<M::Params>(params).map_err(|_| Unreadable)?;
        let area = self.area.clone();
        Ok(Box::pin(async move {
            match area.handle(&caller, params).await {
                Ok(answer) => serde_json::to_value(answer).map_or(Worked::Broke, Worked::Answered),
                Err(Refused::Because(error)) => said(Said::NothingHappened, &error),
                Err(Refused::Shared(shared)) => said(Said::NothingHappened, &shared),
                Err(Refused::Unknown(error)) => said(Said::CannotTell, &error),
                Err(Refused::UnknownShared(shared)) => said(Said::CannotTell, &shared),
            }
        }))
    }
}

fn said(said: Said, error: &impl ErrorCode) -> Worked {
    Worked::Refused(Reason {
        said,
        code: error.code(),
        details: error.details(),
    })
}
