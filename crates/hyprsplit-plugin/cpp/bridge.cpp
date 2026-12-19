#include "bridge.hpp"

#include <hyprland/src/config/shared/actions/ConfigActions.hpp>
#include <hyprland/src/config/shared/workspace/WorkspaceRuleManager.hpp>
#include <hyprland/src/config/values/types/BoolValue.hpp>
#include <hyprland/src/config/values/types/IntValue.hpp>
#include <hyprland/src/desktop/state/FocusState.hpp>
#include <hyprland/src/desktop/state/WindowState.hpp>
#include <hyprland/src/desktop/view/window/Window.hpp>
#include <hyprland/src/event/EventBus.hpp>
#include <hyprland/src/ipc/s2/S2.hpp>
#include <hyprland/src/plugins/PluginAPI.hpp>
#include <hyprland/src/state/MonitorState.hpp>
#include <hyprland/src/state/WorkspaceQuery.hpp>
#include <hyprland/src/state/WorkspaceState.hpp>
#include <hyprland/src/state/workspace/PlacementController.hpp>
#include <hyprland/src/workspace/RegularWorkspace.hpp>

#include <algorithm>
#include <array>
#include <cctype>
#include <string>
#include <vector>

extern "C" {
#include <lauxlib.h>
#include <lua.h>
}

