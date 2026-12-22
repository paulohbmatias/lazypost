use crate::tui::app::App;
use crate::tui::browser;
use crate::workspace::{write_private, STATE_DIR};

const PAGE: &str = "visualizer.html";

impl App {
    pub fn open_visual(&mut self) {
        let Some(page) = self
            .result()
            .and_then(|output| output.visual.as_ref())
            .map(|visual| visual.page())
        else {
            return self.fail("no visualization: call pm.visualizer.set in a post script");
        };
        let file = self.workspace.root.join(STATE_DIR).join(PAGE);
        if let Err(error) = write_private(&file, &page) {
            return self.fail(format!("could not write the page: {error}"));
        }
        let address = std::path::absolute(&file)
            .ok()
            .and_then(|file| url::Url::from_file_path(file).ok());
        match address {
            Some(address) if browser::open(address.as_str()) => {
                self.notify("visualization opened in the browser")
            }
            _ => self.notify(format!("open {} in a browser", file.display())),
        }
    }
}
