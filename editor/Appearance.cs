using System;
using System.IO;
using System.Text.RegularExpressions;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Markup;
using System.Windows.Media;

namespace K500
{
    public partial class StudioWindow
    {
        bool? loadedLightTheme;
        void ApplyTheme()
        {
            bool light = Settings.ContainsKey("light_theme") && J.B(Settings["light_theme"]);
            Ui.LightTheme = light;
            if (loadedLightTheme == light) return;
            using (var stream = System.Reflection.Assembly.GetExecutingAssembly().GetManifestResourceStream("Theme.xaml"))
            using (var reader = new StreamReader(stream))
            {
                string xaml = reader.ReadToEnd();
                xaml = Regex.Replace(xaml, "#[A-Fa-f0-9]{6,8}", m => Ui.ThemeColor(m.Value));
                Resources.MergedDictionaries.Clear();
                Resources.MergedDictionaries.Add((ResourceDictionary)XamlReader.Parse(xaml));
            }
            Foreground = Ui.Brush("#DCE2EF");
            loadedLightTheme = light;
        }
        static object NavHeader(string glyph, string label)
        {
            return Ui.Row(new TextBlock { Text = glyph, FontFamily = new FontFamily("Segoe MDL2 Assets"), FontSize = 14, Margin = new Thickness(0, 1, 8, 0) }, new TextBlock { Text = label });
        }
    }
}
