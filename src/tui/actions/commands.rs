use std::fs;

use crate::tui::app::App;
use crate::tui::menu;
use crate::tui::mode::Overlay;

impl App {
    pub fn execute_command(&mut self, line: &str) {
        let line = line.trim();
        let (command, argument) = match line.split_once(char::is_whitespace) {
            Some((command, argument)) => (command, argument.trim()),
            None => (line, ""),
        };
        if argument.is_empty() && self.editor_command(command) {
            return;
        }
        match command {
            "" => {}
            "q" | "qa" | "quit" | "wq" | "x" => self.quit(),
            "q!" | "qa!" => {
                self.save_session();
                self.should_quit = true;
            }
            "w" | "write" => self.notify("nothing to save, i edits the request"),
            "e" | "edit" => self.edit_command(argument),
            "ext" | "external" => self.external_command(argument),
            "r" | "run" => self.run_current(),
            "ra" | "runall" => self.run_all(),
            "env" => self.env_command(argument),
            "icons" => self.icons_command(argument),
            "menu" => self.open_menu("lazypost".to_string(), menu::MAIN, None),
            "rename" if argument.is_empty() => self.prompt_rename(),
            "rename" => self.rename_command(argument),
            "move" | "mv" if argument.is_empty() => self.prompt_move(),
            "move" | "mv" => self.move_command(argument),
            "duplicate" | "copy" => self.duplicate_request(),
            "mkdir" => self.create_folder(argument),
            "set" if matches!(argument, "mouse" | "nomouse") => self.set_mouse(argument == "mouse"),
            "theme" | "colorscheme" | "colo" => self.theme_command(argument),
            "workspace" | "ws" => self.workspace_command(argument),
            "bd" | "bdelete" => self.close_tab(),
            "bo" | "bonly" => self.close_other_tabs(),
            "set" if matches!(argument, "wrap" | "nowrap" | "wrap!" | "invwrap") => {
                let wrap = match argument {
                    "wrap" => true,
                    "nowrap" => false,
                    _ => !self.wrap,
                };
                if wrap != self.wrap {
                    self.toggle_wrap();
                }
            }
            "set" => self.set_command(argument),
            "unset" => self.unset_command(argument),
            "vars" => self.overlay = Some(Overlay::Variables { cursor: 0 }),
            "new" => self.create_request(argument),
            "delete" => self.prompt_delete(),
            "curl" => self.copy_curl(),
            "postman" => self.copy_postman(),
            "import" => self.import_command(argument),
            "export" => self.export_command(argument),
            "save" => self.save_command(argument),
            "wrap" => self.toggle_wrap(),
            "reload" => self.reload(true),
            "clearcookies" => {
                self.worker.session().cookies.clear();
                self.notify("cookies cleared");
            }
            "cancel" => self.cancel_current(),
            "signout" => {
                self.worker.session().tokens.clear();
                self.notify("OAuth 2 tokens forgotten");
            }
            "clearvars" => {
                self.state.vars.clear();
                self.save_state();
                self.notify("runtime variables cleared");
            }
            "h" | "help" => self.overlay = Some(Overlay::Help { scroll: 0 }),
            other => match other.parse::<usize>() {
                Ok(line_number) => self.goto_line(line_number),
                Err(_) => self.fail(format!("unknown command: {other}")),
            },
        }
    }

    fn edit_command(&mut self, argument: &str) {
        if argument.is_empty() {
            self.edit_inline_current();
        } else {
            self.open_inline(self.workspace.root.join(argument));
        }
    }

    fn external_command(&mut self, argument: &str) {
        if argument.is_empty() {
            self.edit_current();
        } else {
            self.pending_edit = Some(self.workspace.root.join(argument));
        }
    }

    fn env_command(&mut self, argument: &str) {
        match argument {
            "" => self.open_environment_picker(),
            "none" | "-" => self.set_environment(None),
            name => self.set_environment(Some(name.to_string())),
        }
    }

