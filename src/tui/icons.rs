use std::cell::Cell;

pub const ICONS_VARIABLE: &str = "LAZYPOST_ICONS";
const NERD_TERMINALS: [&str; 2] = ["ghostty", "wezterm"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconSet {
    Nerd,
    Unicode,
}

impl IconSet {
    pub const ALL: [IconSet; 2] = [IconSet::Nerd, IconSet::Unicode];

    pub fn name(self) -> &'static str {
        match self {
            IconSet::Nerd => "nerd",
            IconSet::Unicode => "unicode",
        }
    }

    pub fn named(name: &str) -> Option<IconSet> {
        let name = name.trim();
        IconSet::ALL
            .into_iter()
            .find(|set| set.name().eq_ignore_ascii_case(name))
    }

    pub fn detect(env: impl Fn(&str) -> Option<String>) -> IconSet {
        let bundles_nerd_glyphs = env("TERM_PROGRAM")
            .is_some_and(|name| NERD_TERMINALS.contains(&name.to_lowercase().as_str()));
        let hinted = ["NVIM", "NERD_FONT", "KITTY_WINDOW_ID"]
            .iter()
            .any(|name| env(name).is_some_and(|value| !value.is_empty()));
        if bundles_nerd_glyphs || hinted {
            IconSet::Nerd
        } else {
            IconSet::Unicode
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    App,
    Workspace,
    Environment,
    Variables,
    Search,
    Theme,
    Help,
    Folder,
    FolderOpen,
    ChevronRight,
    ChevronDown,
    Request,
    Response,
    Close,
    Add,
    AddFolder,
    CollapseAll,
    Send,
    Run,
    Stop,
    Ok,
    Fail,
    Clock,
    Size,
    Edit,
    Delete,
    Copy,
    Duplicate,
    Move,
    Export,
    Import,
    Save,
    Menu,
    Wrap,
    Info,
    Pin,
    Quit,
    Reload,
    Tests,
    Sidebar,
    Icons,
    Settings,
    Compare,
    Cookies,
}

impl Icon {
    fn glyphs(self) -> (&'static str, &'static str) {
        match self {
            Icon::App => ("\u{f1d8}", "◆"),
            Icon::Workspace => ("\u{f1b3}", "▣"),
            Icon::Environment => ("\u{f0ac}", "●"),
            Icon::Variables => ("\u{f121}", "≡"),
            Icon::Search => ("\u{f002}", "/"),
            Icon::Theme => ("\u{f1fc}", "◐"),
            Icon::Help => ("\u{f059}", "?"),
            Icon::Folder => ("\u{f07b}", ""),
            Icon::FolderOpen => ("\u{f07c}", ""),
            Icon::ChevronRight => ("\u{f105}", "▸"),
            Icon::ChevronDown => ("\u{f107}", "▾"),
            Icon::Request => ("\u{f0ee}", "↑"),
            Icon::Response => ("\u{f0ed}", "↓"),
            Icon::Close => ("\u{f00d}", "×"),
            Icon::Add => ("\u{f067}", "+"),
            Icon::AddFolder => ("\u{ea80}", "▣"),
            Icon::CollapseAll => ("\u{eac5}", "−"),
            Icon::Send => ("\u{f1d8}", "►"),
            Icon::Run => ("\u{f04b}", "►"),
            Icon::Stop => ("\u{f04d}", "■"),
            Icon::Ok => ("\u{f00c}", "✓"),
            Icon::Fail => ("\u{f00d}", "✗"),
            Icon::Clock => ("\u{f017}", "◷"),
            Icon::Size => ("\u{f1c0}", "↓"),
            Icon::Edit => ("\u{f040}", "✎"),
            Icon::Delete => ("\u{f1f8}", "×"),
            Icon::Copy => ("\u{f0c5}", "⧉"),
            Icon::Duplicate => ("\u{f24d}", "⧉"),
            Icon::Move => ("\u{f047}", "→"),
            Icon::Export => ("\u{f08e}", "↗"),
            Icon::Import => ("\u{f019}", "↙"),
            Icon::Save => ("\u{f0c7}", "↓"),
            Icon::Menu => ("\u{f0c9}", "≡"),
            Icon::Wrap => ("\u{f149}", "↵"),
            Icon::Info => ("\u{f05a}", "●"),
            Icon::Pin => ("\u{f08d}", "•"),
            Icon::Quit => ("\u{f08b}", "→"),
            Icon::Reload => ("\u{f021}", "↻"),
            Icon::Tests => ("\u{f0c3}", "✓"),
            Icon::Sidebar => ("\u{f0db}", "▌"),
            Icon::Icons => ("\u{f031}", "◇"),
            Icon::Settings => ("\u{f013}", "◇"),
            Icon::Compare => ("\u{f0ec}", "±"),
            Icon::Cookies => ("\u{f111}", "○"),
        }
    }

    pub fn glyph_in(self, set: IconSet) -> &'static str {
        let (nerd, unicode) = self.glyphs();
        match set {
            IconSet::Nerd => nerd,
            IconSet::Unicode => unicode,
        }
    }

    pub fn glyph(self) -> &'static str {
        self.glyph_in(current())
    }

    pub fn label(self, text: &str) -> String {
        match self.glyph() {
            "" => text.to_string(),
            glyph => format!("{glyph} {text}"),
        }
    }
}

thread_local! {
    static CURRENT: Cell<IconSet> = const { Cell::new(IconSet::Unicode) };
}

pub fn current() -> IconSet {
    CURRENT.get()
}

pub fn set_icons(set: IconSet) {
    CURRENT.set(set);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_nerd_glyphs_only_where_they_are_likely_to_exist() {
        assert_eq!(IconSet::detect(|_| None), IconSet::Unicode);
        let neovim = |name: &str| (name == "NVIM").then(|| "/tmp/nvim".to_string());
        assert_eq!(IconSet::detect(neovim), IconSet::Nerd);
        let wezterm = |name: &str| (name == "TERM_PROGRAM").then(|| "WezTerm".to_string());
        assert_eq!(IconSet::detect(wezterm), IconSet::Nerd);
        assert_eq!(IconSet::named(" Nerd "), Some(IconSet::Nerd));
        assert_eq!(IconSet::named("emoji"), None);
    }
}
