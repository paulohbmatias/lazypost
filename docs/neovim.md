# Neovim

lazypost ships a Neovim plugin in this repository, in the spirit of the lazygit integration in
LazyVim: lazypost opens in a floating terminal, files you open from it land in the Neovim around
it, and the session keeps running in the background while you edit.

Requires Neovim 0.10 or newer and `lazypost` on the `PATH` (see [Install](../README.md#install)).

## Install

With [lazy.nvim](https://github.com/folke/lazy.nvim), which LazyVim uses, add a file such as
`~/.config/nvim/lua/plugins/lazypost.lua`:

```lua
return {
  "paulohbmatias/lazypost",
  cmd = { "Lazypost", "LazypostRun" },
  keys = {
    { "<leader>P", "<cmd>Lazypost<cr>", desc = "lazypost" },
  },
  opts = {},
}
```

Any other plugin manager works the same way: the repository root is the plugin, with
`plugin/lazypost.lua` and `lua/lazypost/`. `:checkhealth lazypost` checks the setup.

## Commands

| Command | What it does |
|---|---|
| `:Lazypost [DIR]` | toggle lazypost in a floating window |
| `:LazypostRun [PATH]` | run the current request, a folder or a workspace with `lazypost run` in a split (`q` closes it) |

`:Lazypost` opens the workspace of the current file: the nearest folder with `lazypost.yaml`
above it, or above the working directory. When the current buffer is a request, lazypost starts
with that request selected.

## Inside the floating window

| Keys | What they do |
|---|---|
| `gf` or `<space>E` (or `e` in the explorer) | open the request file in this Neovim; the window hides and lazypost keeps running |
| `<C-q>` | hide the window, `:Lazypost` brings the same session back |
| `q` | quit lazypost and close the window |

Edit and save the YAML in Neovim and lazypost reloads it on its own: toggle back and send.

## Options

```lua
require("lazypost").setup({
  cmd = "lazypost",
  width = 0.9,
  height = 0.9,
  border = "rounded",
  hide_key = "<C-q>",
  run_split = "botright 15split",
})
```

`hide_key = false` leaves the key alone.

## YAML completion

The plugin carries the JSON schemas, so `yamlls` can complete and validate the files. In
LazyVim, for example:

```lua
{
  "neovim/nvim-lspconfig",
  opts = function(_, opts)
    local schema = require("lazypost").schema
    opts.servers = opts.servers or {}
    opts.servers.yamlls = vim.tbl_deep_extend("force", opts.servers.yamlls or {}, {
      settings = {
        yaml = {
          schemas = {
            [schema("workspace")] = "lazypost.yaml",
            [schema("folder")] = "**/folder.yaml",
            [schema("request")] = { "my-api/**/*.yaml" },
          },
        },
      },
    })
  end,
}
```

Replace `my-api` with your workspace folders.

## Without the plugin

lazypost notices when it runs inside Neovim's terminal (`$NVIM` is set): `gf` then opens the file
in that Neovim with `nvim --server $NVIM --remote` instead of starting a second editor.
`$LAZYPOST_EDITOR` overrides this, and `$LAZYPOST_NVIM_PROGRAM` names the `nvim` binary when it
is not on the `PATH`.
