use crate::vars::VarMap;

pub const CONTENT_TYPE: &str = "Content-Type";
pub const AUTHORIZATION: &str = "Authorization";

pub fn set_in_map(map: &mut VarMap, name: &str, value: String) {
    if let Some(existing) = map
        .keys()
        .find(|key| key.eq_ignore_ascii_case(name))
        .cloned()
    {
        map.shift_remove(&existing);
    }
    map.insert(name.to_string(), value);
}

pub fn contains(headers: &[(String, String)], name: &str) -> bool {
    headers
        .iter()
        .any(|(key, _)| key.eq_ignore_ascii_case(name))
}

pub fn get<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

pub fn ensure(headers: &mut Vec<(String, String)>, name: &str, value: &str) {
    if !contains(headers, name) {
        headers.push((name.to_string(), value.to_string()));
    }
}

pub fn to_object(headers: &[(String, String)]) -> serde_json::Map<String, serde_json::Value> {
    let mut object = serde_json::Map::new();
    for (name, value) in headers {
        let existing = object.keys().find(|key| key.eq_ignore_ascii_case(name)).cloned();
        match existing {
            Some(key) => {
                let joined = format!("{}, {value}", object[&key].as_str().unwrap_or_default());
                object.insert(key, joined.into());
            }
            None => {
                object.insert(name.clone(), value.clone().into());
            }
        }
    }
    object
}
