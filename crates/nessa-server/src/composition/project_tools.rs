use std::sync::Arc;

use nessa_gateway_databases::reading::Reading;
use nessa_services::application::Services;

#[derive(Clone, Default)]
pub(crate) struct ProjectTools {
    pub(crate) services: Option<Services>,
    pub(crate) databases: Option<Arc<Reading>>,
}

#[cfg(unix)]
mod for_agents {
    use std::path::Path;
    use std::sync::Arc;

    use nessa_conversation::application::ConversationService;
    use nessa_gateway_databases::infrastructure::{ProgramReader, RecordFiles};
    use nessa_gateway_databases::{reading::Reading, DatabaseTools};
    use nessa_gateway_machines::agents::application::HostEnvironment;
    use nessa_gateway_services::ServiceTools;

    use super::super::{
        leader::Leader,
        local_auth::{conversation_root, SystemClock},
        services::{self, BesideChats},
    };
    use super::{ProjectTools, Services};
    use crate::conversation::application::ChatServices;
    use crate::mcp_servers::application::BuiltInServer;

    fn databases(namespace: &Path) -> Option<Arc<Reading>> {
        let reader = ProgramReader::of_this_program()
            .inspect_err(|why| tracing::error!(%why, "databases can't be read this run"))
            .ok()?;
        let record = conversation_root(namespace).join("audit").join("databases");
        let record = RecordFiles::new(record, Arc::new(SystemClock));
        Some(Reading::new(Arc::new(reader), Arc::new(record)))
    }

    impl ProjectTools {
        pub(in crate::composition) async fn compose(
            namespace: &Path,
            host_environment: Arc<dyn HostEnvironment>,
        ) -> Self {
            Self {
                services: services::compose(namespace, host_environment).await,
                databases: databases(namespace),
            }
        }

        pub(in crate::composition) fn beside_chats(&self) -> Option<Arc<dyn ChatServices>> {
            let services = self.services.clone()?;
            Some(Arc::new(BesideChats(services)))
        }

        pub(in crate::composition) fn for_agents(&self) -> AgentsProjectTools {
            let services = self.services.clone();
            AgentsProjectTools {
                services: services.map(|kept| (ServiceTools::new(kept.clone()), kept)),
                databases: self.databases.clone().map(DatabaseTools::new),
            }
        }
    }

    pub(in crate::composition) struct AgentsProjectTools {
        services: Option<(Arc<ServiceTools>, Services)>,
        databases: Option<Arc<DatabaseTools>>,
    }

    impl AgentsProjectTools {
        pub(in crate::composition) fn built_in(&self) -> Vec<Arc<dyn BuiltInServer>> {
            let services = self.services.iter().map(|(tools, _)| tools.clone() as _);
            let databases = self.databases.iter().map(|tools| tools.clone() as _);
            services.chain(databases).collect()
        }

        pub(in crate::composition) fn attach(self, chats: &ConversationService, leader: &Leader) {
            if let Some((tools, services)) = self.services {
                tools.attach(chats.clone());
                let told = services::keep_told(services, chats.clone());
                leader.scheduler().spawn("services", Box::pin(told));
            }
            if let Some(tools) = self.databases {
                tools.attach(chats.clone());
            }
        }
    }
}
