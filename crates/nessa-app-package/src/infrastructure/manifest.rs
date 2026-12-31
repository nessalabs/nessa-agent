use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    marker::PhantomData,
};

use nessa_types::app_identity::ExtensionAppId;
use nessa_types::app_rights::PluginRight;
use serde::{
    de::{value::MapAccessDeserializer, MapAccess, Visitor},
    Deserialize, Deserializer, Serialize,
};

use sha2::{Digest, Sha256};

use super::named_once::{NamedOnce, Plain};
use crate::domain::command::CommandDeclaration;
use crate::domain::lent_tool::{validate_tools, InputDeclaration, LentTool, ToolDeclaration};
use crate::domain::static_package::{self, AssetDeclaration, ManifestDeclarations};
use crate::domain::view::ViewDeclaration;
use crate::{PackageError, PackageManifest, ServerRuntime, VerifiedPackage, MAX_MANIFEST_BYTES};

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    schema_version: u32,
    app_id: String,
    package_version: String,
    entrypoint: String,
    icon: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    server: Option<Object<Server>>,
    requested_capabilities: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    desktop: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    views: Option<Vec<Object<View>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    commands: Option<Vec<Object<Command>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<Object<Tool>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    assets: Vec<Object<Asset>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Server {
    entry: String,
    runtime: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asset {
    path: String,
    size_bytes: u64,
    sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct View {
    id: String,
    title: String,
    places: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opens: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<Object<Tool>>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Tool {
    name: String,
    description: String,
    #[serde(default, skip_serializing_if = "NamedOnce::is_empty")]
    input: NamedOnce<Object<ToolInput>>,
    call: Object<ToolCall>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ToolInput {
    #[serde(rename = "type")]
    kind: String,
    description: String,
    #[serde(default)]
    optional: bool,
    #[serde(rename = "as", default, skip_serializing_if = "Option::is_none")]
    sent_as: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ToolCall {
    method: String,
    #[serde(default, skip_serializing_if = "NamedOnce::is_empty")]
    params: NamedOnce<Plain>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<String>,
}

pub fn declared_tools(json: &str) -> Result<Vec<LentTool>, PackageError> {
    let declared: Vec<Object<Tool>> =
        serde_json::from_str(json).map_err(|_| PackageError::InvalidTools)?;
    let declared = declared.into_iter().map(|Object(tool)| tool.into());
    validate_tools(declared.collect(), &mut BTreeSet::new())
}

impl From<Tool> for ToolDeclaration {
    fn from(tool: Tool) -> Self {
        let Object(call) = tool.call;
        Self {
            name: tool.name,
            description: tool.description,
            input: tool
                .input
                .0
                .into_iter()
                .map(|(name, Object(input))| {
                    let declared = InputDeclaration {
                        kind: input.kind,
                        description: input.description,
                        optional: input.optional,
                        sent_as: input.sent_as,
                    };
                    (name, declared)
                })
                .collect(),
            method: call.method,
            fixed: call
                .params
                .0
                .into_iter()
                .map(|(name, Plain(value))| (name, value.to_string()))
                .collect(),
            at: call.at,
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Command {
    id: String,
    title: String,
    on: Vec<String>,
    view: String,
}

#[derive(Serialize)]
#[serde(transparent)]
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ObjectVisitor<T> {
            type Value = Object<T>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                T::deserialize(MapAccessDeserializer::new(map)).map(Object)
            }
        }

        deserializer.deserialize_map(ObjectVisitor(PhantomData))
    }
}

const SCHEMA_VERSION: u32 = 1;
const STARTER_ENTRYPOINT: &str = "index.html";
const STARTER_HTML: &[u8] = b"<!doctype html>\n<html lang=\"en\">\n<meta charset=\"utf-8\">\n<title>Nessa app</title>\n<h1>Nessa app</h1>\n</html>\n";
const STARTER_ICON: &str = "icon.png";
const STARTER_ICON_PNG: &[u8] = include_bytes!("starter-icon.png");

const SERVER_STARTER_HTML: &[u8] = include_bytes!("server-starter/index.html");
const SERVER_STARTER_ENTRY: &str = "server/main.mjs";
const SERVER_STARTER_MAIN: &[u8] = include_bytes!("server-starter/main.mjs");
const SERVER_STARTER_CAPABILITIES: [&str; 1] = [PluginRight::SessionsChange.as_str()];

pub fn scaffold_package(
    app_id: String,
    package_version: String,
    server: Option<ServerRuntime>,
) -> Result<VerifiedPackage, PackageError> {
    scaffold(app_id, package_version, server, STARTER_HTML)
}

pub fn scaffold_page_package(
    app_id: String,
    package_version: String,
    page: &[u8],
) -> Result<VerifiedPackage, PackageError> {
    scaffold(app_id, package_version, None, page)
}

fn scaffold(
    app_id: String,
    package_version: String,
    server: Option<ServerRuntime>,
    page: &[u8],
) -> Result<VerifiedPackage, PackageError> {
    let mut files: Vec<(&str, &[u8])> = vec![(STARTER_ICON, STARTER_ICON_PNG)];
    match server {
        None => files.push((STARTER_ENTRYPOINT, page)),
        Some(_) => {
            files.push((STARTER_ENTRYPOINT, SERVER_STARTER_HTML));
            files.push((SERVER_STARTER_ENTRY, SERVER_STARTER_MAIN));
        }
    }
    let manifest = Manifest {
        schema_version: SCHEMA_VERSION,
        app_id,
        package_version,
        entrypoint: STARTER_ENTRYPOINT.to_owned(),
        icon: Some(STARTER_ICON.to_owned()),
        server: server.map(|runtime| {
            Object(Server {
                entry: SERVER_STARTER_ENTRY.to_owned(),
                runtime: runtime.as_str().to_owned(),
            })
        }),
        requested_capabilities: match server {
            None => Vec::new(),
            Some(_) => SERVER_STARTER_CAPABILITIES
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
        },
        desktop: None,
        views: None,
        commands: None,
        tools: None,
        source: None,
        assets: files
            .iter()
            .map(|(path, bytes)| {
                Object(Asset {
                    path: (*path).to_owned(),
                    size_bytes: bytes.len() as u64,
                    sha256: hex::encode(Sha256::digest(bytes)),
                })
            })
            .collect(),
    };
    let json = serde_json::to_vec(&manifest).map_err(|_| PackageError::MalformedManifest)?;
    verify_package(
        json,
        files
            .into_iter()
            .map(|(path, bytes)| (path.to_owned(), bytes.to_vec()))
            .collect(),
    )
}

pub fn verify_package(
    manifest: Vec<u8>,
    assets: BTreeMap<String, Vec<u8>>,
) -> Result<VerifiedPackage, PackageError> {
    parse_manifest(manifest)?.verify_held(assets)
}

pub fn parse_manifest(manifest: Vec<u8>) -> Result<PackageManifest, PackageError> {
    if manifest.len() > MAX_MANIFEST_BYTES {
        return Err(PackageError::ManifestTooLarge);
    }
    let Object(input): Object<Manifest> =
        serde_json::from_slice(&manifest).map_err(|_| PackageError::MalformedManifest)?;
    if input.schema_version != SCHEMA_VERSION {
        return Err(PackageError::UnsupportedVersion(input.schema_version));
    }
    let app_id = ExtensionAppId::new(input.app_id).map_err(PackageError::InvalidAppId)?;
    let declarations = input
        .assets
        .into_iter()
        .map(|Object(asset)| {
            let mut sha256 = [0; 32];
            if asset.sha256.bytes().any(|byte| byte.is_ascii_uppercase()) {
                return Err(PackageError::InvalidDigest);
            }
            hex::decode_to_slice(asset.sha256, &mut sha256)
                .map_err(|_| PackageError::InvalidDigest)?;
            Ok(AssetDeclaration {
                path: asset.path,
                size_bytes: asset.size_bytes,
                sha256,
            })
        })
        .collect::<Result<_, _>>()?;
    static_package::validate_declarations(
        ManifestDeclarations {
            app_id,
            package_version: input.package_version,
            entrypoint: input.entrypoint,
            icon: input.icon,
            server: input
                .server
                .map(|Object(server)| (server.entry, server.runtime)),
            requested_capabilities: input.requested_capabilities,
            desktop: input.desktop.unwrap_or_default(),
            views: input.views.map(|views| {
                views
                    .into_iter()
                    .map(|Object(view)| ViewDeclaration {
                        id: view.id,
                        title: view.title,
                        places: view.places,
                        opens: view.opens,
                        tools: view.tools.map(|tools| {
                            tools.into_iter().map(|Object(tool)| tool.into()).collect()
                        }),
                    })
                    .collect()
            }),
            commands: input.commands.map(|commands| {
                commands
                    .into_iter()
                    .map(|Object(command)| CommandDeclaration {
                        id: command.id,
                        title: command.title,
                        on: command.on,
                        view: command.view,
                    })
                    .collect()
            }),
            tools: input
                .tools
                .map(|tools| tools.into_iter().map(|Object(tool)| tool.into()).collect()),
            source: input.source,
            assets: declarations,
        },
        manifest,
    )
}
