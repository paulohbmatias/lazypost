use bytes::{BufMut, Bytes, BytesMut};

const PREFIX: usize = 5;

pub fn frame(message: &[u8]) -> Bytes {
    let mut framed = BytesMut::with_capacity(PREFIX + message.len());
    framed.put_u8(0);
    framed.put_u32(u32::try_from(message.len()).unwrap_or(u32::MAX));
    framed.put_slice(message);
    framed.freeze()
}

#[derive(Debug, Default)]
pub struct Unframer {
    pending: BytesMut,
}

impl Unframer {
    pub fn push(&mut self, bytes: &[u8]) {
        self.pending.extend_from_slice(bytes);
    }

    pub fn pop(&mut self) -> Option<Result<Bytes, String>> {
        if self.pending.len() < PREFIX {
            return None;
        }
        let length = u32::from_be_bytes([
            self.pending[1],
            self.pending[2],
            self.pending[3],
            self.pending[4],
        ]) as usize;
        if self.pending.len() < PREFIX + length {
            return None;
        }
        let compressed = self.pending[0] != 0;
        let message = self.pending.split_to(PREFIX + length).split_off(PREFIX);
        Some(if compressed {
            Err("the server sent a compressed message, which was not asked for".into())
        } else {
            Ok(message.freeze())
        })
    }
}

pub struct Status {
    pub code: u32,
    pub message: String,
}

impl Status {
    pub fn read(headers: &[(String, String)]) -> Option<Status> {
        let find = |wanted: &str| crate::http::headers::get(headers, wanted);
        Some(Status {
            code: find("grpc-status")?.trim().parse().unwrap_or(2),
            message: percent_decoded(find("grpc-message").unwrap_or_default()),
        })
    }

    pub fn name(&self) -> &'static str {
        const NAMES: [&str; 17] = [
            "OK",
            "CANCELLED",
            "UNKNOWN",
            "INVALID_ARGUMENT",
            "DEADLINE_EXCEEDED",
            "NOT_FOUND",
            "ALREADY_EXISTS",
            "PERMISSION_DENIED",
            "RESOURCE_EXHAUSTED",
            "FAILED_PRECONDITION",
            "ABORTED",
            "OUT_OF_RANGE",
            "UNIMPLEMENTED",
            "INTERNAL",
            "UNAVAILABLE",
            "DATA_LOSS",
            "UNAUTHENTICATED",
        ];
        NAMES.get(self.code as usize).unwrap_or(&"UNKNOWN")
    }

    pub fn http_status(&self) -> u16 {
        match self.code {
            0 => 200,
            1 => 499,
            3 | 9 | 11 => 400,
            4 => 504,
            5 => 404,
            6 | 10 => 409,
            7 => 403,
            8 => 429,
            12 => 501,
            14 => 503,
            16 => 401,
            _ => 500,
        }
    }
}

fn percent_decoded(text: &str) -> String {
    let encoded = text.replace('+', "%2B");
    url::form_urlencoded::parse(format!("m={encoded}").replace('&', "%26").as_bytes())
        .next()
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}
