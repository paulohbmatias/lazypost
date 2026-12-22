use std::process::{Command, Stdio};

const OPENERS: &[(&str, &[&str])] = if cfg!(windows) {
    &[("rundll32", &["url.dll,FileProtocolHandler"])]
} else if cfg!(target_os = "macos") {
    &[("open", &[])]
} else {
    &[
        ("wslview", &[]),
        ("xdg-open", &[]),
        (
            "/mnt/c/Windows/System32/rundll32.exe",
            &["url.dll,FileProtocolHandler"],
        ),
    ]
};

pub fn open(address: &str) -> bool {
    let supported =
        url::Url::parse(address).is_ok_and(|url| matches!(url.scheme(), "http" | "https" | "file"));
    supported
        && OPENERS.iter().any(|(program, arguments)| {
            Command::new(program)
                .args(*arguments)
                .arg(address)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok()
        })
}
