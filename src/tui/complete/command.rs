use std::path::{Path, PathBuf};

use super::{paths, Found, Kind, Suggestion};
use crate::interop::codegen::LANGUAGES;
use crate::tui::actions::COMMANDS;
use crate::tui::icons::IconSet;
use crate::tui::theme::theme_names;
use crate::workspace::{Node, Workspace};

const OPTIONS: [(&str, &str); 6] = [
    ("wrap", "wrap long lines"),
    ("nowrap", "keep long lines whole"),
    ("mouse", "use the mouse"),
    ("nomouse", "leave the mouse to the terminal"),
    ("complete", "suggest while you type"),
    ("nocomplete", "suggest only with <C-Space>"),
];

pub struct CommandScene<'a> {
    pub workspace: &'a Workspace,
    pub variables: Vec<String>,
    pub stored: Vec<String>,
    pub vault: Vec<String>,
    pub recent: Vec<PathBuf>,
}

fn is_command(name: &str) -> bool {
    let letters = name.trim_end_matches('!');
    !letters.is_empty() && letters.chars().all(|c| c.is_ascii_lowercase())
}

fn commands() -> Vec<Suggestion> {
    COMMANDS
        .iter()
        .flat_map(|(usage, doc)| {
            usage.split(", ").filter_map(move |form| {
                let text = form.strip_prefix(':')?;
                let name = text.split(' ').next()?;
                is_command(name).then(|| {
                    Suggestion::new(Kind::Command, name)
                        .detail(*doc)
                        .doc(format!(":{text}\n\n{doc}"))
                })
            })
        })
        .fold(Vec::new(), |mut known: Vec<Suggestion>, item| {
            if known.iter().all(|other| other.label != item.label) {
                known.push(item);
            }
            known
        })
}

fn named(kind: Kind, names: impl IntoIterator<Item = impl Into<String>>) -> Vec<Suggestion> {
    names
        .into_iter()
        .map(|name| Suggestion::new(kind, name))
        .collect()
}

fn folders(workspace: &Workspace) -> Vec<Suggestion> {
    fn collect(workspace: &Workspace, nodes: &[Node], found: &mut Vec<Suggestion>) {
        for node in nodes.iter().filter(|node| node.is_dir) {
            let path = workspace.relative(&node.path).replace('\\', "/");
            found.push(Suggestion::new(Kind::Folder, format!("{path}/")));
            collect(workspace, &node.children, found);
        }
    }
    let mut found = Vec::new();
    collect(workspace, &workspace.nodes, &mut found);
    found
}

fn whole(before: &str, argument: &str, items: Vec<Suggestion>) -> Option<Found> {
    let end = before.chars().count();
    Some(Found {
        start: end - argument.chars().count(),
        end,
        query: argument.to_string(),
        items,
        passive: true,
    })
}

fn files(before: &str, base: &Path, argument: &str, only_folders: bool) -> Option<Found> {
    let listing = paths::list(base, argument, only_folders);
    whole(before, &listing.name, listing.items)
}

pub fn suggest_folder(workspace: &Workspace, before: &str) -> Option<Found> {
    whole(before, before, folders(workspace))
}

pub fn suggest_file(base: &Path, before: &str) -> Option<Found> {
    files(before, base, before, false)
}

pub fn suggest(scene: &CommandScene, before: &str) -> Option<Found> {
    let typed = before.trim_start();
    let Some((command, argument)) = typed.split_once(' ') else {
        return whole(before, typed, commands());
    };
    let argument = argument.trim_start();
    let root = &scene.workspace.root;
    let here = Path::new("");
    let items = match command {
        "env" => {
            let mut items = named(
                Kind::Value,
                scene.workspace.environments.iter().map(|env| &env.name),
            );
            items.push(Suggestion::new(Kind::Value, "none").detail("no environment"));
            items
        }
        "theme" | "colorscheme" | "colo" => named(Kind::Value, theme_names()),
        "icons" => named(Kind::Value, IconSet::ALL.map(IconSet::name)),
        "code" => LANGUAGES
            .iter()
            .map(|language| Suggestion::new(Kind::Value, language.id).detail(language.label))
            .collect(),
        "history" => named(Kind::Value, ["clear"]),
        "set" => {
            if argument.contains([' ', '=']) {
                return None;
            }
            OPTIONS
                .iter()
                .map(|(name, doc)| Suggestion::new(Kind::Value, *name).detail(*doc))
                .chain(named(Kind::Variable, &scene.variables))
                .collect()
        }
        "unset" => named(Kind::Variable, &scene.stored),
        "vault" => match argument.split_once(' ') {
            Some(("unset", name)) => {
                return whole(
                    before,
                    name.trim_start(),
                    named(Kind::Variable, &scene.vault),
                )
            }
            Some(_) => return None,
            None => named(Kind::Value, ["set", "unset", "list"]),
        },
        "new" | "mkdir" | "move" | "mv" => folders(scene.workspace),
        "e" | "edit" | "ext" | "external" | "import" | "export" | "runall" | "ra" | "runfolder"
        | "rf" => return files(before, root, argument, false),
        "save" => return files(before, here, argument, false),
        "workspace" | "ws" => {
            let mut found = files(before, here, argument, true)?;
            if argument.is_empty() || found.items.is_empty() {
                let recent = scene.recent.iter().map(|path| path.display().to_string());
                return whole(before, argument, named(Kind::Folder, recent));
            }
            found.passive = true;
            return Some(found);
        }
        _ => return None,
    };
    whole(before, argument, items)
}
