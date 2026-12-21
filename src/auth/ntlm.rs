use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};
use md4::{Digest, Md4};
use md5::Md5;

use super::support::value;
use super::Params;

const SIGNATURE: &[u8; 8] = b"NTLMSSP\0";
const NEGOTIATE_UNICODE: u32 = 0x0000_0001;
const REQUEST_TARGET: u32 = 0x0000_0004;
const NEGOTIATE_NTLM: u32 = 0x0000_0200;
const ALWAYS_SIGN: u32 = 0x0000_8000;
const EXTENDED_SESSION_SECURITY: u32 = 0x0008_0000;
const NEGOTIATE_TARGET_INFO: u32 = 0x0080_0000;
const NEGOTIATE_128: u32 = 0x2000_0000;
const NEGOTIATE_56: u32 = 0x8000_0000;
const CLIENT_FLAGS: u32 = NEGOTIATE_UNICODE
    | REQUEST_TARGET
    | NEGOTIATE_NTLM
    | ALWAYS_SIGN
    | EXTENDED_SESSION_SECURITY
    | NEGOTIATE_TARGET_INFO
    | NEGOTIATE_128
    | NEGOTIATE_56;
const AV_EOL: u16 = 0;
const AV_TIMESTAMP: u16 = 7;
const SCHEME: &str = "NTLM";
const UNIX_TO_FILETIME_SECONDS: u64 = 11_644_473_600;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    flags: u32,
    server_challenge: [u8; 8],
    target_info: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    user: String,
    domain: String,
    password: String,
    workstation: String,
}

impl Credentials {
    pub fn from_params(params: &Params) -> Credentials {
        let raw_user = value(params, "username").unwrap_or_default();
        let (domain_in_user, user) = match raw_user.split_once('\\') {
            Some((domain, user)) => (Some(domain), user),
            None => (None, raw_user),
        };
        Credentials {
            user: user.to_string(),
            domain: value(params, "domain")
                .or(domain_in_user)
                .unwrap_or_default()
                .to_string(),
            password: value(params, "password").unwrap_or_default().to_string(),
            workstation: value(params, "workstation").unwrap_or_default().to_string(),
        }
    }
}

pub fn negotiate_header() -> String {
    let mut message = Vec::with_capacity(32);
    message.extend_from_slice(SIGNATURE);
    message.extend_from_slice(&1u32.to_le_bytes());
    message.extend_from_slice(&CLIENT_FLAGS.to_le_bytes());
    message.extend_from_slice(&[0; 16]);
    format!("{SCHEME} {}", STANDARD.encode(message))
}

pub fn parse_challenge(header: &str) -> Option<Challenge> {
    let (scheme, token) = header.trim().split_once(' ')?;
    if !scheme.eq_ignore_ascii_case(SCHEME) {
        return None;
    }
    let bytes = STANDARD.decode(token.trim()).ok()?;
    if bytes.len() < 32 || &bytes[..8] != SIGNATURE || read_u32(&bytes, 8)? != 2 {
        return None;
    }
    let flags = read_u32(&bytes, 20)?;
    let server_challenge = bytes.get(24..32)?.try_into().ok()?;
    let target_info = if bytes.len() >= 48 {
        let length = usize::from(read_u16(&bytes, 40)?);
        let offset = read_u32(&bytes, 44)? as usize;
        bytes.get(offset..offset + length)?.to_vec()
    } else {
        Vec::new()
    };
    Some(Challenge {
        flags,
        server_challenge,
        target_info,
    })
}

pub fn authenticate_header(credentials: &Credentials, challenge: &Challenge) -> String {
    let mut client_challenge = [0u8; 8];
    let _ = getrandom::fill(&mut client_challenge);
    let message = authenticate(credentials, challenge, client_challenge, now_filetime());
    format!("{SCHEME} {}", STANDARD.encode(message))
}

fn authenticate(
    credentials: &Credentials,
    challenge: &Challenge,
    client_challenge: [u8; 8],
    fallback_time: u64,
) -> Vec<u8> {
    let key = ntowf_v2(credentials);
    let server_time = av_timestamp(&challenge.target_info);
    let time = server_time.unwrap_or(fallback_time);
    let (nt, lm) = responses(&key, challenge, client_challenge, time);
    let lm = if server_time.is_some() {
        vec![0; 24]
    } else {
        lm
    };
    let domain = utf16(&credentials.domain);
    let user = utf16(&credentials.user);
    let workstation = utf16(&credentials.workstation);
    let flags = (challenge.flags & CLIENT_FLAGS) | NEGOTIATE_UNICODE | NEGOTIATE_NTLM;

    let header_len = 64u32;
    let mut payload = Vec::new();
    let mut fields = Vec::new();
    for part in [&lm, &nt, &domain, &user, &workstation, &Vec::new()] {
        fields.push((part.len() as u16, header_len + payload.len() as u32));
        payload.extend_from_slice(part);
    }
    let mut message = Vec::with_capacity(64 + payload.len());
    message.extend_from_slice(SIGNATURE);
    message.extend_from_slice(&3u32.to_le_bytes());
    for (length, offset) in fields {
        message.extend_from_slice(&length.to_le_bytes());
        message.extend_from_slice(&length.to_le_bytes());
        message.extend_from_slice(&offset.to_le_bytes());
    }
    message.extend_from_slice(&flags.to_le_bytes());
    message.extend_from_slice(&payload);
    message
}

