local M = {}

function M.check()
  local lazypost = require("lazypost")
  local cmd = lazypost.config().cmd
  vim.health.start("lazypost")
  if vim.fn.has("nvim-0.10") == 1 then
    vim.health.ok("Neovim " .. tostring(vim.version()))
  else
    vim.health.error("Neovim 0.10 or newer is needed")
  end
  if vim.fn.executable(cmd) == 1 then
    vim.health.ok(vim.trim(vim.fn.system({ cmd, "--version" })))
  else
    vim.health.error(cmd .. " was not found", {
      "curl -fsSL https://github.com/paulohbmatias/lazypost/releases/latest/download/install.sh | sh",
      "or set cmd in require('lazypost').setup()",
    })
  end
  local root = lazypost.root()
  if root then
    vim.health.ok("workspace: " .. root)
  else
    vim.health.info("no lazypost.yaml above the current file or folder")
  end
  if lazypost.schema("request") then
    vim.health.ok("YAML schemas: " .. vim.fs.dirname(lazypost.schema("request")))
  end
end

return M
