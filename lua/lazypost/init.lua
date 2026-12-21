local M = {}

local defaults = {
  cmd = "lazypost",
  width = 0.9,
  height = 0.9,
  border = "rounded",
  hide_key = "<C-q>",
  run_split = "botright 15split",
}

local config = vim.deepcopy(defaults)
local state = { buf = nil, win = nil, previous = nil }

function M.setup(opts)
  config = vim.tbl_deep_extend("force", vim.deepcopy(defaults), opts or {})
end

function M.config()
  return config
end

local function find_root(start)
  if not start or start == "" then
    return nil
  end
  local found = vim.fs.find("lazypost.yaml", { path = start, upward = true, type = "file" })[1]
  return found and vim.fs.dirname(found) or nil
end

local function current_file()
  local name = vim.api.nvim_buf_get_name(0)
  if name == "" or vim.bo.buftype ~= "" then
    return nil
  end
  return vim.fs.normalize(vim.fn.fnamemodify(name, ":p"))
end

function M.root(path)
  local file = path or current_file()
  local start = file and (vim.fn.isdirectory(file) == 1 and file or vim.fs.dirname(file))
  return find_root(start) or find_root(vim.fn.getcwd())
end

local function is_yaml(file)
  return file ~= nil and (file:match("%.ya?ml$") ~= nil)
end

local function open_terminal(cmd, opts)
  if vim.fn.has("nvim-0.11") == 1 then
    return vim.fn.jobstart(cmd, vim.tbl_extend("force", opts, { term = true }))
  end
  return vim.fn.termopen(cmd, opts)
end

local function visible()
  return state.win ~= nil and vim.api.nvim_win_is_valid(state.win)
end

local function running()
  return state.buf ~= nil and vim.api.nvim_buf_is_valid(state.buf)
end

local function show()
  local columns = vim.o.columns
  local lines = vim.o.lines - vim.o.cmdheight
  local width = math.max(20, math.floor(columns * config.width))
  local height = math.max(10, math.floor(lines * config.height))
  state.win = vim.api.nvim_open_win(state.buf, true, {
    relative = "editor",
    width = math.min(width, columns),
    height = math.min(height, lines),
    row = math.max(0, math.floor((lines - height) / 2) - 1),
    col = math.max(0, math.floor((columns - width) / 2)),
    style = "minimal",
    border = config.border,
    title = " lazypost ",
    title_pos = "center",
  })
  vim.cmd.startinsert()
end

function M.hide()
  if visible() then
    vim.api.nvim_win_hide(state.win)
  end
  state.win = nil
  if state.previous and vim.api.nvim_win_is_valid(state.previous) then
    vim.api.nvim_set_current_win(state.previous)
  end
end

function M.open(opts)
  opts = opts or {}
  if visible() then
    vim.api.nvim_set_current_win(state.win)
    vim.cmd.startinsert()
    return
  end
  state.previous = vim.api.nvim_get_current_win()
  if running() then
    return show()
  end
  local file = current_file()
  local root = opts.root or M.root()
  local cmd = { config.cmd }
  if root then
    table.insert(cmd, root)
  end
  if root and is_yaml(file) then
    vim.list_extend(cmd, { "--open", file })
  end
  if vim.fn.executable(config.cmd) ~= 1 then
    vim.notify("lazypost: " .. config.cmd .. " was not found, see :checkhealth lazypost", vim.log.levels.ERROR)
    return
  end
  state.buf = vim.api.nvim_create_buf(false, true)
  show()
  open_terminal(cmd, {
    cwd = root or vim.fn.getcwd(),
    env = { LAZYPOST_NVIM_PLUGIN = "1", LAZYPOST_NVIM_PROGRAM = vim.v.progpath },
    on_exit = function()
      vim.schedule(function()
        local buf = state.buf
        M.hide()
        state.buf = nil
        if buf and vim.api.nvim_buf_is_valid(buf) then
          vim.api.nvim_buf_delete(buf, { force = true })
        end
      end)
    end,
  })
  vim.bo[state.buf].filetype = "lazypost"
  if config.hide_key then
    vim.keymap.set({ "t", "n" }, config.hide_key, M.hide, { buffer = state.buf, desc = "Hide lazypost" })
  end
end

function M.toggle(opts)
  if visible() then
    return M.hide()
  end
  M.open(opts)
end

function M.edit(path)
  vim.schedule(function()
    M.hide()
    vim.cmd.stopinsert()
    vim.cmd.edit(vim.fn.fnameescape(path))
  end)
  return ""
end

function M.run(target)
  target = target or current_file() or M.root()
  if not target then
    vim.notify("lazypost: no request or workspace here", vim.log.levels.WARN)
    return
  end
  local cwd = M.root(target) or vim.fn.getcwd()
  vim.cmd(config.run_split)
  local buf = vim.api.nvim_create_buf(false, true)
  vim.api.nvim_win_set_buf(0, buf)
  open_terminal({ config.cmd, "run", target }, { cwd = cwd })
  vim.bo[buf].filetype = "lazypost-run"
  vim.keymap.set("n", "q", "<cmd>close<cr>", { buffer = buf, desc = "Close" })
end

function M.schema(name)
  return vim.api.nvim_get_runtime_file("schema/" .. name .. ".schema.json", false)[1]
end

return M
