use std::collections::HashSet;

use super::fuzzy::matched;
use super::headers::{self, HEADERS, MEDIA_TYPES};
use super::schema::{self, Node, Shape};
use super::variables;
use super::yaml::{locate, Place, Slot, ITEM};
use super::{paths, script, shorten, Found, Kind, Scene, Suggestion, CARET};
use crate::tui::editor::Pos;
use crate::workspace::FileKind;

const DETAIL_WIDTH: usize = 40;

struct Spot<'a> {
    scene: &'a Scene<'a>,
    lines: &'a [String],
    place: Place,
    before: Vec<char>,
    after: Vec<char>,
    manual: bool,
}

pub fn suggest(scene: &Scene, lines: &[String], cursor: Pos, manual: bool) -> Option<Found> {
    let place = locate(lines, cursor)?;
    let chars: Vec<char> = lines.get(cursor.row)?.chars().collect();
    let (before, after) = chars.split_at(cursor.col.min(chars.len()));
    if let (Slot::Block { header }, ["scripts", stage]) = (place.slot, place.keys().as_slice()) {
        let stage = script::Stage::named(stage)?;
        return script::suggest(
            scene,
            stage,
            &lines[header + 1..],
            cursor,
            header + 1,
            manual,
        );
    }
    let spot = Spot {
        scene,
        lines,
        before: before.to_vec(),
        after: after.to_vec(),
        place,
        manual,
    };
    spot.variables().or_else(|| match spot.place.slot {
        Slot::Key => spot.names(),
        Slot::Value => spot.values(),
        Slot::Item => spot.items(),
        Slot::Block { .. } => None,
    })
}

fn is_name(c: &char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '$')
}

fn escape(text: &str, quote: char) -> String {
    match quote {
        '\'' => text.replace('\'', "''"),
        _ => text.replace('\\', "\\\\").replace('"', "\\\""),
    }
}

pub fn scalar(text: &str) -> String {
    let written = serde_yaml::to_string(text).unwrap_or_default();
    let is_plain = written.trim_end() == text && !text.contains(['{', '[', ']', '}', ',']);
    if is_plain {
        text.to_string()
    } else {
        format!("\"{}\"", escape(text, '"'))
    }
}

fn describe(node: &Node, values: &[String]) -> String {
    let mut lines = vec![node.description().to_string()];
    if let Some(default) = node.default() {
        lines.push(format!("\ndefault: {default}"));
    }
    if values.len() > 1 && !node.is_boolean() {
        lines.push(format!("\n{}", values.join(", ")));
    }
    lines.join("\n")
}

fn add_missing(items: &mut Vec<Suggestion>, more: impl IntoIterator<Item = Suggestion>) {
    let mut known: HashSet<String> = items
        .iter()
        .map(|item| item.label.to_ascii_lowercase())
        .collect();
    items.extend(
        more.into_iter()
            .filter(|item| known.insert(item.label.to_ascii_lowercase())),
    );
}

