#[derive(Default)]
pub struct Clipboard {
    inner: Option<arboard::Clipboard>,
}

impl Clipboard {
    fn inner(&mut self) -> Result<&mut arboard::Clipboard, String> {
        if self.inner.is_none() {
            self.inner = Some(arboard::Clipboard::new().map_err(|e| e.to_string())?);
        }
        self.inner
            .as_mut()
            .ok_or_else(|| "clipboard unavailable".to_string())
    }

    pub fn copy(&mut self, text: String) -> Result<(), String> {
        self.inner()?.set_text(text).map_err(|e| e.to_string())
    }

    pub fn paste(&mut self) -> Result<String, String> {
        self.inner()?.get_text().map_err(|e| e.to_string())
    }
}
