mod action;
mod commands;
mod completing;
mod cookies;
mod editing;
mod files;
mod history;
mod menus;
mod navigation;
mod pickers;
mod requests;
mod search;
mod session;
mod streams;
mod tabs;
mod theme;
mod transfer;
mod variables;
mod visual;
mod workspaces;
mod yank;

pub use action::Action;
pub use commands::COMMANDS;
pub use completing::Assist;
pub use tabs::OpenTab;

use super::app::App;
use super::jumplist::Travel;
use super::mode::{Mode, Overlay};
use super::picker::PickerKind;
use crate::workspace::CONFIG_FILE;

impl App {
    pub fn perform(&mut self, action: Action, count: usize) {
        match action {
            Action::Move(motion) => self.move_cursor(motion, count),
            Action::Prefix(prefix) => {
                self.keys.pending = Some(prefix);
                self.keys.restore_count(count);
            }
            Action::FocusNext if self.jumps.tab_goes_forward() => self.travel(Travel::Newer, count),
            Action::FocusNext => self.cycle_focus(1),
            Action::JumpOlder => self.travel(Travel::Older, count),
            Action::JumpNewer => self.travel(Travel::Newer, count),
            Action::FocusPrevious => self.cycle_focus(-1),
            Action::FocusLeft => self.focus_explorer(),
            Action::FocusRight => self.focus_detail(self.detail_focus),
            Action::FocusUp => self.focus_detail(super::pane::Focus::Request),
            Action::FocusDown => self.focus_detail(super::pane::Focus::Response),
            Action::CommandLine => self.enter_line_mode(Mode::Command, ""),
            Action::Search => self.start_search(),
            Action::SearchNext => self.search_jump(true, count, false),
            Action::SearchPrevious => self.search_jump(false, count, false),
            Action::ClearSearch => self.search.query.clear(),
            Action::Help => self.overlay = Some(Overlay::Help { scroll: 0 }),
            Action::Quit => self.quit(),
            Action::Run => self.run_current(),
            Action::Cancel => self.cancel_current(),
            Action::RunFolder => self.run_folder(""),
            Action::RunAll => self.run_all(""),
            Action::Edit => self.edit_current(),
            Action::EditInline => self.edit_inline_current(),
            Action::NewRequest => self.prompt_new_request(),
            Action::DeleteRequest => self.prompt_delete(),
            Action::Activate => self.activate(),
            Action::Expand => self.expand(),
            Action::Collapse => self.collapse(),
            Action::ToggleFolder => self.fold(None),
            Action::OpenFolder => self.fold(Some(false)),
            Action::CloseFolder => self.fold(Some(true)),
            Action::CollapseAll => self.fold_all(true),
            Action::ExpandAll => self.fold_all(false),
            Action::NextTab => self.cycle_tab(count as isize),
            Action::PreviousTab => self.cycle_tab(-(count as isize)),
            Action::ToggleWrap => self.toggle_wrap(),
            Action::ToggleExplorer => self.toggle_explorer(),
            Action::FindRequest => self.open_request_picker(),
            Action::SelectEnvironment => self.open_environment_picker(),
            Action::ShowVariables => self.overlay = Some(Overlay::Variables { cursor: 0 }),
            Action::ShowUsedVariables => self.show_used_variables(),
            Action::ShowRunner => self.show_runner(),
            Action::Reload => self.reload(true),
            Action::CopyContent => self.copy_content(),
            Action::CopyCurl => self.copy_curl(),
            Action::CopyCode => self.open_language_picker(),
            Action::CopyPostman => self.copy_postman(),
            Action::ImportClipboard => self.import_clipboard(),
            Action::ExportPostman => self.export_command(""),
            Action::CopyUrl => self.copy_url(),
            Action::CopyPath => self.copy_path(),
            Action::EditConfig => self.open_inline(self.workspace.root.join(CONFIG_FILE)),
            Action::EditEnvironment => self.edit_environment(),
            Action::SelectTheme => self.open_theme_picker(),
            Action::NextRequestTab => self.cycle_open_tab(count as isize),
            Action::PreviousRequestTab => self.cycle_open_tab(-(count as isize)),
            Action::CloseTab => self.close_tab(),
            Action::CloseOtherTabs => self.close_other_tabs(),
            Action::TogglePin => self.toggle_pin(),
            Action::SwitchWorkspace => self.open_workspace_picker(),
            Action::NewFolder => self.prompt_new_folder(),
            Action::Rename => self.prompt_rename(),
            Action::Duplicate => self.duplicate_request(),
            Action::MoveFile => self.prompt_move(),
            Action::SelectIcons => self.open_icon_picker(),
            Action::CopySelection => self.copy_selection(),
            Action::SaveResponse => self.prompt_save_response(),
            Action::ShowHistory => self.open_history_picker(PickerKind::History),
            Action::Compare => self.open_history_picker(PickerKind::Compare),
            Action::EditCookies => self.edit_cookies(),
            Action::OpenVisual => self.open_visual(),
            Action::ContextMenu => self.open_context_menu(None),
            Action::MainMenu => self.open_menu("lazypost".to_string(), super::menu::MAIN, None),
        }
    }

    pub fn quit(&mut self) {
        if self.has_unsaved_changes() {
            self.fail("unsaved changes: :w saves, :qa! quits anyway");
        } else {
            self.save_session();
            self.should_quit = true;
        }
    }

    pub fn enter_line_mode(&mut self, mode: Mode, initial: &str) {
        self.line = super::input::LineInput::with_text(initial);
        self.mode = mode;
    }

    fn show_runner(&mut self) {
        if self.runner.is_some() {
            self.overlay = Some(Overlay::Runner);
        } else {
            self.notify("nothing has been run yet, <leader>R runs the collection");
        }
    }
}
