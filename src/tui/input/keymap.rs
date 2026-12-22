use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::tui::actions::Action::{self, *};
use crate::tui::pane::Motion::*;

#[derive(Debug, Clone, Copy)]
pub struct Key {
    code: KeyCode,
    ctrl: bool,
}

impl Key {
    const fn char(c: char) -> Key {
        Key {
            code: KeyCode::Char(c),
            ctrl: false,
        }
    }

    const fn ctrl(c: char) -> Key {
        Key {
            code: KeyCode::Char(c),
            ctrl: true,
        }
    }

    const fn code(code: KeyCode) -> Key {
        Key { code, ctrl: false }
    }

    pub fn matches(&self, event: &KeyEvent) -> bool {
        let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
        match (self.code, event.code) {
            (KeyCode::Char(a), KeyCode::Char(b)) => a == b && self.ctrl == ctrl,
            (a, b) => a == b && self.ctrl == ctrl,
        }
    }

    pub fn label(&self) -> String {
        let name = match self.code {
            KeyCode::Char(' ') => "␣".to_string(),
            KeyCode::Char(c) => c.to_string(),
            KeyCode::Enter => "<CR>".into(),
            KeyCode::Tab => "<Tab>".into(),
            KeyCode::BackTab => "<S-Tab>".into(),
            KeyCode::Backspace => "<BS>".into(),
            KeyCode::Esc => "<Esc>".into(),
            KeyCode::F(number) => format!("<F{number}>"),
            KeyCode::Up => "↑".into(),
            KeyCode::Down => "↓".into(),
            KeyCode::Left => "←".into(),
            KeyCode::Right => "→".into(),
            KeyCode::PageUp => "<PgUp>".into(),
            KeyCode::PageDown => "<PgDn>".into(),
            other => format!("{other:?}"),
        };
        if self.ctrl {
            format!("<C-{name}>")
        } else {
            name
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Binding {
    pub keys: &'static [Key],
    pub action: Action,
    pub description: &'static str,
}

impl Binding {
    pub fn label(&self) -> String {
        self.keys
            .iter()
            .map(Key::label)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

const fn bind(keys: &'static [Key], action: Action, description: &'static str) -> Binding {
    Binding {
        keys,
        action,
        description,
    }
}

pub struct Keymap {
    pub title: &'static str,
    pub prefix: Option<char>,
    pub bindings: &'static [Binding],
}

impl Keymap {
    pub fn find(&self, event: &KeyEvent) -> Option<Action> {
        self.bindings
            .iter()
            .find(|binding| binding.keys.iter().any(|key| key.matches(event)))
            .map(|binding| binding.action)
    }
}

pub const GLOBAL: Keymap = Keymap {
    title: "Global",
    prefix: None,
    bindings: &[
        bind(
            &[Key::char('j'), Key::code(KeyCode::Down)],
            Move(Down),
            "move down",
        ),
        bind(
            &[Key::char('k'), Key::code(KeyCode::Up)],
            Move(Up),
            "move up",
        ),
        bind(&[Key::ctrl('d')], Move(HalfDown), "half page down"),
        bind(&[Key::ctrl('u')], Move(HalfUp), "half page up"),
        bind(
            &[Key::ctrl('f'), Key::code(KeyCode::PageDown)],
            Move(PageDown),
            "page down",
        ),
        bind(
            &[Key::ctrl('b'), Key::code(KeyCode::PageUp)],
            Move(PageUp),
            "page up",
        ),
        bind(&[Key::char('G')], Move(Bottom), "go to bottom"),
        bind(
            &[Key::ctrl('h'), Key::code(KeyCode::Backspace)],
            FocusLeft,
            "focus explorer",
        ),
        bind(&[Key::ctrl('l')], FocusRight, "focus request/response"),
        bind(&[Key::ctrl('k')], FocusUp, "focus request"),
        bind(&[Key::ctrl('j')], FocusDown, "focus response"),
        bind(&[Key::code(KeyCode::Tab)], FocusNext, "next pane"),
        bind(
            &[Key::code(KeyCode::BackTab)],
            FocusPrevious,
            "previous pane",
        ),
        bind(&[Key::ctrl('o')], JumpOlder, "previous position"),
        bind(&[Key::ctrl('i')], JumpNewer, "next position"),
        bind(
            &[Key::char('H')],
            PreviousRequestTab,
            "previous open request",
        ),
        bind(&[Key::code(KeyCode::F(2))], Rename, "rename"),
        bind(&[Key::char('L')], NextRequestTab, "next open request"),
        bind(&[Key::char('[')], PreviousTab, "previous section"),
        bind(&[Key::char(']')], NextTab, "next section"),
        bind(&[Key::char('r')], Run, "send request"),
        bind(&[Key::ctrl('c')], Cancel, "cancel the request in progress"),
        bind(&[Key::char('i')], EditInline, "edit the request here"),
        bind(&[Key::char('e')], Edit, "edit the request in $EDITOR"),
        bind(&[Key::char('w')], ToggleWrap, "toggle line wrap"),
        bind(&[Key::char('/')], Search, "search"),
        bind(&[Key::char('n')], SearchNext, "next match"),
        bind(&[Key::char('N')], SearchPrevious, "previous match"),
        bind(&[Key::code(KeyCode::Esc)], ClearSearch, "clear search"),
        bind(&[Key::char(':')], CommandLine, "command line"),
        bind(&[Key::char('?')], Help, "help"),
        bind(&[Key::char('q')], Quit, "quit"),
        bind(&[Key::char(' ')], Prefix(' '), "leader"),
        bind(&[Key::char('g')], Prefix('g'), "goto"),
        bind(&[Key::char('y')], Prefix('y'), "yank"),
        bind(&[Key::char('z')], Prefix('z'), "fold"),
    ],
};

pub const EXPLORER: Keymap = Keymap {
    title: "Explorer",
    prefix: None,
    bindings: &[
        bind(
            &[Key::char('h'), Key::code(KeyCode::Left)],
            Collapse,
            "close folder / go to parent",
        ),
        bind(
            &[Key::char('l'), Key::code(KeyCode::Right)],
            Expand,
            "open folder / focus request",
        ),
        bind(
            &[Key::code(KeyCode::Enter)],
            Activate,
            "toggle folder / send request",
        ),
        bind(&[Key::char('o')], ToggleFolder, "toggle folder"),
        bind(&[Key::char('a')], NewRequest, "new request here"),
        bind(&[Key::char('A')], NewFolder, "new folder here"),
        bind(&[Key::char('c')], Rename, "rename request or folder"),
        bind(&[Key::char('D')], Duplicate, "duplicate request"),
        bind(&[Key::char('m')], MoveFile, "move request or folder"),
        bind(&[Key::char('d')], DeleteRequest, "delete request or folder"),
        bind(&[Key::char('R')], RunFolder, "run folder"),
        bind(&[Key::char('/')], FindRequest, "find request"),
    ],
};

pub const VIEWER: Keymap = Keymap {
    title: "Pane keys outside the buffer",
    prefix: None,
    bindings: &[bind(&[Key::code(KeyCode::Enter)], Run, "send request")],
};

pub const LEADER: Keymap = Keymap {
    title: "Leader",
    prefix: Some(' '),
    bindings: &[
        bind(
            &[Key::char(' '), Key::char('f')],
            FindRequest,
            "find request",
        ),
        bind(&[Key::char('r')], Run, "send request"),
        bind(&[Key::char('R')], RunAll, "run collection"),
        bind(&[Key::char('t')], ShowRunner, "show last run"),
        bind(&[Key::char('e')], ToggleExplorer, "toggle explorer"),
        bind(
            &[Key::char('E')],
            Edit,
            "open the request file in $EDITOR or Neovim",
        ),
        bind(&[Key::char('s')], SelectEnvironment, "select environment"),
        bind(&[Key::char('T')], SelectTheme, "choose theme"),
        bind(&[Key::char('W')], SwitchWorkspace, "switch workspace"),
        bind(&[Key::char('m')], ContextMenu, "menu for what is focused"),
        bind(&[Key::char('M')], MainMenu, "main menu"),
        bind(&[Key::char('I')], SelectIcons, "choose icons"),
        bind(&[Key::char('b')], Prefix('b'), "+tabs"),
        bind(&[Key::char('v')], ShowVariables, "variables"),
        bind(
            &[Key::char('k')],
            ShowUsedVariables,
            "values of the variables in this request",
        ),
        bind(&[Key::char('h')], ShowHistory, "previous responses"),
        bind(
            &[Key::char('d')],
            Compare,
            "compare with a previous response",
        ),
        bind(&[Key::char('C')], EditCookies, "cookies"),
        bind(&[Key::char('n')], NewRequest, "new request"),
        bind(&[Key::char('c')], CopyCurl, "copy as curl"),
        bind(
            &[Key::char('i')],
            ImportClipboard,
            "import curl or Postman from clipboard",
        ),
        bind(
            &[Key::char('x')],
            ExportPostman,
            "export collection to Postman",
        ),
        bind(&[Key::char('w')], ToggleWrap, "toggle wrap"),
        bind(&[Key::char('l')], Reload, "reload workspace"),
        bind(&[Key::char('?')], Help, "help"),
        bind(&[Key::char('q')], Quit, "quit"),
    ],
};

pub const GOTO: Keymap = Keymap {
    title: "Goto",
    prefix: Some('g'),
    bindings: &[
        bind(&[Key::char('g')], Move(Top), "go to top"),
        bind(&[Key::char('t')], NextTab, "next section"),
        bind(&[Key::char('T')], PreviousTab, "previous section"),
        bind(&[Key::char('c')], EditConfig, "edit lazypost.yaml"),
        bind(
            &[Key::char('f')],
            Edit,
            "open the request file in $EDITOR or the Neovim around lazypost",
        ),
        bind(
            &[Key::char('e')],
            EditEnvironment,
            "edit current environment",
        ),
    ],
};

pub const YANK: Keymap = Keymap {
    title: "Yank",
    prefix: Some('y'),
    bindings: &[
        bind(&[Key::char('y')], CopyContent, "copy pane content"),
        bind(&[Key::char('A')], CopyContent, "copy the whole pane"),
        bind(&[Key::char('c')], CopyCurl, "copy as curl"),
        bind(&[Key::char('C')], CopyCode, "copy as code: Python, Go..."),
        bind(&[Key::char('P')], CopyPostman, "copy as Postman collection"),
        bind(&[Key::char('u')], CopyUrl, "copy resolved URL"),
        bind(&[Key::char('p')], CopyPath, "copy file path"),
    ],
};

pub const FOLD: Keymap = Keymap {
    title: "Fold",
    prefix: Some('z'),
    bindings: &[
        bind(&[Key::char('a')], ToggleFolder, "toggle folder"),
        bind(&[Key::char('o')], OpenFolder, "open folder"),
        bind(&[Key::char('c')], CloseFolder, "close folder"),
        bind(&[Key::char('M')], CollapseAll, "close all folders"),
        bind(&[Key::char('R')], ExpandAll, "open all folders"),
    ],
};

pub const TABS: Keymap = Keymap {
    title: "Tabs",
    prefix: Some('b'),
    bindings: &[
        bind(&[Key::char('d')], CloseTab, "close tab"),
        bind(&[Key::char('o')], CloseOtherTabs, "close other tabs"),
        bind(&[Key::char('p')], TogglePin, "keep open / unpin"),
        bind(&[Key::char('n')], NextRequestTab, "next tab"),
        bind(&[Key::char('b')], PreviousRequestTab, "previous tab"),
    ],
};

pub const ALL: &[&Keymap] = &[
    &GLOBAL, &EXPLORER, &VIEWER, &LEADER, &TABS, &GOTO, &YANK, &FOLD,
];

pub fn prefix_keymap(prefix: char) -> Option<&'static Keymap> {
    ALL.iter()
        .copied()
        .find(|keymap| keymap.prefix == Some(prefix))
}

pub fn shortcut(action: Action) -> Option<String> {
    [&LEADER, &EXPLORER, &YANK, &GOTO, &TABS, &GLOBAL]
        .into_iter()
        .find_map(|keymap| {
            let binding = keymap.bindings.iter().find(|b| b.action == action)?;
            let prefix = match keymap.prefix {
                Some(' ') => "␣".to_string(),
                Some('b') => "␣b".to_string(),
                Some(prefix) => prefix.to_string(),
                None => String::new(),
            };
            Some(format!("{prefix}{}", binding.keys.first()?.label()))
        })
}

pub fn prefix_label(prefix: char) -> String {
    match prefix {
        ' ' => "<leader>".to_string(),
        'b' => "<leader>b".to_string(),
        other => other.to_string(),
    }
}