fn ntowf_v2(credentials: &Credentials) -> [u8; 16] {
    let nt_hash: [u8; 16] = Md4::digest(utf16(&credentials.password)).into();
    let identity = format!("{}{}", credentials.user.to_uppercase(), credentials.domain);
    hmac_md5(&nt_hash, &[&utf16(&identity)])
}

fn responses(
    key: &[u8; 16],
    challenge: &Challenge,
    client_challenge: [u8; 8],
    time: u64,
) -> (Vec<u8>, Vec<u8>) {
    let mut blob = vec![1, 1, 0, 0, 0, 0, 0, 0];
    blob.extend_from_slice(&time.to_le_bytes());
    blob.extend_from_slice(&client_challenge);
    blob.extend_from_slice(&[0; 4]);
    blob.extend_from_slice(&challenge.target_info);
    blob.extend_from_slice(&[0; 4]);
    let proof = hmac_md5(key, &[&challenge.server_challenge, &blob]);
    let mut nt = proof.to_vec();
    nt.extend_from_slice(&blob);
    let mut lm = hmac_md5(key, &[&challenge.server_challenge, &client_challenge]).to_vec();
    lm.extend_from_slice(&client_challenge);
    (nt, lm)
}

fn av_timestamp(target_info: &[u8]) -> Option<u64> {
    let mut offset = 0;
    while offset + 4 <= target_info.len() {
        let id = read_u16(target_info, offset)?;
        let length = usize::from(read_u16(target_info, offset + 2)?);
        let value = target_info.get(offset + 4..offset + 4 + length)?;
        if id == AV_EOL {
            return None;
        }
        if id == AV_TIMESTAMP && length == 8 {
            return Some(u64::from_le_bytes(value.try_into().ok()?));
        }
        offset += 4 + length;
    }
    None
}

fn hmac_md5(key: &[u8], parts: &[&[u8]]) -> [u8; 16] {
    let mut mac = <Hmac<Md5> as KeyInit>::new_from_slice(key).expect("HMAC accepts any key length");
    for part in parts {
        mac.update(part);
    }
    mac.finalize().into_bytes().into()
}

fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

fn now_filetime() -> u64 {
    let since_epoch = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (since_epoch.as_secs() + UNIX_TO_FILETIME_SECONDS) * 10_000_000
        + u64::from(since_epoch.subsec_nanos() / 100)
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    Some(u16::from_le_bytes(
        bytes.get(offset..offset + 2)?.try_into().ok()?,
    ))
}

fn read_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

