using System;
using System.Collections;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Data;

namespace K500
{
    static class I18n
    {
        public static readonly string[] Codes = { "en", "es", "ko", "zh-CN", "ru" };
        public static readonly string[] Names = { "English", "Español", "한국어", "简体中文", "Русский" };
        static Dictionary<string, string> catalog = new Dictionary<string, string>();
        static Dictionary<string, string> english = new Dictionary<string, string>();
        static Regex fragments;
        public static string Language = "en";
        public static readonly DependencyProperty PreserveProperty = DependencyProperty.RegisterAttached("Preserve", typeof(bool), typeof(I18n), new FrameworkPropertyMetadata(false, FrameworkPropertyMetadataOptions.Inherits));
        static I18n()
        {
            EventManager.RegisterClassHandler(typeof(FrameworkElement), FrameworkElement.LoadedEvent, new RoutedEventHandler((s,e) => LocalizeOne(s as DependencyObject)));
            SetLanguage("en");
        }
        static Dictionary<string,string> Load(string code)
        {
            using (var stream = typeof(I18n).Assembly.GetManifestResourceStream("locale." + code + ".json"))
            {
                if (stream == null) return new Dictionary<string,string>();
                using (var reader = new StreamReader(stream)) return J.D(J.Parse(reader.ReadToEnd())).ToDictionary(p => p.Key, p => J.S(p.Value));
            }
        }
        public static void SetLanguage(string code)
        {
            Language = Codes.Contains(code) ? code : "en";
            english = Load("en"); catalog = Load(Language);
            fragments = new Regex(String.Join("|", english.Keys.Where(k => k.Length >= 6 && k.Length <= 160).OrderByDescending(k => k.Length).Select(Regex.Escape)));
            CultureInfo.CurrentUICulture = CultureInfo.GetCultureInfo(Language);
        }
        public static string T(string source)
        {
            if (String.IsNullOrEmpty(source)) return source;
            string value;
            if (catalog.TryGetValue(source, out value)) return value;
            if (english.TryGetValue(source, out value)) return value;
            // Legacy UI messages contain variable values; translate fixed fragments only.
            return fragments.Replace(source, match => catalog.ContainsKey(match.Value) ? catalog[match.Value] : english[match.Value]);
        }
        public static void Preserve(DependencyObject value) { value.SetValue(PreserveProperty, true); }
        static void LocalizeOne(DependencyObject value)
        {
            if (value == null || (bool)value.GetValue(PreserveProperty)) return;
            var text = value as TextBlock; if (text != null) text.Text = T(text.Text);
            var header = value as HeaderedContentControl; if (header != null && header.Header is string) header.Header = T((string)header.Header);
            var content = value as ContentControl;
            if (content != null && content.Content is string) content.Content = T((string)content.Content);
            var element = value as FrameworkElement; if (element != null && element.ToolTip is string) element.ToolTip = T((string)element.ToolTip);
            var window = value as Window; if (window != null) window.Title = T(window.Title);
        }
        public static void Localize(DependencyObject value)
        {
            LocalizeOne(value);
            foreach (var child in LogicalTreeHelper.GetChildren(value)) { var dependency = child as DependencyObject; if (dependency != null) Localize(dependency); }
        }
        public static DataTemplate ItemTemplate()
        {
            var text = new FrameworkElementFactory(typeof(TextBlock));
            text.SetBinding(TextBlock.TextProperty, new Binding { Converter = new TranslationConverter() });
            return new DataTemplate { VisualTree = text };
        }
        sealed class TranslationConverter : IValueConverter
        {
            public object Convert(object value, Type type, object parameter, CultureInfo culture) { return T(J.S(value)); }
            public object ConvertBack(object value, Type type, object parameter, CultureInfo culture) { return Binding.DoNothing; }
        }
    }
}
