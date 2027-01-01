use std::sync::Arc;

use nessa_gateway_apis::Looking;
use nessa_gateway_databases::reading::Reading;
use nessa_gateway_services::FoundServers;
use nessa_services::application::Services;

#[derive(Clone, Default)]
pub(crate) struct ProjectTools {
    pub(crate) services: Option<Services>,
    pub(crate) databases: Option<Arc<Reading>>,
    pub(crate) apis: Option<Arc<Looking>>,
    pub(crate) found_servers: Option<Arc<FoundServers>>,
}

#[cfg(unix)]
mod for_agents {
    use std::path::Path;
    use std::sync::Arc;

    use nessa_conversation::application::ConversationService;
    use nessa_gateway_databases::infrastructure::by_this_program;
    use nessa_gateway_databases::DatabaseTools;
    use nessa_gateway_machines::agents::application::HostEnvironment;
    use nessa_gateway_services::{keep_told, BesideChats, ServiceTools};

    use super::super::{
        leader::Leader,
        local_auth::{conversation_root, SystemClock},
        mcp_servers::server_environment,
        startup_capture::StartupSearchPath,
    };
    use super::{ProjectTools, Services};
    use crate::conversation::application::ChatServices;
    use crate::mcp_servers::application::BuiltInServer;

    impl ProjectTools {
        pub(in crate::composition) async fn compose(
            namespace: &Path,
            host_environment: Arc<dyn HostEnvironment>,
        ) -> Self {
            let environment = server_environment(|key| std::env::var_os(key));
            let environment = environment.into_iter().collect();
            let search_path = StartupSearchPath::of(host_environment, std::env::var_os("PATH"));
            let services = nessa_services_host::open(namespace, environment, search_path).await;
            let record = conversation_root(namespace).join("audit").join("databases");
            Self {
                services,
                databases: by_this_program(record, Arc::new(SystemClock)),
                apis: nessa_gateway_apis::infrastructure::by_this_program(),
                found_servers: nessa_gateway_services::infrastructure::by_this_program(),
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
                let told = keep_told(services, chats.clone());
                leader.scheduler().spawn("services", Box::pin(told));
            }
            if let Some(tools) = self.databases {
                tools.attach(chats.clone());
            }
        }
    }
}
