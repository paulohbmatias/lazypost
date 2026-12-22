# Themes and icons

lazypost paints its own background, so it looks the same in any terminal that supports
true color (Windows Terminal, WezTerm, Kitty, Alacritty, iTerm2, GNOME Terminal and most
others).

| Theme | |
|---|---|
| `tokyo-night` | dark, the default |
| `catppuccin-mocha` | dark |
| `kanagawa` | dark |
| `nord` | dark |
| `dracula` | dark |
| `everforest` | dark |
| `gruvbox` | dark |
| `catppuccin-latte` | light |

## Choosing a theme

`<space>T` opens the theme picker. Moving through the list repaints the whole interface,
`<CR>` keeps the theme and `<Esc>` goes back to the previous one. `:theme NAME` (or
`:colorscheme NAME`) switches directly.

The choice is saved in the user configuration file and used the next time lazypost starts:

| System | File |
|---|---|
| Windows | `%APPDATA%\lazypost\config.yaml` |
| Linux, macOS | `$XDG_CONFIG_HOME/lazypost/config.yaml`, or `~/.config/lazypost/config.yaml` |

```yaml
theme: catppuccin-mocha
```

`LAZYPOST_CONFIG_DIR` moves that file to another folder, and `LAZYPOST_THEME` overrides the
saved theme for one session:

```sh
LAZYPOST_THEME=nord lazypost
```

## Icons

There are two icon sets: `nerd`, with folder, send, copy and other pictures from a
[Nerd Font](https://www.nerdfonts.com), and `unicode`, with symbols any font has.

A terminal cannot say which font it uses, so lazypost starts with `nerd` only where a Nerd
Font is very likely: inside Neovim, in WezTerm, Kitty and Ghostty, or with `NERD_FONT=1`
set. Everywhere else it starts with `unicode`.

`<space>I` or `:icons nerd` changes it, and the choice is saved as `icons:` in the
configuration file. If you see boxes or question marks, the terminal font is not a Nerd
Font: `:icons unicode` brings the symbols back. `LAZYPOST_ICONS` overrides it for one
session.

## Adding a theme

A theme is one `Palette` in `src/tui/theme/palettes.rs`: background layers (`base`,
`mantle`, `surface`, `border`), three text levels (`text`, `subtle`, `muted`), the accent
used for focus and selection, six syntax colors and the color of visual selections in the
editor. Every widget reads colors through `theme::palette()`, so a new entry in the list is
all a theme needs.
