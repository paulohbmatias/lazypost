use std::path::PathBuf;

use prost::Message as _;
use prost_reflect::{
    DescriptorPool, DynamicMessage, MessageDescriptor, MethodDescriptor, SerializeOptions,
};
use serde_json::{Map, Value as Json};

use crate::http::stream::StreamInput;

pub fn from_files(input: &StreamInput) -> Result<DescriptorPool, String> {
    let mut includes: Vec<PathBuf> = input.import_paths.clone();
    for proto in &input.protos {
        let parent = proto.parent().map(PathBuf::from).unwrap_or_default();
        if !includes.contains(&parent) {
            includes.push(parent);
        }
    }
    let files = protox::compile(&input.protos, &includes).map_err(|error| error.to_string())?;
    DescriptorPool::from_file_descriptor_set(files).map_err(|error| error.to_string())
}

pub fn find_method(
    pool: &DescriptorPool,
    service: &str,
    method: &str,
) -> Result<MethodDescriptor, String> {
    let found = pool.get_service_by_name(service).ok_or_else(|| {
        let known: Vec<String> = pool
            .services()
            .map(|service| service.full_name().to_string())
            .collect();
        format!(
            "service '{service}' not found, there is: {}",
            known.join(", ")
        )
    })?;
    let methods: Vec<MethodDescriptor> = found.methods().collect();
    methods
        .iter()
        .find(|candidate| candidate.name() == method)
        .cloned()
        .ok_or_else(|| {
            let known: Vec<&str> = methods.iter().map(MethodDescriptor::name).collect();
            format!(
                "{service} has no method '{method}', there is: {}",
                known.join(", ")
            )
        })
}

pub fn describe(pool: &DescriptorPool) -> Json {
    let stream = |is_stream: bool| if is_stream { "stream " } else { "" };
    let services: Map<String, Json> = pool
        .services()
        .map(|service| {
            let methods: Map<String, Json> = service
                .methods()
                .map(|method| {
                    let signature = format!(
                        "{}{} -> {}{}",
                        stream(method.is_client_streaming()),
                        method.input().full_name(),
                        stream(method.is_server_streaming()),
                        method.output().full_name()
                    );
                    (method.name().to_string(), Json::String(signature))
                })
                .collect();
            (service.full_name().to_string(), Json::Object(methods))
        })
        .collect();
    Json::Object(services)
}

pub fn encode(descriptor: MessageDescriptor, json: &str) -> Result<Vec<u8>, String> {
    let name = descriptor.full_name().to_string();
    let json = if json.trim().is_empty() { "{}" } else { json };
    let mut deserializer = serde_json::Deserializer::from_str(json);
    DynamicMessage::deserialize(descriptor, &mut deserializer)
        .and_then(|message| deserializer.end().map(|()| message.encode_to_vec()))
        .map_err(|error| format!("{name}: {error}"))
}

pub fn decode(descriptor: MessageDescriptor, bytes: &[u8]) -> Result<Json, String> {
    let name = descriptor.full_name().to_string();
    let message =
        DynamicMessage::decode(descriptor, bytes).map_err(|error| format!("{name}: {error}"))?;
    message
        .serialize_with_options(
            serde_json::value::Serializer,
            &SerializeOptions::new().skip_default_fields(false),
        )
        .map_err(|error| format!("{name}: {error}"))
}