impl Spot<'_> {
    fn typed(&self) -> String {
        self.before[self.place.start.min(self.before.len())..]
            .iter()
            .collect()
    }

    fn line_ends(&self) -> bool {
        self.after.iter().all(|c| c.is_whitespace())
    }

    fn found(&self, items: Vec<Suggestion>, passive: bool) -> Option<Found> {
        Some(Found {
            start: self.place.start,
            end: self.before.len(),
            query: self.typed(),
            items,
            passive,
        })
    }

    fn placeholder(&self, item: Suggestion, at_start: bool) -> Suggestion {
        let in_value = matches!(self.place.slot, Slot::Value | Slot::Item);
        match self.place.quote {
            Some(quote) if self.line_ends() => {
                variables::wrap(item, "", &format!("{CARET}{quote}"))
            }
            None if at_start && in_value && self.line_ends() => {
                variables::wrap(item, "\"", &format!("{CARET}\""))
            }
            _ => variables::wrap(item, "", ""),
        }
    }

    fn variables(&self) -> Option<Found> {
        let opening = variables::opening(&self.before)?;
        let at_start = opening.braces == self.place.start;
        Some(Found {
            start: opening.braces,
            end: self.before.len() + variables::closing(&self.after),
            items: variables::placeholders(&self.scene.vars, &opening.query)
                .into_iter()
                .map(|item| self.placeholder(item, at_start))
                .collect(),
            query: opening.query,
            passive: false,
        })
    }

    fn names(&self) -> Option<Found> {
        if self.before.len() == self.place.start && !self.manual {
            return None;
        }
        let end = self.before.len() + self.after.iter().take_while(|c| is_name(c)).count();
        let has_colon = self.after[end - self.before.len()..].starts_with(&[':']);
        let mut items = self.name_items();
        items.retain(|item| {
            self.place
                .siblings
                .iter()
                .all(|(key, _)| !key.eq_ignore_ascii_case(&item.label))
        });
        if has_colon || self.place.quote.is_some() {
            for item in &mut items {
                item.insert = item.label.clone();
            }
        }
        Some(Found {
            end,
            ..self.found(items, false)?
        })
    }

    fn name_items(&self) -> Vec<Suggestion> {
        let path = self.place.keys();
        let mut items: Vec<Suggestion> = schema::nodes(self.scene.kind, &path)
            .iter()
            .flat_map(|node| {
                node.fields()
                    .map(|(name, child)| self.field(&path, name, &child))
                    .collect::<Vec<_>>()
            })
            .collect();
        match (self.scene.kind, path.as_slice()) {
            (FileKind::Environment, []) => return self.names_of_other_environments(),
            (FileKind::Request | FileKind::Config, ["headers"]) => {
                add_missing(&mut items, self.header_names(": "))
            }
            (FileKind::Request, ["path_vars"]) => add_missing(&mut items, self.path_segments()),
            _ => {}
        }
        if !path.is_empty() {
            let learned = self.scene.learned.keys(&path, self.scene.path);
            add_missing(
                &mut items,
                learned.into_iter().map(|(name, key)| {
                    let shape = if key.is_container {
                        Shape::Container
                    } else {
                        Shape::Scalar
                    };
                    Suggestion::new(Kind::Learned, &name)
                        .insert(self.entry(&name, shape, false))
                        .detail(format!("in {}", shorten(&key.from, DETAIL_WIDTH)))
                        .doc(format!("Also used in {}.", key.from))
                }),
            );
        }
        items
    }

    fn entry(&self, name: &str, shape: Shape, is_list: bool) -> String {
        let name = scalar(name);
        match shape {
            Shape::Container if self.place.flow && is_list => format!("{name}: ["),
            Shape::Container if self.place.flow => format!("{name}: {{ "),
            Shape::Container if is_list => format!("{name}:\n  - "),
            Shape::Container => format!("{name}:\n  "),
            Shape::Text if !self.place.flow => format!("{name}: |\n  "),
            _ => format!("{name}: "),
        }
    }

    fn field(&self, path: &[&str], name: &str, node: &Node) -> Suggestion {
        let shape = schema::shape_of(path, name, node);
        let kind = match shape {
            Shape::Text => "block",
            _ => node.type_name(),
        };
        Suggestion::new(Kind::Field, name)
            .insert(self.entry(name, shape, node.type_name() == "list"))
            .detail(kind)
            .doc(describe(node, &node.values()))
    }

    fn header_names(&self, suffix: &'static str) -> impl Iterator<Item = Suggestion> {
        HEADERS.iter().map(move |header| {
            Suggestion::new(Kind::Header, header.name)
                .insert(format!("{}{suffix}", header.name))
                .doc(header.doc)
        })
    }

    fn path_segments(&self) -> Vec<Suggestion> {
        let url = self
            .lines
            .iter()
            .find_map(|line| line.strip_prefix("url:"))
            .unwrap_or_default();
        url.trim()
            .trim_matches(['"', '\''])
            .split(['/', '?', '#'])
            .filter_map(|segment| segment.strip_prefix(':'))
            .filter(|name| !name.is_empty())
            .map(|name| {
                Suggestion::new(Kind::Field, name)
                    .insert(self.entry(name, Shape::Scalar, false))
                    .detail("in the URL")
                    .doc(format!("Fills :{name} in the URL."))
            })
            .collect()
    }

    fn names_of_other_environments(&self) -> Vec<Suggestion> {
        let mut items = Vec::new();
        for environment in &self.scene.workspace.environments {
            let entries = environment.vars.iter().map(|(name, _)| {
                Suggestion::new(Kind::Variable, name)
                    .insert(self.entry(name, Shape::Scalar, false))
                    .detail(format!("in {}", environment.name))
                    .doc(format!("Defined in the {} environment.", environment.name))
            });
            add_missing(&mut items, entries);
        }
        items
    }

    fn items(&self) -> Option<Found> {
        let mut found = self.names()?;
        let values = self.values();
        if let Some(values) = values {
            found.passive = found.items.is_empty() && values.passive;
            found.end = values.end;
            found.start = values.start;
            found.query = values.query;
            add_missing(&mut found.items, values.items);
        }
        Some(found)
    }

    fn values(&self) -> Option<Found> {
        let path = self.place.keys();
        if matches!(path.as_slice(), ["name" | "description"]) {
            return None;
        }
        if let Some(found) = self.files(&path) {
            return Some(found);
        }
        let nodes = schema::nodes(self.scene.kind, &path);
        let mut items = self.known_values(&path, &nodes);
        let is_known = !items.is_empty();
        let is_eager = matches!(path.as_slice(), ["url"] | ["auth", ..]);
        if self.typed().is_empty() && !self.manual && !is_known && !is_eager {
            return None;
        }
        let is_closed = path == ["default_env"] || nodes.iter().any(Node::is_closed);
        if !is_closed {
            add_missing(&mut items, self.learned_values(&path));
            let named = variables::names(&self.scene.vars);
            items.extend(named.into_iter().map(|item| self.placeholder(item, true)));
        }
        self.found(items, !is_known)
    }

    fn finished(&self, text: &str) -> String {
        match self.place.quote {
            Some(quote) if self.after.first() == Some(&quote) => escape(text, quote),
            Some(quote) => format!("{}{quote}", escape(text, quote)),
            None => scalar(text),
        }
    }

    fn value(&self, kind: Kind, text: &str) -> Suggestion {
        Suggestion::new(kind, text).insert(self.finished(text))
    }

    fn known_values(&self, path: &[&str], nodes: &[Node]) -> Vec<Suggestion> {
        let texts = |texts: &[&str]| -> Vec<Suggestion> {
            texts
                .iter()
                .map(|text| self.value(Kind::Value, text))
                .collect()
        };
        match path {
            ["headers", ITEM, "key"] => return self.header_names("").collect(),
            ["headers", ITEM, "value"] => {
                let name = self.place.sibling("key").unwrap_or_default();
                return headers::find(name).map_or_else(Vec::new, |header| texts(header.values));
            }
            ["headers", name] => {
                return headers::find(name).map_or_else(Vec::new, |header| texts(header.values));
            }
            ["auth", "apikey", "name"] => {
                return texts(&["X-Api-Key", "Api-Key", "api_key", "Authorization"])
            }
            ["body", "content_type"] | [.., ITEM, "content_type"] => return texts(MEDIA_TYPES),
            ["default_env"] => {
                let environments = self.scene.workspace.environments.iter();
                return environments
                    .map(|environment| self.value(Kind::Value, &environment.name))
                    .collect();
            }
            _ => {}
        }
        nodes
            .iter()
            .flat_map(|node| {
                let default = node.default();
                node.values().into_iter().map(move |value| {
                    let detail = if default.as_deref() == Some(&value) {
                        "default"
                    } else {
                        ""
                    };
                    let insert = if node.is_boolean() {
                        value.clone()
                    } else {
                        self.finished(&value)
                    };
                    Suggestion::new(Kind::Value, value)
                        .insert(insert)
                        .detail(detail)
                        .doc(node.description())
                })
            })
            .collect()
    }

    fn learned_values(&self, path: &[&str]) -> Vec<Suggestion> {
        let kind = if path == ["url"] {
            Kind::Url
        } else {
            Kind::Learned
        };
        let typed = self.typed();
        self.scene
            .learned
            .values(path, self.scene.path)
            .into_iter()
            .filter(|(text, _)| matched(text, &typed).is_some())
            .map(|(text, from)| {
                self.value(kind, &text)
                    .detail(shorten(&from, DETAIL_WIDTH))
                    .doc(format!("{text}\n\nused in {from}"))
            })
            .collect()
    }

    fn files(&self, path: &[&str]) -> Option<Found> {
        let typed = self.typed();
        let is_attachment = typed.starts_with('@') && self.place.quote.is_some();
        let is_folder = path == ["grpc", "import_paths", ITEM];
        let is_file = match path {
            ["body", "file"]
            | ["grpc", "protos", ITEM]
            | ["options", "ca"]
            | ["options", "certificate", "cert" | "key" | "pfx"] => true,
            ["body", "multipart", ITEM, "value"] => self.place.sibling("type") == Some("file"),
            ["body", "multipart", _] => is_attachment,
            _ => is_folder,
        };
        if !is_file {
            return None;
        }
        let typed = typed.strip_prefix('@').unwrap_or(&typed);
        let base = self.scene.path.parent()?;
        let listing = paths::list(base, typed, is_folder);
        let items = listing
            .items
            .into_iter()
            .map(|item| match item.kind {
                Kind::File => {
                    let insert = match self.place.quote {
                        Some(_) => self.finished(&item.label),
                        None => item.label.clone(),
                    };
                    item.insert(insert)
                }
                _ => item,
            })
            .collect();
        Some(Found {
            start: self.before.len() - listing.name.chars().count(),
            end: self.before.len(),
            query: listing.name,
            items,
            passive: false,
        })
    }
}
