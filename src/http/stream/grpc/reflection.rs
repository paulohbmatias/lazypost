use std::collections::{BTreeSet, HashMap};

use prost::Message as _;
use prost_reflect::DescriptorPool;
use prost_types::FileDescriptorProto;
use serde_json::{json, Value as Json};

use super::call::{Channel, Failure};
use super::schema;

const SOURCE: &str = include_str!("reflection.proto");
const PACKAGES: [&str; 2] = ["grpc.reflection.v1", "grpc.reflection.v1alpha"];
const WELL_KNOWN: &str = "google/protobuf/";
const MAX_FILES: usize = 1_000;

struct Reflection<'a> {
    channel: &'a Channel<'a>,
    package: &'static str,
    pool: DescriptorPool,
}

fn protocol(package: &str) -> Result<DescriptorPool, String> {
    let file = protox::Compiler::with_file_resolver(Embedded(SOURCE.replace("PACKAGE", package)))
        .include_imports(true)
        .open_file("reflection.proto")
        .map_err(|error| error.to_string())?
        .file_descriptor_set();
    DescriptorPool::from_file_descriptor_set(file).map_err(|error| error.to_string())
}

struct Embedded(String);

impl protox::file::FileResolver for Embedded {
    fn open_file(&self, name: &str) -> Result<protox::file::File, protox::Error> {
        protox::file::File::from_source(name, &self.0)
    }
}

pub async fn discover(
    channel: &Channel<'_>,
    service: Option<&str>,
) -> Result<DescriptorPool, String> {
    let mut failure = String::new();
    for package in PACKAGES {
        let reflection = Reflection {
            channel,
            package,
            pool: protocol(package)?,
        };
        match reflection.load(service).await {
            Ok(pool) => return Ok(pool),
            Err(Failure::Unreachable(error)) => return Err(error),
            Err(Failure::Refused(error)) => failure = error,
        }
    }
    Err(format!(
        "the server does not describe its services ({failure}): set grpc.protos in the request"
    ))
}

impl Reflection<'_> {
    async fn ask(&self, question: Json) -> Result<Json, Failure> {
        let service = format!("{}.ServerReflection", self.package);
        let method = schema::find_method(&self.pool, &service, "ServerReflectionInfo")?;
        let request = schema::encode(method.input(), &question.to_string())?;
        let path = format!("/{service}/ServerReflectionInfo");
        let reply = self.channel.ask(&path, &request).await?;
        let answer = schema::decode(method.output(), &reply)?;
        match answer.get("errorResponse") {
            Some(error) if !error.is_null() => Err(error["errorMessage"]
                .as_str()
                .unwrap_or("reflection failed")
                .to_string()
                .into()),
            _ => Ok(answer),
        }
    }

    async fn files(&self, question: Json) -> Result<Vec<FileDescriptorProto>, Failure> {
        use base64::engine::general_purpose::STANDARD;
        use base64::Engine;
        let answer = self.ask(question).await?;
        answer["fileDescriptorResponse"]["fileDescriptorProto"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Json::as_str)
            .map(|text| {
                let bytes = STANDARD.decode(text).map_err(|error| error.to_string())?;
                FileDescriptorProto::decode(bytes.as_slice())
                    .map_err(|error| Failure::Refused(error.to_string()))
            })
            .collect()
    }

    async fn services(&self) -> Result<Vec<String>, Failure> {
        let answer = self.ask(json!({ "listServices": "*" })).await?;
        Ok(answer["listServicesResponse"]["service"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|service| service["name"].as_str())
            .filter(|name| !PACKAGES.iter().any(|package| name.starts_with(package)))
            .map(str::to_string)
            .collect())
    }

    async fn load(&self, service: Option<&str>) -> Result<DescriptorPool, Failure> {
        let services = match service {
            Some(service) => vec![service.to_string()],
            None => self.services().await?,
        };
        let mut files: HashMap<String, FileDescriptorProto> = HashMap::new();
        let mut wanted: BTreeSet<String> = BTreeSet::new();
        for service in services {
            let found = self
                .files(json!({ "fileContainingSymbol": service }))
                .await?;
            keep(&mut files, &mut wanted, found);
        }
        while let Some(name) = wanted.pop_first() {
            if files.contains_key(&name) || files.len() >= MAX_FILES {
                continue;
            }
            if name.starts_with(WELL_KNOWN) {
                continue;
            }
            let found = self.files(json!({ "fileByFilename": name })).await?;
            keep(&mut files, &mut wanted, found);
        }
        let mut pool = DescriptorPool::global();
        let missing: Vec<FileDescriptorProto> = files
            .into_values()
            .filter(|file| pool.get_file_by_name(file.name()).is_none())
            .collect();
        pool.add_file_descriptor_protos(missing)
            .map_err(|error| error.to_string())?;
        Ok(pool)
    }
}

fn keep(
    files: &mut HashMap<String, FileDescriptorProto>,
    wanted: &mut BTreeSet<String>,
    found: Vec<FileDescriptorProto>,
) {
    for file in found {
        wanted.extend(file.dependency.iter().cloned());
        files.insert(file.name().to_string(), file);
    }
}
