-- Only needed if ecosystem.enforce_permissions = true:
-- hl.permission("/usr/(bin|local/bin)/hyprpm", "plugin", "allow")

hl.on("hyprland.start", function()
    hl.exec_cmd("hyprpm reload -n")
end)

hl.config({
    plugin = {
        hyprsplit = {
            count = 5,
            keep_focused = false,
            enable_notifications = false,
            enable_persistent_workspaces = true,
            enable_wrapping = true,
        },
    },
})

local mod = "SUPER"

for i = 1, 5 do
    hl.bind(mod .. " + " .. i, function()
        hl.plugin.hyprsplit.workspace(i)
    end)
    hl.bind(mod .. " + SHIFT + " .. i, function()
        hl.plugin.hyprsplit.movetoworkspacesilent(i)
    end)
end

hl.bind(mod .. " + mouse_down", function()
    hl.plugin.hyprsplit.cycleworkspaces("+1")
end)
hl.bind(mod .. " + mouse_up", function()
    hl.plugin.hyprsplit.cycleworkspaces("-1")
end)

hl.bind(mod .. " + Tab", function()
    hl.plugin.hyprsplit.workspace("previous")
end)
hl.bind(mod .. " + M", function()
    hl.plugin.hyprsplit.swapactiveworkspaces("next")
end)
hl.bind(mod .. " + SHIFT + M", function()
    hl.plugin.hyprsplit.changemonitor("next")
end)
hl.bind(mod .. " + G", function()
    hl.plugin.hyprsplit.grabroguewindows()
end)

hl.on("hyprsplit.changed", function(reason, monitor, slot, active_local, active_global)
    -- React to split workspace updates in Lua if needed.
    _ = { reason, monitor, slot, active_local, active_global }
end)