    fn set_command(&mut self, argument: &str) {
        let Some((key, value)) = argument
            .split_once(char::is_whitespace)
            .or_else(|| argument.split_once('='))
        else {
            self.fail("usage: :set NAME VALUE");
            return;
        };
        self.state
            .vars
            .insert(key.trim().to_string(), value.trim().to_string());
        self.save_state();
        self.notify(format!("{} set", key.trim()));
    }

    fn unset_command(&mut self, argument: &str) {
        if self.state.vars.shift_remove(argument).is_some() {
            self.save_state();
            self.notify(format!("{argument} removed"));
        } else {
            self.fail(format!("no runtime variable named {argument}"));
        }
    }

    pub(in crate::tui) fn save_command(&mut self, argument: &str) {
        if argument.is_empty() {
            self.fail("usage: :save PATH");
            return;
        }
        let Some(body) = self
            .result()
            .and_then(|r| r.response.as_ref())
            .map(|r| r.body.clone())
        else {
            self.fail("no response to save");
            return;
        };
        match fs::write(argument, body) {
            Ok(()) => self.notify(format!("saved {argument}")),
            Err(error) => self.fail(format!("could not save: {error}")),
        }
    }

    fn goto_line(&mut self, line_number: usize) {
        let focus = self.focus;
        let len = self.content(focus).len();
        let wrap = self.wrap;
        let target = line_number.saturating_sub(1);
        match focus {
            crate::tui::pane::Focus::Tree => {
                let rows = self.rows().len();
                self.tree.move_to(target, rows);
                self.sync_selection();
            }
            _ if self.reader_has_focus() => self.reader_goto_line(line_number),
            crate::tui::pane::Focus::Request => self.request.viewport.show_line(target, len, wrap),
            crate::tui::pane::Focus::Response => {
                self.response.viewport.show_line(target, len, wrap)
            }
        }
    }
}

pub const COMMANDS: &[(&str, &str)] = &[
    (":q", "close the editor, or quit"),
    (
        ":w, :wq, :x, :q!",
        "save / save and close / discard changes in the editor",
    ),
    (":e!", "discard the editor changes and reload the file"),
    (":run, :r", "send the current request"),
    (":runall, :ra", "run the whole collection"),
    (":env [name|none]", "switch environment"),
    (":theme [name]", "choose a color theme, saved for next time"),
    (
        ":workspace [path]",
        "open another workspace, or pick a recent one",
    ),
    (":bd, :bo", "close the tab / close the other tabs"),
    (":set NAME VALUE", "set a runtime variable"),
    (":unset NAME", "remove a runtime variable"),
    (":vars", "list variables"),
    (":new PATH", "create a request file"),
    (
        ":e [PATH]",
        "edit the request, or any workspace file, inside lazypost",
    ),
    (
        ":ext [PATH]",
        "open the request or a workspace file in $EDITOR",
    ),
    (":delete", "delete the request or folder under the cursor"),
    (":rename [NAME]", "rename the request or folder"),
    (":move [PATH]", "move the request or folder"),
    (":duplicate", "copy the request to a new file"),
    (":mkdir PATH", "create a folder"),
    (
        ":icons [nerd|unicode]",
        "choose the icon set, saved for next time",
    ),
    (
        ":set mouse, :set nomouse",
        "use the mouse, or leave it to the terminal",
    ),
    (":menu", "open the main menu"),
    (":curl", "copy the request as curl"),
    (":postman", "copy the request as a Postman collection"),
    (
        ":import [PATH]",
        "import a file, or the clipboard: curl, Postman collection, environment",
    ),
    (
        ":export [PATH]",
        "export the collection and active environment to Postman",
    ),
    (":save PATH", "save the response body to a file"),
    (":wrap", "toggle line wrap"),
    (":reload", "reload the workspace"),
    (":clearvars", "remove all runtime variables"),
    (":clearcookies", "forget cookies"),
    (":cancel", "stop the request or run in progress"),
    (":signout", "forget the OAuth 2 tokens"),
    (":N", "go to line N"),
    (":qa!", "quit even with unsaved changes"),
];
