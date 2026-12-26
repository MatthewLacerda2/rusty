-- The stations' cameras are all active in the saved scene, which `make bench-scenes`
-- reads before Play's first tick (it takes eight at most; a later one is timed with `VIEW`).
-- Play draws from the first.

local Viewpoints = {}

function Viewpoints.Start(id)
    for n, camera in ipairs(Scene.GetChildren(id)) do
        if n > 1 then Scene.SetActive(camera, false) end
    end
end

return Viewpoints