namespace {

struct PluginState {
    HANDLE handle = nullptr;
    SP<Config::Values::CIntValue> count;
    SP<Config::Values::CBoolValue> keepFocused;
    SP<Config::Values::CBoolValue> enableNotifications;
    SP<Config::Values::CBoolValue> enablePersistent;
    SP<Config::Values::CBoolValue> enableWrapping;
    SP<IPC::Socket1::SCommand> hyprctlCmd;
    SP<Event::CEventBus::CCustomEvent> customEvent;
    std::vector<CHyprSignalListener> listeners;
};

PluginState g_state;

constexpr std::array<const char*, 8> kDispatchers = {
    "split-workspace",
    "split-movetoworkspace",
    "split-movetoworkspacesilent",
    "split-cycleworkspaces",
    "split-changemonitor",
    "split-changemonitorsilent",
    "split-swapactiveworkspaces",
    "split-grabroguewindows",
};

constexpr std::array<std::pair<const char*, const char*>, 8> kLuaDispatchers = {{
    {"workspace", "split-workspace"},
    {"movetoworkspace", "split-movetoworkspace"},
    {"movetoworkspacesilent", "split-movetoworkspacesilent"},
    {"cycleworkspaces", "split-cycleworkspaces"},
    {"changemonitor", "split-changemonitor"},
    {"changemonitorsilent", "split-changemonitorsilent"},
    {"swapactiveworkspaces", "split-swapactiveworkspaces"},
    {"grabroguewindows", "split-grabroguewindows"},
}};

struct SnapshotStorage {
    std::vector<std::string> monitorNames;
    std::vector<HsMonitor> monitors;
    std::vector<HsWorkspace> workspaces;
    std::vector<HsWindow> windows;
    HsSnapshot view{};
};

HsConfig readConfig() {
    HsConfig cfg{};
    cfg.count = g_state.count ? static_cast<uint32_t>(std::max<int64_t>(1, g_state.count->value())) : 5;
    cfg.keep_focused = g_state.keepFocused ? g_state.keepFocused->value() : false;
    cfg.enable_notifications = g_state.enableNotifications ? g_state.enableNotifications->value() : false;
    cfg.enable_persistent_workspaces = g_state.enablePersistent ? g_state.enablePersistent->value() : true;
    cfg.enable_wrapping = g_state.enableWrapping ? g_state.enableWrapping->value() : true;
    return cfg;
}

PHLMONITOR findMonitorById(int64_t monitorId) {
    for (const auto& mon : State::monitorState()->monitors()) {
        if (mon && mon->m_id == monitorId)
            return mon;
    }
    return nullptr;
}

PHLWORKSPACE findNumberedWorkspace(uint32_t globalId) {
    return State::CWorkspaceQuery(*State::workspaceState())
        .numbered(Workspace::SWorkspaceNumberedID{globalId})
        .run();
}

PHLWORKSPACE getOrCreateWorkspace(uint32_t globalId, const PHLMONITOR& fallbackMon) {
    if (auto existing = findNumberedWorkspace(globalId))
        return existing;
    if (!fallbackMon)
        return nullptr;
    auto created = State::workspaceState()->createNumbered(
        Workspace::SWorkspaceNumberedID{globalId},
        fallbackMon,
        std::to_string(globalId),
        true
    );
    if (created)
        created->ready();
    return created;
}

SnapshotStorage captureSnapshot() {
    SnapshotStorage out;
    const auto focusedMon = Desktop::focusState()->monitor();

    const auto& mons = State::monitorState()->monitors();
    out.monitorNames.reserve(mons.size());
    out.monitors.reserve(mons.size());
    for (const auto& mon : mons) {
        if (!mon || !mon->m_enabled || mon->isMirror() || mon->m_id < 0)
            continue;
        out.monitorNames.push_back(mon->m_name);
        uint32_t activeWs = 1;
        if (mon->m_activeWorkspace) {
            if (auto num = mon->m_activeWorkspace->numberedID())
                activeWs = *num;
        }
        bool isFocused = focusedMon && focusedMon->m_id == mon->m_id;
        out.monitors.push_back(HsMonitor{
            mon->m_id,
            out.monitorNames.back().c_str(),
            activeWs,
            isFocused,
        });
    }

    for (const auto& ws : State::workspaceState()->workspacesCopy()) {
        if (!ws)
            continue;
        auto num = ws->numberedID();
        if (!num)
            continue;
        bool persistent = false;
        if (auto* regular = dynamic_cast<Workspace::CRegularWorkspace*>(ws.get()))
            persistent = regular->isPersistent();
        out.workspaces.push_back(HsWorkspace{
            *num,
            ws->monitorID(),
            static_cast<uint32_t>(std::max(0, ws->getWindowCount())),
            ws->hasUrgentWindow(),
            persistent,
        });
    }

    for (const auto& win : Desktop::windowState()->windows()) {
        if (!win)
            continue;
        uint32_t wsId = 0;
        if (win->m_workspace) {
            if (auto num = win->m_workspace->numberedID())
                wsId = *num;
        }
        out.windows.push_back(HsWindow{
            static_cast<uint64_t>(reinterpret_cast<uintptr_t>(win.get())),
            wsId,
            win->monitorID(),
            win->mapped(),
            (win->m_state & Desktop::View::WINDOW_STATE_PINNED) != Desktop::View::WINDOW_STATE_NONE,
            win->onSpecialWorkspace(),
        });
    }

    out.view.monitors = out.monitors.data();
    out.view.monitors_len = out.monitors.size();
    out.view.workspaces = out.workspaces.data();
    out.view.workspaces_len = out.workspaces.size();
    out.view.windows = out.windows.data();
    out.view.windows_len = out.windows.size();
    out.view.has_focused_monitor = focusedMon && focusedMon->m_id >= 0;
    out.view.focused_monitor = out.view.has_focused_monitor ? focusedMon->m_id : 0;
    return out;
}

void forwardEvent(const char* name) {
    auto snap = captureSnapshot();
    auto cfg = readConfig();
    hs_rust_on_event(name, &snap.view, &cfg);
}

SDispatchResult invokeDispatch(const char* name, const std::string& arg) {
    auto snap = captureSnapshot();
    auto cfg = readConfig();
    char* err = nullptr;
    bool ok = hs_rust_dispatch(name, arg.c_str(), &snap.view, &cfg, &err);
    SDispatchResult res{};
    res.success = ok;
    if (err) {
        res.error = err;
        hs_rust_free_string(err);
    }
    return res;
}

std::string stripHyprctlPrefix(const std::string& raw) {
    std::string_view view = raw;
    if (view.starts_with("hyprsplit"))
        view.remove_prefix(9);
    while (!view.empty() && std::isspace(static_cast<unsigned char>(view.front())))
        view.remove_prefix(1);
    return std::string(view);
}

int luaStatus(lua_State* L) {
    auto snap = captureSnapshot();
    auto cfg = readConfig();
    char* json = hs_rust_hyprctl("status", true, &snap.view, &cfg);
    if (json) {
        lua_pushstring(L, json);
        hs_rust_free_string(json);
    } else {
        lua_pushstring(L, "{}");
    }
    return 1;
}

std::string luaArgToString(lua_State* L) {
    if (lua_gettop(L) < 1 || lua_isnil(L, 1))
        return "";
    if (lua_isinteger(L, 1))
        return std::to_string(lua_tointeger(L, 1));
    const char* s = lua_tostring(L, 1);
    return s ? std::string(s) : "";
}

template <const char* DispatcherName>
int luaDispatch(lua_State* L) {
    auto arg = luaArgToString(L);
    auto res = invokeDispatch(DispatcherName, arg);
    if (!res.success && !res.error.empty())
        return luaL_error(L, "%s", res.error.c_str());
    lua_pushboolean(L, res.success ? 1 : 0);
    return 1;
}

constexpr char kDspWorkspace[] = "split-workspace";
constexpr char kDspMove[] = "split-movetoworkspace";
constexpr char kDspMoveSilent[] = "split-movetoworkspacesilent";
constexpr char kDspCycle[] = "split-cycleworkspaces";
constexpr char kDspChangeMon[] = "split-changemonitor";
constexpr char kDspChangeMonSilent[] = "split-changemonitorsilent";
constexpr char kDspSwap[] = "split-swapactiveworkspaces";
constexpr char kDspGrab[] = "split-grabroguewindows";

void registerLuaFunctions(HANDLE handle) {
    HyprlandAPI::addLuaFunction(handle, "hyprsplit", "workspace", luaDispatch<kDspWorkspace>);
    HyprlandAPI::addLuaFunction(handle, "hyprsplit", "movetoworkspace", luaDispatch<kDspMove>);
    HyprlandAPI::addLuaFunction(handle, "hyprsplit", "movetoworkspacesilent", luaDispatch<kDspMoveSilent>);
    HyprlandAPI::addLuaFunction(handle, "hyprsplit", "cycleworkspaces", luaDispatch<kDspCycle>);
    HyprlandAPI::addLuaFunction(handle, "hyprsplit", "changemonitor", luaDispatch<kDspChangeMon>);
    HyprlandAPI::addLuaFunction(handle, "hyprsplit", "changemonitorsilent", luaDispatch<kDspChangeMonSilent>);
    HyprlandAPI::addLuaFunction(handle, "hyprsplit", "swapactiveworkspaces", luaDispatch<kDspSwap>);
    HyprlandAPI::addLuaFunction(handle, "hyprsplit", "grabroguewindows", luaDispatch<kDspGrab>);
    HyprlandAPI::addLuaFunction(handle, "hyprsplit", "status", luaStatus);
}

void registerListeners() {
    auto& events = Event::bus()->m_events;
    g_state.listeners.push_back(events.monitor.added.listen([](PHLMONITOR) { forwardEvent("monitor_added"); }));
    g_state.listeners.push_back(events.monitor.removed.listen([](PHLMONITOR) { forwardEvent("monitor_removed"); }));
    g_state.listeners.push_back(events.monitor.focused.listen([](PHLMONITOR) { forwardEvent("monitor_focused"); }));
    g_state.listeners.push_back(events.config.reloaded.listen([]() { forwardEvent("config_reloaded"); }));
    g_state.listeners.push_back(events.workspace.active.listen([](PHLWORKSPACE) { forwardEvent("workspace_active"); }));
    g_state.listeners.push_back(events.window.open.listen([](PHLWINDOW) { forwardEvent("window_open"); }));
    g_state.listeners.push_back(events.window.close.listen([](PHLWINDOW) { forwardEvent("window_close"); }));
    g_state.listeners.push_back(events.window.moveToWorkspace.listen([](PHLWINDOW, PHLWORKSPACE) { forwardEvent("window_moved"); }));
    g_state.listeners.push_back(events.window.urgent.listen([](PHLWINDOW) { forwardEvent("window_urgent"); }));
}

} // namespace

