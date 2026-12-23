use std::fs;

use crate::tui::app::App;
use crate::tui::menu;
use crate::tui::mode::Overlay;
use crate::tui::picker::PickerKind;
use crate::vars::Scope;

impl App {
    pub fn execute_command(&mut self, line: &str) {
        if self.substitute_command(line.trim_start()) {
            return;
        }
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
            "ra" | "runall" => self.run_all(argument),
            "rf" | "runfolder" => self.run_folder(argument),
            "history" if argument == "clear" => self.clear_history(),
            "history" => self.open_history_picker(PickerKind::History),
            "diff" | "compare" => self.open_history_picker(PickerKind::Compare),
            "reg" | "registers" => self.show_registers(),
            "marks" => self.show_marks(),
            "cookies" => self.edit_cookies(),
            "visualize" => self.open_visual(),
            "vault" => self.vault_command(argument),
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
            "set" if matches!(argument, "complete" | "nocomplete") => {
                self.set_complete(argument == "complete")
            }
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
            "code" if argument.is_empty() => self.open_language_picker(),
            "code" => self.copy_code(argument),
            "postman" => self.copy_postman(),
            "import" => self.import_command(argument),
            "export" => self.export_command(argument),
            "save" => self.save_command(argument),
            "wrap" => self.toggle_wrap(),
            "reload" => self.reload(true),
            "clearcookies" => {
                self.worker.session().cookies.clear();
                self.save_cookies();
                self.notify("cookies cleared");
            }
            "cancel" => self.cancel_current(),
            "send" => self.send_message(argument),
            "finish" => self.finish_sending(),
            "signout" => {
                self.worker.session().tokens.clear();
                self.notify("OAuth 2 tokens forgotten");
            }
            "clearvars" => {
                self.state.clear_variables();
                self.save_state();
                self.notify("saved variables cleared");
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
        let env = self.state.env.clone();
        let removed = Scope::STORED
            .into_iter()
            .filter(|scope| self.state.remove(*scope, env.as_deref(), argument))
            .count();
        if removed > 0 {
            self.save_state();
            self.notify(format!("{argument} removed"));
        } else {
            self.fail(format!("no saved variable named {argument}"));
        }
    }

    fn vault_command(&mut self, argument: &str) {
        let (action, rest) = argument
            .split_once(char::is_whitespace)
            .unwrap_or((argument, ""));
        let rest = rest.trim();
        match (action, rest.split_once(char::is_whitespace)) {
            ("" | "list", _) if self.state.vault.is_empty() => {
                self.notify("the vault is empty, :vault set NAME VALUE adds a secret")
            }
            ("" | "list", _) => {
                let names: Vec<&str> = self.state.vault.keys().map(String::as_str).collect();
                self.notify(format!("vault: {}", names.join(", ")))
            }
            ("set", Some((name, value))) => {
                self.state
                    .vault
                    .insert(name.to_string(), value.trim().to_string());
                self.save_state();
                self.notify(format!("saved, use it as {{{{vault:{name}}}}}"));
            }
            ("unset", _) if self.state.vault.shift_remove(rest).is_some() => {
                self.save_state();
                self.notify(format!("{rest} removed from the vault"));
            }
            ("unset", _) => self.fail(format!("no secret named {rest}")),
            _ => self.fail("usage: :vault [set NAME VALUE | unset NAME]"),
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
    (
        ":runall [FILE] [N], :ra",
        "run the collection, once per row of a CSV or JSON file, or N times",
    ),
    (
        ":runfolder [FILE] [N], :rf",
        "the same for the folder under the cursor",
    ),
    (":env [name|none]", "switch environment"),
    (":theme [name]", "choose a color theme, saved for next time"),
    (
        ":workspace [path]",
        "open another workspace, or pick a recent one",
    ),
    (":bd, :bo", "close the tab / close the other tabs"),
    (":set NAME VALUE", "set a runtime variable"),
    (":unset NAME", "remove a saved variable"),
    (":vars", "list variables"),
    (
        ":vault [set NAME VALUE]",
        "secrets for {{vault:NAME}} and pm.vault; :vault unset NAME",
    ),
    (":visualize", "open pm.visualizer output in the browser"),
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
    (
        ":set complete, :set nocomplete",
        "suggest while you type, or only with <C-Space>",
    ),
    (":menu", "open the main menu"),
    (
        ":s/OLD/NEW/",
        "replace in the line; :%s/OLD/NEW/g everywhere",
    ),
    (":registers", "registers and macros"),
    (":marks", "marks of this pane"),
    (":curl", "copy the request as curl"),
    (":code [LANGUAGE]", "copy the request as code"),
    (":postman", "copy the request as a Postman collection"),
    (
        ":import [PATH]",
        "import a file, or the clipboard: curl, Postman, Insomnia, OpenAPI",
    ),
    (
        ":export [PATH]",
        "export the collection and active environment to Postman",
    ),
    (":save PATH", "save the response body to a file"),
    (":wrap", "toggle line wrap"),
    (":reload", "reload the workspace"),
    (":clearvars", "remove all saved variables"),
    (":cookies", "see and edit the cookies"),
    (":clearcookies", "forget cookies"),
    (
        ":history [clear]",
        "previous responses of the request, or forget them",
    ),
    (":diff", "compare the response with a previous one"),
    (
        ":send [MESSAGE]",
        "send a message to the open WebSocket or gRPC stream",
    ),
    (":finish", "end the sending side of the stream"),
    (":cancel", "stop the request or run in progress"),
    (":signout", "forget the OAuth 2 tokens"),
    (":N", "go to line N"),
    (":qa!", "quit even with unsaved changes"),
];
