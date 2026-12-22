use ratatui::layout::Position;

use super::actions::Action;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    Entry(Action, &'static str),
    Separator,
}

impl MenuItem {
    pub fn action(&self) -> Option<Action> {
        match self {
            MenuItem::Entry(action, _) => Some(*action),
            MenuItem::Separator => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Menu {
    pub title: String,
    pub items: &'static [MenuItem],
    pub cursor: usize,
    pub at: Option<Position>,
}

impl Menu {
    pub fn new(title: String, items: &'static [MenuItem], at: Option<Position>) -> Menu {
        Menu {
            title,
            items,
            cursor: 0,
            at,
        }
    }

    pub fn move_by(&mut self, step: isize) {
        let len = self.items.len() as isize;
        let mut cursor = self.cursor as isize;
        loop {
            cursor = (cursor + step.signum()).rem_euclid(len);
            if self.items[cursor as usize].action().is_some() {
                break;
            }
        }
        self.cursor = cursor as usize;
    }

    pub fn selected(&self) -> Option<Action> {
        self.items.get(self.cursor).and_then(MenuItem::action)
    }
}

use Action::*;
use MenuItem::{Entry, Separator};

pub const MAIN: &[MenuItem] = &[
    Entry(FindRequest, "Find request"),
    Entry(NewRequest, "New request"),
    Entry(NewFolder, "New folder"),
    Separator,
    Entry(RunAll, "Run the collection"),
    Entry(ShowRunner, "Last run"),
    Separator,
    Entry(ImportClipboard, "Import from the clipboard"),
    Entry(ExportPostman, "Export to Postman"),
    Separator,
    Entry(SwitchWorkspace, "Switch workspace"),
    Entry(SelectEnvironment, "Environment"),
    Entry(ShowVariables, "Variables"),
    Entry(EditCookies, "Cookies"),
    Entry(EditConfig, "Collection settings"),
    Separator,
    Entry(SelectTheme, "Theme"),
    Entry(SelectIcons, "Icons"),
    Entry(Help, "Help"),
    Entry(Quit, "Quit"),
];

pub const REQUEST: &[MenuItem] = &[
    Entry(Run, "Send"),
    Entry(EditInline, "Edit"),
    Entry(TogglePin, "Keep open / unpin"),
    Separator,
    Entry(Rename, "Rename"),
    Entry(Duplicate, "Duplicate"),
    Entry(MoveFile, "Move"),
    Entry(DeleteRequest, "Delete"),
    Separator,
    Entry(CopyCurl, "Copy as curl"),
    Entry(CopyCode, "Copy as code..."),
    Entry(CopyPostman, "Copy as Postman collection"),
    Entry(CopyUrl, "Copy URL"),
    Entry(CopyPath, "Copy file path"),
    Entry(ShowUsedVariables, "Variables used"),
];

pub const FOLDER: &[MenuItem] = &[
    Entry(RunFolder, "Run the folder"),
    Entry(NewRequest, "New request here"),
    Entry(NewFolder, "New folder here"),
    Separator,
    Entry(Rename, "Rename"),
    Entry(MoveFile, "Move"),
    Entry(DeleteRequest, "Delete"),
    Separator,
    Entry(ToggleFolder, "Open / close"),
    Entry(CollapseAll, "Close all folders"),
    Entry(ExpandAll, "Open all folders"),
];

pub const TAB: &[MenuItem] = &[
    Entry(Run, "Send"),
    Entry(TogglePin, "Keep open / unpin"),
    Separator,
    Entry(CloseTab, "Close"),
    Entry(CloseOtherTabs, "Close the others"),
    Separator,
    Entry(Duplicate, "Duplicate"),
    Entry(CopyCurl, "Copy as curl"),
    Entry(CopyCode, "Copy as code..."),
];

pub const REQUEST_PANE: &[MenuItem] = &[
    Entry(Run, "Send"),
    Entry(EditInline, "Edit"),
    Entry(Edit, "Open in $EDITOR"),
    Separator,
    Entry(CopySelection, "Copy the selection"),
    Entry(CopyContent, "Copy everything"),
    Entry(CopyCurl, "Copy as curl"),
    Entry(CopyCode, "Copy as code..."),
    Entry(CopyUrl, "Copy URL"),
    Separator,
    Entry(ShowUsedVariables, "Variables used"),
    Entry(ToggleWrap, "Wrap long lines"),
];

pub const RESPONSE_PANE: &[MenuItem] = &[
    Entry(CopySelection, "Copy the selection"),
    Entry(CopyContent, "Copy everything"),
    Entry(SaveResponse, "Save the body to a file"),
    Separator,
    Entry(ShowHistory, "Previous responses"),
    Entry(Compare, "Compare with a previous one"),
    Entry(OpenVisual, "Open the visualization in the browser"),
    Separator,
    Entry(ToggleWrap, "Wrap long lines"),
    Entry(Run, "Send again"),
];
