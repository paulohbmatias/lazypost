use super::quote::double as q;
use super::snippet::{Content, Snippet};

pub fn render(snippet: &Snippet) -> String {
    let mut imports = vec!["fmt", "io", "net/http"];
    let mut setup = Vec::new();
    let mut form_header = false;
    let check = "\tif err != nil {\n\t\tpanic(err)\n\t}";
    let reader = match &snippet.content {
        Content::None => "nil",
        Content::Text(text) => {
            imports.push("strings");
            setup.push(format!("\tbody := strings.NewReader({})", q(text)));
            "body"
        }
        Content::File(path) => {
            imports.push("os");
            setup.push(format!("\tbody, err := os.Open({})", q(path)));
            setup.push(check.into());
            setup.push("\tdefer body.Close()".into());
            "body"
        }
        Content::Form(fields) => {
            form_header = true;
            imports.extend(["bytes", "mime/multipart"]);
            setup.push("\tbody := &bytes.Buffer{}".into());
            setup.push("\tform := multipart.NewWriter(body)".into());
            for field in fields {
                if !field.is_file {
                    setup.push(format!(
                        "\tform.WriteField({}, {})",
                        q(&field.name),
                        q(&field.value)
                    ));
                    continue;
                }
                if !imports.contains(&"os") {
                    imports.extend(["os", "path/filepath"]);
                    setup.push(
                        "\tattach := func(name, path string) {\n\t\tfile, err := os.Open(path)\n\t\tif err != nil {\n\t\t\tpanic(err)\n\t\t}\n\t\tdefer file.Close()\n\t\tpart, err := form.CreateFormFile(name, filepath.Base(path))\n\t\tif err != nil {\n\t\t\tpanic(err)\n\t\t}\n\t\tio.Copy(part, file)\n\t}"
                            .into(),
                    );
                }
                setup.push(format!("\tattach({}, {})", q(&field.name), q(&field.value)));
            }
            setup.push("\tform.Close()".into());
            "body"
        }
    };
    imports.sort_unstable();
    let mut out = vec!["package main".to_string(), String::new(), "import (".into()];
    out.extend(imports.iter().map(|name| format!("\t\"{name}\"")));
    out.extend([")".into(), String::new(), "func main() {".into()]);
    out.extend(setup);
    out.push(format!(
        "\trequest, err := http.NewRequest({}, {}, {reader})",
        q(&snippet.method),
        q(&snippet.url)
    ));
    out.push(check.into());
    for (name, value) in &snippet.headers {
        out.push(format!("\trequest.Header.Set({}, {})", q(name), q(value)));
    }
    if form_header {
        out.push("\trequest.Header.Set(\"Content-Type\", form.FormDataContentType())".into());
    }
    out.push("\tresponse, err := http.DefaultClient.Do(request)".into());
    out.push(check.into());
    out.push("\tdefer response.Body.Close()".into());
    out.push("\ttext, err := io.ReadAll(response.Body)".into());
    out.push(check.into());
    out.push("\tfmt.Println(response.StatusCode)".into());
    out.push("\tfmt.Println(string(text))".into());
    out.push("}".into());
    out.join("\n")
}
