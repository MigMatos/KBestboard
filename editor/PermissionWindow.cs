using System;
using System.IO;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Interop;

namespace K500
{
    sealed class PermissionWindow : Window
    {
        [System.Runtime.InteropServices.DllImport("shell32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] static extern uint ExtractIconEx(string path, int index, out IntPtr large, out IntPtr small, uint count);
        [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool DestroyIcon(IntPtr icon);
        readonly string requestId;
        bool decided;
        public PermissionWindow(string id)
        {
            requestId = id;
            Title = "KBestboard";
            Width = 520; SizeToContent = SizeToContent.Height;
            ResizeMode = ResizeMode.NoResize; WindowStartupLocation = WindowStartupLocation.CenterScreen;
            Background = Ui.Brush("#080C12"); Foreground = Ui.Brush("#E4EAF5"); FontFamily = new FontFamily("Segoe UI");
            using (var stream = System.Reflection.Assembly.GetExecutingAssembly().GetManifestResourceStream("Theme.xaml"))
                Resources.MergedDictionaries.Add((ResourceDictionary)System.Windows.Markup.XamlReader.Load(stream));
            Content = Ui.Card(Ui.Text("Comprobando solicitud…", 20));
            Loaded += async (s, e) => await LoadRequest();
            var watch = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
            watch.Tick += async (s, e) => { if (decided) { watch.Stop(); return; } try { await Bridge.Call(J.Obj("op", "api.prompt", "request_id", requestId)); } catch (InvalidOperationException) { watch.Stop(); decided = true; Close(); } catch { } };
            Loaded += (s, e) => watch.Start();
            Closing += async (s, e) => { if (!decided) { e.Cancel = true; await Decide("deny", 1); } };
        }
        async Task LoadRequest()
        {
            try
            {
                var p = J.D(await Bridge.Call(J.Obj("op", "api.prompt", "request_id", requestId)));
                I18n.SetLanguage(J.S(p["language"]));
                Title = "KBestboard";
                var peer = J.D(p["peer"]);
                var body = new StackPanel { Margin = new Thickness(26) };
                var heading = new DockPanel();
                try
                {
                    IntPtr large, small;
                    uint count = ExtractIconEx(J.S(peer["executable"]), 0, out large, out small, 1);
                    try
                    {
                        IntPtr handle = large != IntPtr.Zero ? large : small;
                        if (count > 0 && handle != IntPtr.Zero)
                        {
                            var bitmap = Imaging.CreateBitmapSourceFromHIcon(handle, Int32Rect.Empty, System.Windows.Media.Imaging.BitmapSizeOptions.FromEmptyOptions()); bitmap.Freeze();
                            var image = new Image { Source = bitmap, Width = 36, Height = 36 };
                            var border = new Border { Child = image, BorderBrush = Ui.Brush("#42584E"), BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(10), Padding = new Thickness(10), Margin = new Thickness(0, 0, 16, 16) };
                            DockPanel.SetDock(border, Dock.Left); heading.Children.Add(border);
                        }
                    }
                    finally { if (large != IntPtr.Zero) DestroyIcon(large); if (small != IntPtr.Zero) DestroyIcon(small); }
                }
                catch { }
                heading.Children.Add(Ui.UserText(J.S(p["name"]), 23)); body.Children.Add(heading);
                body.Children.Add(Ui.Text("Esta aplicación está intentando acceder a las configuraciones de tu teclado K500-B94.", 16));
                body.Children.Add(Ui.UserText(J.S(peer["executable"]), 12, "#A9B9CF"));
                body.Children.Add(Ui.Text(J.S(p["kind"]) == "plugin" ? "Plugin · " + J.A(p["keys"]).Count + " teclas reservadas. Sólo dibujará en perfiles que lo permitan." : "Podrá crear y activar sus propios subperfiles mientras esté en ejecución.", 13, "#89C6AA"));
                if (J.S(p["kind"]) == "plugin" && p.ContainsKey("key_labels")) {
                    string labels = String.Join(" \u00b7 ", J.A(p["key_labels"]).ConvertAll(J.S));
                    body.Children.Add(new Expander { Header = "Ver teclas autorizadas", Content = Ui.Text(labels, 12) });
                }
                body.Children.Add(Ui.Button("Aceptar", async () => await Decide("always", 1)));
                body.Children.Add(Ui.Button("Aceptar únicamente esta sesión", async () => await Decide("session", 1)));
                var hours = Ui.Field("1", 70);
                body.Children.Add(Ui.Row(hours, Ui.Button("Aceptar durante estas horas", async () => { int n; if (Int32.TryParse(hours.Text, out n) && n >= 1 && n <= 8760) await Decide("hours", n); else hours.BorderBrush = Brushes.IndianRed; })));
                var reject = Ui.Button("Rechazar", async () => await Decide("deny", 1)); reject.IsCancel = true; body.Children.Add(reject);
                body.Children.Add(Ui.Text("Puedes revocar el acceso en Extensiones → Aplicaciones y plugins.", 12, "#A9B9CF"));
                Content = body;
                var args = Environment.GetCommandLineArgs(); int shot = Array.IndexOf(args, "--permission-screenshot");
                if (shot >= 0 && shot + 1 < args.Length)
                {
                    await Task.Delay(150); UpdateLayout();
                    var image = new System.Windows.Media.Imaging.RenderTargetBitmap((int)ActualWidth, (int)ActualHeight, 96, 96, PixelFormats.Pbgra32); image.Render(this);
                    var encoder = new System.Windows.Media.Imaging.PngBitmapEncoder(); encoder.Frames.Add(System.Windows.Media.Imaging.BitmapFrame.Create(image));
                    using (var file = File.Create(args[shot + 1])) encoder.Save(file);
                    await Decide("deny", 1);
                }
            }
            catch { decided = true; Close(); }
        }
        async Task Decide(string decision, int hours)
        {
            try { await Bridge.Call(J.Obj("op", "api.decide", "request_id", requestId, "decision", decision, "hours", hours)); decided = true; Close(); }
            catch (Exception e) { MessageBox.Show(this, e.Message, "KBestboard"); }
        }
    }
}