extern "C" void hs_host_change_workspace(uint32_t global_id) {
    auto mon = Config::workspaceRuleMgr()->getBoundMonitorForWS(std::to_string(global_id));
    if (!mon)
        mon = Desktop::focusState()->monitor();
    if (!mon)
        return;
    if (auto ws = getOrCreateWorkspace(global_id, mon))
        (void)Config::Actions::changeWorkspace(ws);
}

extern "C" void hs_host_move_active_to_workspace(uint32_t global_id, bool silent) {
    auto mon = Desktop::focusState()->monitor();
    if (!mon)
        return;
    if (auto ws = getOrCreateWorkspace(global_id, mon))
        (void)Config::Actions::moveToWorkspace(ws, silent);
}

extern "C" void hs_host_move_window_to_workspace(uint64_t window_ptr, uint32_t global_id) {
    auto mon = Desktop::focusState()->monitor();
    auto ws = getOrCreateWorkspace(global_id, mon);
    if (!ws)
        return;
    for (const auto& win : Desktop::windowState()->windows()) {
        if (win && static_cast<uint64_t>(reinterpret_cast<uintptr_t>(win.get())) == window_ptr) {
            (void)Config::Actions::moveToWorkspace(ws, true, win);
            return;
        }
    }
}

extern "C" void hs_host_focus_monitor(int64_t monitor_id) {
    if (auto mon = findMonitorById(monitor_id))
        (void)Config::Actions::focusMonitor(mon);
}

