namespace SSDGuardian.Core.Formatting;

public static class ByteFormatter
{
    public static string FormatBytes(ulong bytes)
    {
        string[] units = ["B", "KB", "MB", "GB", "TB"];
        double value = bytes;
        int unit = 0;
        while (value >= 1024.0 && unit < units.Length - 1)
        {
            value /= 1024.0;
            unit++;
        }
        return unit == 0 ? $"{bytes} B" : $"{value:F2} {units[unit]}";
    }

    public static string FormatRate(double bytesPerSecond)
    {
        if (bytesPerSecond <= 0) return "0 B/s";
        if (bytesPerSecond < 1024) return $"{bytesPerSecond:F0} B/s";
        if (bytesPerSecond < 1024 * 1024) return $"{bytesPerSecond / 1024.0:F1} KB/s";
        if (bytesPerSecond < 1024 * 1024 * 1024) return $"{bytesPerSecond / (1024.0 * 1024.0):F2} MB/s";
        return $"{bytesPerSecond / (1024.0 * 1024.0 * 1024.0):F2} GB/s";
    }
}
