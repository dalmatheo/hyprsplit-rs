#pragma once

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
    uint32_t count;
    bool keep_focused;
    bool enable_notifications;
    bool enable_persistent_workspaces;
    bool enable_wrapping;
} HsConfig;

typedef struct {
    int64_t id;
    const char* name;
    uint32_t active_workspace;
    bool focused;
} HsMonitor;

typedef struct {
    uint32_t id;
    int64_t monitor_id;
    uint32_t windows;
    bool urgent;
    bool persistent;
} HsWorkspace;

typedef struct {
    uint64_t address;
    uint32_t workspace_id;
    int64_t monitor_id;
    bool mapped;
    bool pinned;
    bool special;
} HsWindow;

typedef struct {
    const HsMonitor* monitors;
    size_t monitors_len;
    const HsWorkspace* workspaces;
    size_t workspaces_len;
    const HsWindow* windows;
    size_t windows_len;
    bool has_focused_monitor;
    int64_t focused_monitor;
} HsSnapshot;

void hs_rust_init(void);
void hs_rust_exit(void);
void hs_rust_on_event(const char* event_name, const HsSnapshot* snap, const HsConfig* cfg);
bool hs_rust_dispatch(
    const char* dispatcher,
    const char* arg,
    const HsSnapshot* snap,
    const HsConfig* cfg,
    char** err_out
);
char* hs_rust_hyprctl(
    const char* args,
    bool json_format,
    const HsSnapshot* snap,
    const HsConfig* cfg
);
void hs_rust_free_string(char* ptr);
const char* hs_rust_version(void);

void hs_host_change_workspace(uint32_t global_id);
void hs_host_move_active_to_workspace(uint32_t global_id, bool silent);
void hs_host_move_window_to_workspace(uint64_t window_ptr, uint32_t global_id);
void hs_host_focus_monitor(int64_t monitor_id);
void hs_host_apply_workspace_rule(
    uint32_t global_id,
    const char* monitor_name,
    bool is_default,
    bool persistent
);
void hs_host_ensure_workspace_on_monitor(
    uint32_t global_id,
    int64_t monitor_id,
    bool persistent,
    bool switch_to_it,
    bool keep_focused
);
void hs_host_swap_workspace_windows(uint32_t ws_a, uint32_t ws_b);
void hs_host_notify(const char* message);
void hs_host_emit_event(
    const char* reason,
    const char* monitor_name,
    uint32_t slot,
    uint32_t active_local,
    uint32_t active_global,
    const char* socket2_payload
);

#ifdef __cplusplus
}
#endif
