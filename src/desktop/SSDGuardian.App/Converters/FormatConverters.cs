using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Data;
using SSDGuardian.Core.Formatting;

namespace SSDGuardian.App.Converters;

public sealed class BytesToStringConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value switch
        {
            ulong u => ByteFormatter.FormatBytes(u),
            long l when l >= 0 => ByteFormatter.FormatBytes((ulong)l),
            _ => "0 B"
        };

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class RateToStringConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is double d ? ByteFormatter.FormatRate(d) : "0 B/s";

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class BoolToVisibilityConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language)
    {
        bool flag = value switch
        {
            bool b => b,
            string s => !string.IsNullOrWhiteSpace(s),
            _ => value is not null
        };
        if (parameter is string p && p == "Invert") flag = !flag;
        return flag ? Visibility.Visible : Visibility.Collapsed;
    }

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class NullableToStringConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value?.ToString() ?? "Unavailable";

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}