extern "C" void hs_host_apply_workspace_rule(
    uint32_t global_id,
    const char* monitor_name,
    bool is_default,
    bool persistent
) {
    if (!monitor_name)
        return;
    Config::CWorkspaceRule rule;
    rule.m_workspaceString = std::to_string(global_id);
    rule.m_monitor = monitor_name;
    rule.m_isDefault = is_default;
    rule.m_isPersistent = persistent;
    Config::workspaceRuleMgr()->replaceOrAdd(std::move(rule));
}

extern "C" void hs_host_ensure_workspace_on_monitor(
    uint32_t global_id,
    int64_t monitor_id,
    bool persistent,
    bool switch_to_it,
    bool keep_focused
) {
    auto mon = findMonitorById(monitor_id);
    if (!mon)
        return;
    auto ws = findNumberedWorkspace(global_id);
    if (!ws && (persistent || switch_to_it)) {
        ws = State::workspaceState()->createNumbered(
            Workspace::SWorkspaceNumberedID{global_id},
            mon,
            std::to_string(global_id),
            true
        );
        if (ws)
            ws->ready();
    }
    if (!ws)
        return;
    if (auto* regular = dynamic_cast<Workspace::CRegularWorkspace*>(ws.get()))
        regular->setPersistent(persistent);
    if (ws->monitorID() != monitor_id)
        State::Workspace::placementController()->moveWorkspaceToMonitor(ws, mon, true, false, false);
    if (switch_to_it)
        mon->changeWorkspace(ws, false, true, keep_focused);
}

extern "C" void hs_host_swap_workspace_windows(uint32_t ws_a, uint32_t ws_b) {
    auto fallback = Desktop::focusState()->monitor();
    auto first = getOrCreateWorkspace(ws_a, fallback);
    auto second = getOrCreateWorkspace(ws_b, fallback);
    if (!first || !second || first == second)
        return;

    std::vector<PHLWINDOW> fromFirst;
    std::vector<PHLWINDOW> fromSecond;
    for (const auto& win : Desktop::windowState()->windows()) {
        if (!win || !win->mapped())
            continue;
        if ((win->m_state & Desktop::View::WINDOW_STATE_PINNED) != Desktop::View::WINDOW_STATE_NONE)
            continue;
        if (win->m_workspace == first)
            fromFirst.push_back(win);
        else if (win->m_workspace == second)
            fromSecond.push_back(win);
    }

    for (const auto& win : fromFirst)
        (void)Config::Actions::moveToWorkspace(second, true, win);
    for (const auto& win : fromSecond)
        (void)Config::Actions::moveToWorkspace(first, true, win);
}

extern "C" void hs_host_notify(const char* message) {
    if (!message || !g_state.handle)
        return;
    HyprlandAPI::addNotification(g_state.handle, message, CHyprColor{0.35, 0.72, 1.0, 1.0}, 2500.0f);
}

extern "C" void hs_host_emit_event(
    const char* reason,
    const char* monitor_name,
    uint32_t slot,
    uint32_t active_local,
    uint32_t active_global,
    const char* socket2_payload
) {
    if (socket2_payload && IPC::Socket2::sock())
        IPC::Socket2::sock()->postEvent(IPC::Socket2::SEvent{"hyprsplit", socket2_payload});
    if (g_state.customEvent && reason && monitor_name) {
        std::vector<Event::CEventBus::CCustomEvent::ValidVariant> args;
        args.emplace_back(std::string(reason));
        args.emplace_back(std::string(monitor_name));
        args.emplace_back(static_cast<int>(slot));
        args.emplace_back(static_cast<int>(active_local));
        args.emplace_back(static_cast<int>(active_global));
        (void)g_state.customEvent->emit(args);
    }
}

APICALL EXPORT std::string PLUGIN_API_VERSION() {
    return HYPRLAND_API_VERSION;
}

