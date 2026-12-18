#ifndef GUARDIAN_FFI_H
#define GUARDIAN_FFI_H
#include <stdint.h>
#include <stdbool.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef struct GuardianEngineHandle GuardianEngineHandle;
uint32_t guardian_abi_version(void);
void guardian_string_free(char* ptr);
GuardianEngineHandle* guardian_engine_create(const char* config_json);
int32_t guardian_engine_start(GuardianEngineHandle* handle);
int32_t guardian_engine_stop(GuardianEngineHandle* handle);
void guardian_engine_destroy(GuardianEngineHandle* handle);
int32_t guardian_refresh_drives(GuardianEngineHandle* handle);
char* guardian_get_status_json(GuardianEngineHandle* handle);
char* guardian_get_drives_json(GuardianEngineHandle* handle);
char* guardian_get_processes_json(GuardianEngineHandle* handle, uint32_t limit);
char* guardian_get_timeseries_json(GuardianEngineHandle* handle);
char* guardian_get_patterns_json(GuardianEngineHandle* handle);
char* guardian_get_recommendations_json(GuardianEngineHandle* handle);
char* guardian_get_optimization_history_json(GuardianEngineHandle* handle, uint32_t limit);
char* guardian_execute_optimization(GuardianEngineHandle* handle, const char* id_utf8, bool dry_run, bool user_confirmed);
char* guardian_rollback_optimization(GuardianEngineHandle* handle, const char* token_utf8);
int32_t guardian_set_protection_profile(GuardianEngineHandle* handle, const char* profile_utf8);
int32_t guardian_set_auto_throttle(GuardianEngineHandle* handle, bool enabled);
char* guardian_get_system_storage_health_json(GuardianEngineHandle* handle);
char* guardian_throttle_process(GuardianEngineHandle* handle, uint32_t pid, uint64_t max_bytes_per_sec, bool user_confirmed);
char* guardian_unthrottle_process(GuardianEngineHandle* handle, uint32_t pid);
char* guardian_get_throttled_pids_json(GuardianEngineHandle* handle);
#ifdef __cplusplus
}
#endif
#endif
