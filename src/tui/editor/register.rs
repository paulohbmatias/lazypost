pub trait Host {
    fn read_clipboard(&mut self) -> Option<String>;
    fn write_clipboard(&mut self, text: &str);
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Register {
    pub text: String,
    pub linewise: bool,
}

impl Register {
    pub fn new(text: String, linewise: bool) -> Register {
        Register { text, linewise }
    }

    pub fn store(&mut self, register: Register, host: &mut dyn Host) {
        host.write_clipboard(&register.text);
        *self = register;
    }

    pub fn fetch(&self, host: &mut dyn Host) -> Register {
        match host.read_clipboard() {
            Some(text) if !text.is_empty() && text != self.text => {
                let text = text.replace("\r\n", "\n");
                let linewise = text.ends_with('\n');
                Register { text, linewise }
            }
            _ => self.clone(),
        }
    }
}