APICALL EXPORT PLUGIN_DESCRIPTION_INFO PLUGIN_INIT(HANDLE handle) {
    volatile auto clientHashFn = &__hyprland_api_get_client_hash;
    (void)clientHashFn;

    g_state.handle = handle;
    g_state.count = makeShared<Config::Values::CIntValue>(
        "plugin:hyprsplit:count",
        "Number of workspaces per monitor",
        5,
        Config::Values::SIntValueOptions{.min = 1, .max = 32}
    );
    g_state.keepFocused = makeShared<Config::Values::CBoolValue>(
        "plugin:hyprsplit:keep_focused",
        "Keep focus on the current monitor when syncing",
        false
    );
    g_state.enableNotifications = makeShared<Config::Values::CBoolValue>(
        "plugin:hyprsplit:enable_notifications",
        "Show notifications for split workspace actions",
        false
    );
    g_state.enablePersistent = makeShared<Config::Values::CBoolValue>(
        "plugin:hyprsplit:enable_persistent_workspaces",
        "Keep per-monitor workspaces alive when empty",
        true
    );
    g_state.enableWrapping = makeShared<Config::Values::CBoolValue>(
        "plugin:hyprsplit:enable_wrapping",
        "Wrap around when cycling local workspaces",
        true
    );

    HyprlandAPI::addConfigValueV2(handle, g_state.count);
    HyprlandAPI::addConfigValueV2(handle, g_state.keepFocused);
    HyprlandAPI::addConfigValueV2(handle, g_state.enableNotifications);
    HyprlandAPI::addConfigValueV2(handle, g_state.enablePersistent);
    HyprlandAPI::addConfigValueV2(handle, g_state.enableWrapping);

    for (const char* name : kDispatchers) {
        std::string dspName = name;
        HyprlandAPI::addDispatcherV2(handle, dspName, [dspName](std::string arg) {
            return invokeDispatch(dspName.c_str(), arg);
        });
    }

    registerLuaFunctions(handle);

    using EType = Event::CEventBus::CCustomEvent::eType;
    g_state.customEvent = makeShared<Event::CEventBus::CCustomEvent>(
        "hyprsplit.changed",
        std::vector<EType>{
            EType::TYPE_STRING,
            EType::TYPE_STRING,
            EType::TYPE_INT,
            EType::TYPE_INT,
            EType::TYPE_INT,
        }
    );
    HyprlandAPI::addEvent(handle, g_state.customEvent);

    g_state.hyprctlCmd = HyprlandAPI::registerHyprCtlCommand(
        handle,
        IPC::Socket1::SCommand{
            "hyprsplit",
            IPC::Socket1::COMMAND_MATCH_PREFIX,
            [](const IPC::Socket1::SRequest& req) -> IPC::Socket1::SResponse {
                auto snap = captureSnapshot();
                auto cfg = readConfig();
                auto args = stripHyprctlPrefix(req.command);
                char* out = hs_rust_hyprctl(args.c_str(), req.format == IPC::Socket1::FORMAT_JSON, &snap.view, &cfg);
                std::string reply = out ? std::string(out) : std::string("error");
                if (out)
                    hs_rust_free_string(out);
                return IPC::Socket1::SResponse{reply};
            },
        }
    );

    registerListeners();
    hs_rust_init();
    forwardEvent("init");

    return {"hyprsplit", "Per-monitor split workspaces in Rust", "dalmatheo", hs_rust_version()};
}

APICALL EXPORT void PLUGIN_EXIT() {
    g_state.listeners.clear();
    if (g_state.handle) {
        if (g_state.hyprctlCmd)
            HyprlandAPI::unregisterHyprCtlCommand(g_state.handle, g_state.hyprctlCmd);
        for (const auto& [luaName, _] : kLuaDispatchers)
            HyprlandAPI::removeLuaFunction(g_state.handle, "hyprsplit", luaName);
        HyprlandAPI::removeLuaFunction(g_state.handle, "hyprsplit", "status");
        HyprlandAPI::removeEvent(g_state.handle, "hyprsplit.changed");
        for (const char* name : kDispatchers)
            HyprlandAPI::removeDispatcher(g_state.handle, name);
    }
    g_state.hyprctlCmd.reset();
    g_state.customEvent.reset();
    g_state.count.reset();
    g_state.keepFocused.reset();
    g_state.enableNotifications.reset();
    g_state.enablePersistent.reset();
    g_state.enableWrapping.reset();
    g_state.handle = nullptr;
    hs_rust_exit();
}
