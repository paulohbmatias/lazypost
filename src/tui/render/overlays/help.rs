use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;

use crate::tui::actions::COMMANDS;
use crate::tui::app::App;
use crate::tui::hits::Target;
use crate::tui::input::keymap::{prefix_label, ALL};
use crate::tui::render::frame::{popup_block, scrollbar};
use crate::tui::render::layout::centered;
use crate::tui::theme::{bold, fg, palette};

const EDITOR: &[(&str, &str)] = &[
    (
        "i  (request pane or explorer)",
        "edit the request here; e opens $EDITOR instead",
    ),
    ("h j k l  w b e  W B E  ge", "move by character and word"),
    (
        "0 ^ $  gg G  5G  { }  %",
        "line, file, paragraph and bracket motions",
    ),
    ("f t F T  ; ,", "find a character on the line"),
    (
        "H M L  <C-d> <C-u> <C-f> <C-b>  zz zt zb",
        "screen motions and scrolling",
    ),
    ("i a I A o O", "insert; new lines keep the YAML indentation"),
    (
        "d c y > < gu gU g~ + motion",
        "operators: dw ciw yi\" >j gUiw",
    ),
    ("dd cc yy >> <<  D C Y  x X S", "line and shortcut forms"),
    ("iw aw i\" a' i( a{ i[ a<", "text objects"),
    (
        "p P  r  ~  J  u <C-r>  .",
        "paste, replace, case, join, undo, redo, repeat",
    ),
    ("v V", "visual and visual line, then any operator"),
    ("/ ? n N * #", "search"),
    ("s + text + label", "jump to any text on the screen"),
    ("K  on {{name}}", "show the value of the variable"),
    ("<C-o> <C-i>", "previous and next position, across requests"),
    ("<C-s>  :w  :wq  ZZ", "save, save and close"),
    (
        ":q  :q!  ZQ  :e!",
        "close, discard changes, reload from disk",
    ),
    (
        "<C-h> <C-j> <C-k> <C-l>  <space>",
        "leave the editor or use the leader, it stays open",
    ),
];

const READER: &[(&str, &str)] = &[
    (
        "every motion of the editor",
        "h j k l w b e f t % gg G H M L <C-d> /, with counts",
    ),
    (
        "v V  y yy yiw yi\" ya{  Y",
        "select and copy; nothing can change the text",
    ),
    ("gj gk", "move through a wrapped line"),
    (
        "za zo zc zM zR",
        "fold and unfold objects, arrays and blocks",
    ),
    (
        "K",
        "open the value under the cursor in a window; on {{name}}, the variable",
    ),
    ("<space>w  :set wrap", "wrap long lines inside the pane"),
    (
        "<CR> r  H L  [ ]  i",
        "send, switch request tabs, sections, edit",
    ),
    (
        "yc yP yu yp  yA",
        "copy as curl / Postman / URL / path, the whole pane",
    ),
    ("<space>?", "this help (? searches backward here)"),
];

const MOUSE: &[(&str, &str)] = &[
    ("click", "press buttons, choose requests, tabs and sections"),
    ("drag", "select text; on a border, resize the panes"),
    (
        "double / triple click",
        "select a word / a line; keep a tab open",
    ),
    ("right click", "menu for the request, folder, tab or pane"),
    ("middle click", "close a tab"),
    ("wheel", "scroll what is under the pointer"),
    (
        ":set nomouse",
        "give the mouse back to the terminal; Shift+drag also does",
    ),
];

const SCRIPT_API: &[(&str, &str)] = &[
    (
        "pm.test(name, fn)",
        "record a test, fn may take done or be async",
    ),
    ("pm.expect(value).to...", "chai BDD assertions"),
    (
        "pm.response",
        "code status headers json() text() responseTime",
    ),
    (
        "pm.response.to.have.status(200)",
        "response assertions: header jsonBody jsonSchema",
    ),
    (
        "pm.request",
        "method url headers body, editable in pre scripts",
    ),
    (
        "pm.environment / pm.collectionVariables",
        "get set unset has, saved to state",
    ),
    (
        "pm.variables / pm.globals",
        "local for this run / saved to state",
    ),
    ("pm.sendRequest(req, cb) / await", "send another request"),
    (
        "pm.execution.setNextRequest(name)",
        "jump in the runner, null stops",
    ),
    (
        "pm.execution.skipRequest()",
        "skip sending from a pre script",
    ),
    ("console.log / warn / error", "write to the console tab"),
    ("require(name)", "lodash crypto-js moment uuid chai ajv tv4"),
    ("_ CryptoJS atob btoa tests[]", "Postman sandbox globals"),
];

pub fn render(frame: &mut Frame, area: Rect, app: &App, scroll: usize) {
    let popup = centered(area, 78, 86);
    frame.render_widget(Clear, popup);
    app.hits.add(popup, Target::Popup);
    let lines = lines();
    let visible = usize::from(popup.height.saturating_sub(2));
    let top = scroll.min(lines.len().saturating_sub(visible));
    let block = popup_block("Help")
        .title_bottom(Line::styled(" j/k scroll · q close ", fg(palette().muted)));
    frame.render_widget(
        Paragraph::new(lines.clone())
            .block(block)
            .scroll((top as u16, 0)),
        popup,
    );
    scrollbar(frame, popup, lines.len(), top, visible);
}

fn lines() -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    for keymap in ALL {
        let title = match keymap.prefix {
            Some(prefix) => format!("{} ({} …)", keymap.title, prefix_label(prefix)),
            None => keymap.title.to_string(),
        };
        lines.push(Line::styled(title, bold(palette().magenta)));
        for binding in keymap.bindings {
            lines.push(entry(&binding.label(), binding.description));
        }
        lines.push(Line::default());
    }
    lines.push(Line::styled("Counts", bold(palette().magenta)));
    lines.push(entry(
        "5j  3n  2gt",
        "prefix a motion with a number to repeat it",
    ));
    lines.push(Line::default());
    lines.push(Line::styled(
        "Request and response panes",
        bold(palette().magenta),
    ));
    lines.extend(
        READER
            .iter()
            .map(|(usage, description)| entry(usage, description)),
    );
    lines.push(Line::default());
    lines.push(Line::styled("Mouse", bold(palette().magenta)));
    lines.extend(
        MOUSE
            .iter()
            .map(|(usage, description)| entry(usage, description)),
    );
    lines.push(Line::default());
    lines.push(Line::styled("Editor (i)", bold(palette().magenta)));
    lines.extend(
        EDITOR
            .iter()
            .map(|(usage, description)| entry(usage, description)),
    );
    lines.push(Line::default());
    lines.push(Line::styled("Commands", bold(palette().magenta)));
    lines.extend(
        COMMANDS
            .iter()
            .map(|(usage, description)| entry(usage, description)),
    );
    lines.push(Line::default());
    lines.push(Line::styled(
        "Scripts (Postman JavaScript)",
        bold(palette().magenta),
    ));
    lines.extend(
        SCRIPT_API
            .iter()
            .map(|(usage, description)| entry(usage, description)),
    );
    lines
}

fn entry(keys: &str, description: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {keys:<38}"), fg(palette().cyan)),
        Span::styled(description.to_string(), fg(palette().text)),
    ])
}
