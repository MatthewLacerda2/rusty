-- Behind `make library-previews OUT=<dir>`: every library material at 512 texels a metre, wear 0.3
-- and 1, as <OUT>/<material>_wear<w>_<view>.png: `sphere`, `plane` (three repeats) and `real` (4 m
-- of it). ONLY, when set, names the one material; it raises when nothing would be rendered. Bakes
-- land in assets/textures/, so the make verb runs this on a throwaway copy of the project.

local LIBRARY = "engine/textures/library/"

local function materials()
  local found = {}
  for _, o in ipairs(Texture.Ops()) do
    local name = o.path and o.path:match("^" .. LIBRARY .. "([%w_]+)%.graph%.json$")
    if name and (ONLY == nil or ONLY == name) then
      local tile
      for _, p in ipairs(o.params) do
        if p.name == "tile_m" then tile = p.default end
      end
      found[#found + 1] = { name = name, path = o.path, tile = tile }
    end
  end
  if #found == 0 then
    error("library-previews: no library material is named " .. tostring(ONLY))
  end
  return found
end

-- Whether the graph at `path` has a `metallic` output. Only that answer is caught:
-- any other failure of the probe is a broken graph, and raises.
local function has_metallic(path)
  local ok, err = pcall(Texture.Stats, { resolution = 16, nodes = {
    { id = "m", op = "graph", path = path } }, output = "m.metallic" }, 16)
  if ok then return true end
  if tostring(err):find('has no output "metallic"', 1, true) then return false end
  error(err, 0)
end

local function preview(id, file, opts)
  if Debug.PreviewMaterial(id, file, opts) == nil then
    error("library-previews: no GPU on this machine, nothing rendered")
  end
end

for _, m in ipairs(materials()) do
  local metallic = has_metallic(m.path)
  for _, wear in ipairs({ 0.3, 1 }) do
    local id = m.name .. "_wear" .. wear
    local outputs = { base_color = "m", normal = "m.normal", roughness = "m.roughness",
      occlusion = "m.occlusion" }
    if metallic then outputs.metallic = "m.metallic" end
    local recipe = { resolution = m.tile > 2 and 2048 or 1024, outputs = outputs, nodes = {
      { id = "m", op = "graph", path = m.path, params = { wear = wear } } } }
    Material.DefineAsset(id, { uv_mapping = "Triplanar", world_size = m.tile,
      maps = recipe })
    preview(id, OUT .. "/" .. id .. "_sphere.png", { resolution = 1024 })
    preview(id, OUT .. "/" .. id .. "_plane.png",
      { mesh = "plane", repeats = 3, resolution = 1024 })
    preview(id, OUT .. "/" .. id .. "_real.png", { mesh = "plane", resolution = 1024 })
    Harness.Log("previewed " .. id)
  end
end
