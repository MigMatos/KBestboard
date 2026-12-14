using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Interop;

// An interactive, deterministic source for the physical DXGI lighting test.
// It captures nothing and never accesses HID or generates input events.
static class ScreenTest
{
    [STAThread]
    public static void Main()
    {
        var app = new Application();
        var window = new Window
        {
            Title = "Prueba de captura K500",
            WindowStartupLocation = WindowStartupLocation.CenterScreen,
            WindowState = WindowState.Maximized,
            Topmost = true,
            Background = Brushes.Red,
            Foreground = Brushes.White,
            FontFamily = new FontFamily("Segoe UI")
        };
        var panel = new StackPanel { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
        var zones = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(1, 0) };
        zones.GradientStops.Add(new GradientStop(Colors.Red, 0));
        zones.GradientStops.Add(new GradientStop(Colors.Red, 0.33));
        zones.GradientStops.Add(new GradientStop(Colors.Lime, 0.333));
        zones.GradientStops.Add(new GradientStop(Colors.Lime, 0.666));
        zones.GradientStops.Add(new GradientStop(Colors.Blue, 0.667));
        zones.GradientStops.Add(new GradientStop(Colors.Blue, 1));
        window.SourceInitialized += (s, e) => HwndSource.FromHwnd(new WindowInteropHelper(window).Handle).AddHook(delegate(IntPtr hwnd, int message, IntPtr wp, IntPtr lp, ref bool handled)
        {
            if (message == 0x8001)
            {
                var colors = new Brush[] { Brushes.Red, Brushes.Lime, Brushes.Blue, zones };
                window.Background = colors[Math.Max(0, Math.Min(3, wp.ToInt32()))];
                handled = true;
            }
            return IntPtr.Zero;
        });
        panel.Children.Add(new TextBlock { Text = "Prueba de iluminación por pantalla", FontSize = 28, Margin = new Thickness(12), Foreground = Brushes.White });
        panel.Children.Add(new TextBlock { Text = "Cambia el fondo. El teclado debería seguir el color en aproximadamente un segundo.", FontSize = 17, Margin = new Thickness(12), Foreground = Brushes.White });
        var buttons = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center };
        Action<string, Brush> button = (name, color) =>
        {
            var b = new Button { Content = name, Padding = new Thickness(24, 14, 24, 14), Margin = new Thickness(8), FontSize = 18 };
            b.Click += (s, e) => window.Background = color;
            buttons.Children.Add(b);
        };
        button("Rojo", Brushes.Red);
        button("Verde", Brushes.Lime);
        button("Azul", Brushes.Blue);
        button("Zonas RGB", zones);
        panel.Children.Add(buttons);
        var close = new Button { Content = "Cerrar prueba", Padding = new Thickness(18, 10, 18, 10), Margin = new Thickness(12), HorizontalAlignment = HorizontalAlignment.Center };
        close.Click += (s, e) => window.Close();
        panel.Children.Add(close);
        window.KeyDown += (s, e) => { if (e.Key == Key.Escape) window.Close(); };
        window.Content = panel;
        app.Run(window);
    }
}
