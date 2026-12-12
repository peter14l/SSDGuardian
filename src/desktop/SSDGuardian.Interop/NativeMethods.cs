using Microsoft.Win32.SafeHandles;
using System.Runtime.InteropServices;

namespace SSDGuardian.Interop;

public sealed class GuardianEngineSafeHandle : SafeHandleZeroOrMinusOneIsInvalid
{
    public GuardianEngineSafeHandle() : base(ownsHandle: true) { }

    protected override bool ReleaseHandle()
    {
        NativeMethods.guardian_engine_destroy(handle);
        return true;
    }
}

public static class NativeMethods
{
    public const uint ExpectedAbiVersion = 1;
    private const string DllName = "guardian_ffi.dll";

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern uint guardian_abi_version();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void guardian_string_free(IntPtr ptr);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern GuardianEngineSafeHandle guardian_engine_create(
        [MarshalAs(UnmanagedType.LPUTF8Str)] string? configJson);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern int guardian_engine_start(GuardianEngineSafeHandle handle);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern int guardian_engine_stop(GuardianEngineSafeHandle handle);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void guardian_engine_destroy(IntPtr handle);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern int guardian_refresh_drives(GuardianEngineSafeHandle handle);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_get_status_json(GuardianEngineSafeHandle handle);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_get_drives_json(GuardianEngineSafeHandle handle);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_get_processes_json(GuardianEngineSafeHandle handle, uint limit);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_get_timeseries_json(GuardianEngineSafeHandle handle);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_get_patterns_json(GuardianEngineSafeHandle handle);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_get_recommendations_json(GuardianEngineSafeHandle handle);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_get_optimization_history_json(GuardianEngineSafeHandle handle, uint limit);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_execute_optimization(
        GuardianEngineSafeHandle handle,
        [MarshalAs(UnmanagedType.LPUTF8Str)] string idUtf8,
        [MarshalAs(UnmanagedType.I1)] bool dryRun,
        [MarshalAs(UnmanagedType.I1)] bool userConfirmed);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_rollback_optimization(
        GuardianEngineSafeHandle handle,
        [MarshalAs(UnmanagedType.LPUTF8Str)] string tokenUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern int guardian_set_protection_profile(
        GuardianEngineSafeHandle handle,
        [MarshalAs(UnmanagedType.LPUTF8Str)] string profileUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern int guardian_set_auto_throttle(
        GuardianEngineSafeHandle handle,
        [MarshalAs(UnmanagedType.I1)] bool enabled);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_get_system_storage_health_json(GuardianEngineSafeHandle handle);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_throttle_process(
        GuardianEngineSafeHandle handle,
        uint pid,
        ulong maxBytesPerSec,
        [MarshalAs(UnmanagedType.I1)] bool userConfirmed);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_unthrottle_process(
        GuardianEngineSafeHandle handle,
        uint pid);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr guardian_get_throttled_pids_json(GuardianEngineSafeHandle handle);

    /// <summary>
    /// Marshals a Rust-allocated UTF-8 C string to a managed string and always frees the native pointer.
    /// </summary>
    public static string ConsumeUtf8String(IntPtr ptr)
    {
        if (ptr == IntPtr.Zero) return string.Empty;
        try
        {
            return Marshal.PtrToStringUTF8(ptr) ?? string.Empty;
        }
        finally
        {
            guardian_string_free(ptr);
        }
    }
}
