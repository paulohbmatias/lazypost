if vim.g.loaded_lazypost then
  return
end
vim.g.loaded_lazypost = true

local function argument(opts)
  return opts.args ~= "" and vim.fs.normalize(vim.fn.fnamemodify(opts.args, ":p")) or nil
end

vim.api.nvim_create_user_command("Lazypost", function(opts)
  require("lazypost").toggle({ root = argument(opts) })
end, { nargs = "?", complete = "dir", desc = "Toggle lazypost in a floating window" })

vim.api.nvim_create_user_command("LazypostRun", function(opts)
  require("lazypost").run(argument(opts))
end, { nargs = "?", complete = "file", desc = "Run a request, folder or workspace with lazypost run" })