#[cfg(test)]
pub fn verify(header: &str, password: &str, challenge: &Challenge) -> Option<String> {
    let token = header.strip_prefix("NTLM ")?;
    let bytes = STANDARD.decode(token).ok()?;
    if &bytes[..8] != SIGNATURE || read_u32(&bytes, 8)? != 3 {
        return None;
    }
    let field = |index: usize| -> Option<Vec<u8>> {
        let base = 12 + index * 8;
        let length = usize::from(read_u16(&bytes, base)?);
        let offset = read_u32(&bytes, base + 4)? as usize;
        bytes.get(offset..offset + length).map(<[u8]>::to_vec)
    };
    let decode = |raw: Vec<u8>| {
        String::from_utf16(
            &raw.chunks(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect::<Vec<_>>(),
        )
        .ok()
    };
    let nt = field(1)?;
    let domain = decode(field(2)?)?;
    let user = decode(field(3)?)?;
    let credentials = Credentials {
        user: user.clone(),
        domain: domain.clone(),
        password: password.to_string(),
        workstation: String::new(),
    };
    let key = ntowf_v2(&credentials);
    let blob = &nt[16..];
    let expected = hmac_md5(&key, &[&challenge.server_challenge, blob]);
    (expected[..] == nt[..16]).then(|| format!("{domain}\\{user}"))
}

#[cfg(test)]
pub fn challenge_header(server_challenge: [u8; 8], target_info: &[u8]) -> (String, Challenge) {
    let mut message = Vec::new();
    message.extend_from_slice(SIGNATURE);
    message.extend_from_slice(&2u32.to_le_bytes());
    message.extend_from_slice(&[0, 0, 0, 0, 48, 0, 0, 0]);
    let flags = CLIENT_FLAGS;
    message.extend_from_slice(&flags.to_le_bytes());
    message.extend_from_slice(&server_challenge);
    message.extend_from_slice(&[0; 8]);
    let length = target_info.len() as u16;
    message.extend_from_slice(&length.to_le_bytes());
    message.extend_from_slice(&length.to_le_bytes());
    message.extend_from_slice(&48u32.to_le_bytes());
    message.extend_from_slice(target_info);
    let challenge = Challenge {
        flags,
        server_challenge,
        target_info: target_info.to_vec(),
    };
    (format!("NTLM {}", STANDARD.encode(message)), challenge)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec_credentials() -> Credentials {
        Credentials {
            user: "User".into(),
            domain: "Domain".into(),
            password: "Password".into(),
            workstation: "COMPUTER".into(),
        }
    }

    fn spec_target_info() -> Vec<u8> {
        let mut info = Vec::new();
        for (id, text) in [(2u16, "Domain"), (1u16, "Server")] {
            let value = utf16(text);
            info.extend_from_slice(&id.to_le_bytes());
            info.extend_from_slice(&(value.len() as u16).to_le_bytes());
            info.extend_from_slice(&value);
        }
        info.extend_from_slice(&[0; 4]);
        info
    }

    fn spec_challenge() -> Challenge {
        Challenge {
            flags: CLIENT_FLAGS,
            server_challenge: [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef],
            target_info: spec_target_info(),
        }
    }

    #[test]
    fn matches_the_ms_nlmp_ntlmv2_test_vectors() {
        let key = ntowf_v2(&spec_credentials());
        assert_eq!(hex::encode(key), "0c868a403bfd7a93a3001ef22ef02e3f");
        let (nt, lm) = responses(&key, &spec_challenge(), [0xaa; 8], 0);
        assert_eq!(hex::encode(&nt[..16]), "68cd0ab851e51c96aabc927bebef6a1c");
        assert_eq!(
            hex::encode(&lm),
            "86c35097ac9cec102554764a57cccc19aaaaaaaaaaaaaaaa"
        );
    }

    #[test]
    fn parses_a_challenge_and_builds_a_verifiable_answer() {
        let (header, expected) = challenge_header([7; 8], &spec_target_info());
        let challenge = parse_challenge(&header).unwrap();
        assert_eq!(challenge, expected);
        assert!(parse_challenge("Negotiate abc").is_none());
        let mut params = Params::new();
        params.insert("username".into(), "CORP\\maria".into());
        params.insert("password".into(), "s3cret".into());
        let credentials = Credentials::from_params(&params);
        let answer = authenticate_header(&credentials, &challenge);
        assert_eq!(
            verify(&answer, "s3cret", &challenge).as_deref(),
            Some("CORP\\maria")
        );
        assert!(verify(&answer, "wrong", &challenge).is_none());
    }

    #[test]
    fn negotiate_message_is_a_type_one_message() {
        let header = negotiate_header();
        let bytes = STANDARD
            .decode(header.strip_prefix("NTLM ").unwrap())
            .unwrap();
        assert_eq!(&bytes[..8], SIGNATURE);
        assert_eq!(read_u32(&bytes, 8), Some(1));
        assert_eq!(read_u32(&bytes, 12), Some(CLIENT_FLAGS));
    }

    #[test]
    fn uses_the_server_timestamp_and_blank_lm_when_present() {
        let mut info = Vec::new();
        info.extend_from_slice(&AV_TIMESTAMP.to_le_bytes());
        info.extend_from_slice(&8u16.to_le_bytes());
        info.extend_from_slice(&42u64.to_le_bytes());
        info.extend_from_slice(&[0; 4]);
        assert_eq!(av_timestamp(&info), Some(42));
        let challenge = Challenge {
            flags: CLIENT_FLAGS,
            server_challenge: [1; 8],
            target_info: info,
        };
        let message = authenticate(&spec_credentials(), &challenge, [2; 8], 99);
        let lm_offset = read_u32(&message, 16).unwrap() as usize;
        assert_eq!(&message[lm_offset..lm_offset + 24], &[0; 24]);
        let nt_offset = read_u32(&message, 24).unwrap() as usize;
        assert_eq!(
            &message[nt_offset + 24..nt_offset + 32],
            &42u64.to_le_bytes()
        );
    }
}
