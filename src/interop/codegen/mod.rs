mod csharp;
mod go;
mod java;
mod javascript;
mod php;
mod python;
mod quote;
mod ruby;
mod rust;
mod shell;
mod snippet;
#[cfg(test)]
mod tests;

use self::snippet::Snippet;
use super::curl::to_curl;
use crate::http::ResolvedRequest;
use crate::workspace::Protocol;

pub struct Language {
    pub id: &'static str,
    pub label: &'static str,
    render: fn(&Snippet) -> String,
}

const CURL: &str = "curl";

pub const LANGUAGES: &[Language] = &[
    language(CURL, "curl", |_| String::new()),
    language("httpie", "HTTPie", shell::httpie),
    language("powershell", "PowerShell 7", shell::powershell),
    language("python", "Python (requests)", python::render),
    language("javascript", "JavaScript (fetch)", javascript::fetch),
    language("axios", "JavaScript (axios)", javascript::axios),
    language("go", "Go (net/http)", go::render),
    language("java", "Java (OkHttp)", java::render),
    language("csharp", "C# (HttpClient)", csharp::render),
    language("php", "PHP (cURL)", php::render),
    language("ruby", "Ruby (Net::HTTP)", ruby::render),
    language("rust", "Rust (reqwest)", rust::render),
];

const fn language(
    id: &'static str,
    label: &'static str,
    render: fn(&Snippet) -> String,
) -> Language {
    Language { id, label, render }
}

pub struct Code {
    pub text: String,
    pub warnings: Vec<String>,
}

impl Language {
    pub fn find(name: &str) -> Result<&'static Language, String> {
        let name = name.trim().to_lowercase();
        let name = match name.as_str() {
            "js" | "node" | "fetch" => "javascript",
            "py" | "requests" => "python",
            "cs" | "c#" | "dotnet" => "csharp",
            "golang" => "go",
            "rs" | "reqwest" => "rust",
            "rb" => "ruby",
            "ps" | "pwsh" => "powershell",
            "http" => "httpie",
            other => other,
        };
        LANGUAGES
            .iter()
            .find(|language| language.id == name)
            .ok_or_else(|| {
                let known: Vec<&str> = LANGUAGES.iter().map(|language| language.id).collect();
                format!("unknown language '{name}': use {}", known.join(", "))
            })
    }

    pub fn generate(&self, request: &ResolvedRequest) -> Code {
        let mut code = self.code_for(request);
        if request.protocol() != Protocol::Http {
            code.warnings
                .push("this only covers plain HTTP, not the stream".into());
        }
        code
    }

    fn code_for(&self, request: &ResolvedRequest) -> Code {
        if self.id == CURL {
            return Code {
                text: to_curl(request),
                warnings: Vec::new(),
            };
        }
        let snippet = Snippet::new(request);
        Code {
            text: (self.render)(&snippet),
            warnings: snippet.warnings,
        }
    }
}
