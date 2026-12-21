using System;
using System.Collections.Generic;
using System.Linq;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Threading;

namespace K500
{
    sealed class DevConsole : Window
    {
        static DevConsole open;
        readonly KeyboardView keyboard = new KeyboardView { LitFaces = true, Height = 250, Cursor = Cursors.Arrow, ToolTip = null };
        readonly TextBlock status = Ui.Text("", 12, "#A9B9CF");
        readonly TextBlock hover = Ui.Text("Pasa el ratón sobre una tecla para ver su ID", 12, "#82E4DA");
        readonly TextBox log = Mono();
        readonly TextBox sessions = Mono();
        readonly TextBox counters = Mono();
        readonly TextBox filter = Ui.Field("", 220);
        readonly CheckBox errorsOnly = new CheckBox { Content = "Sólo errores", Margin = new Thickness(0, 8, 12, 8), Foreground = Ui.Brush("#DCE2EF") };
        readonly CheckBox led = new CheckBox { Content = "Fidelidad LED", IsChecked = true, ToolTip = "Simula cómo emiten los LED RGB del teclado: los valores bajos se ven más brillantes que en pantalla y las mezclas tienden al canal dominante", Margin = new Thickness(0, 8, 12, 8), Foreground = Ui.Brush("#DCE2EF") };
        readonly CheckBox ids = new CheckBox { Content = "Mostrar IDs", Margin = new Thickness(0, 8, 12, 8), Foreground = Ui.Brush("#DCE2EF") };
        readonly DispatcherTimer timer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(80) };
        bool busy, paused;
        int tick;
        List<object> lastColors = new List<object>();
        List<object> lastLog = new List<object>();

        public static void Show(Window owner)
        {
            if (open != null) { open.Activate(); return; }
            open = new DevConsole();
            if (owner != null && owner.IsVisible) open.Owner = owner;
            open.Closed += (s, e) => open = null;
            open.Show();
        }

        static TextBox Mono()
        {
            return new TextBox { IsReadOnly = true, FontFamily = new FontFamily("Cascadia Mono, Consolas"), FontSize = 11.5, TextWrapping = TextWrapping.NoWrap, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Auto, Background = Ui.Brush("#080C11"), Foreground = Ui.Brush("#DCE2EF"), BorderBrush = Ui.Brush("#283245"), Padding = new Thickness(8) };
        }

        DevConsole()
        {
            Title = "KBestboard · Desarrollo";
            Width = 980; Height = 760; MinWidth = 720; MinHeight = 520;
            Background = Ui.Brush("#080C11"); Foreground = Ui.Brush("#DCE2EF");
            FontFamily = new FontFamily("Segoe UI");
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            using (var stream = System.Reflection.Assembly.GetExecutingAssembly().GetManifestResourceStream("Theme.xaml"))
                Resources.MergedDictionaries.Add((ResourceDictionary)System.Windows.Markup.XamlReader.Load(stream));

            var root = new DockPanel { Margin = new Thickness(14) };
            var head = new StackPanel();
            head.Children.Add(Ui.Text("Desarrollo", 22));
            head.Children.Add(status);
            head.Children.Add(keyboard);
            head.Children.Add(hover);
            Button pause = null;
            pause = Ui.Button("Pausar", () => { paused = !paused; pause.Content = paused ? "Reanudar" : "Pausar"; });
            head.Children.Add(Ui.Row(pause, Ui.Button("Copiar registro", () => Clipboard.SetText(log.Text)), Ui.Button("Copiar fotograma", CopyFrame), led, ids, errorsOnly, Ui.Text("Filtro", 12), filter));
            DockPanel.SetDock(head, Dock.Top);
            root.Children.Add(head);

            var tabs = new TabControl();
            tabs.Items.Add(new TabItem { Header = "Peticiones", Content = log });
            tabs.Items.Add(new TabItem { Header = "Sesiones y grupos", Content = sessions });
            tabs.Items.Add(new TabItem { Header = "Contadores", Content = counters });
            root.Children.Add(tabs);
            Content = root;

            keyboard.LedFidelity = true;
            led.Checked += (s, e) => { keyboard.LedFidelity = true; keyboard.InvalidateVisual(); };
            led.Unchecked += (s, e) => { keyboard.LedFidelity = false; keyboard.InvalidateVisual(); };
            ids.Checked += (s, e) => { keyboard.ShowIds = true; keyboard.InvalidateVisual(); };
            ids.Unchecked += (s, e) => { keyboard.ShowIds = false; keyboard.InvalidateVisual(); };
            errorsOnly.Checked += (s, e) => RenderLog();
            errorsOnly.Unchecked += (s, e) => RenderLog();
            filter.TextChanged += (s, e) => RenderLog();
            keyboard.MouseMove += (s, e) => Hover(e.GetPosition(keyboard));
            PreviewMouseLeftButtonDown += (s, e) => { if (e.Source == keyboard) e.Handled = true; };
            timer.Tick += async (s, e) => await Poll();
            Loaded += async (s, e) => { await Poll(true); timer.Start(); };
            Closed += (s, e) => timer.Stop();
        }

        void Hover(Point at)
        {
            for (int i = 0; i < keyboard.Keys.Count; i++)
            {
                var k = J.D(keyboard.Keys[i]);
                if (!keyboard.KeyRect(k).Contains(at)) continue;
                string rgb = i < lastColors.Count ? String.Join(",", J.A(lastColors[i]).Select(J.S)) : "-";
                hover.Text = "ID " + J.S(k["id"]) + " · " + J.S(k["label"]) + " · vk " + J.S(k["vk"]) + " · índice " + i + " · RGB " + rgb;
                return;
            }
        }

        void CopyFrame()
        {
            Clipboard.SetText(J.Json(lastColors));
        }

        async System.Threading.Tasks.Task Poll(bool first = false)
        {
            if (busy || (paused && !first)) return;
            busy = true;
            try
            {
                var d = J.D(await Bridge.Call(J.Obj("op", "dev.status", "layout", first)));
                if (first && d["layout"] != null) { var geometry = J.D(d["layout"]); keyboard.Keys = J.A(geometry["keys"]); keyboard.LayoutWidth = J.N(geometry["width"]); keyboard.LayoutHeight = J.N(geometry["height"]); }
                lastColors = J.A(J.D(d["frame"])["colors"]);
                keyboard.Colors = lastColors;
                keyboard.InvalidateVisual();
                var m = d["metrics"] as Dictionary<string, object>;
                var light = d["lighting"] as Dictionary<string, object>;
                status.Text = "v" + J.S(d["version"]) + " · " + J.S(d["rule"]) + " · perfil " + J.S(d["active_profile"])
                    + (light == null ? " · teclado sin conectar" : " · teclado " + (J.B(light["connected"]) ? "conectado" : "desconectado"))
                    + " · audio " + J.S(d["audio"]) + " (" + Math.Round(J.N(d["audio_level"]) * 100) + " %) · vídeo " + J.S(d["video"])
                    + (m == null ? "" : " · " + String.Join(" · ", m.Where(p => !(p.Value is Dictionary<string, object>) && !(p.Value is List<object>)).Take(6).Select(p => p.Key + " " + (p.Value is double || p.Value is decimal ? Math.Round(J.N(p.Value), 2).ToString(System.Globalization.CultureInfo.InvariantCulture) : J.S(p.Value)))))
                    + (d["warning"] == null ? "" : "\n⚠ " + J.S(d["warning"]));
                if (light != null && light.ContainsKey("phase")) {
                    string phase = J.S(light["phase"]);
                    string label = phase == "recovering" ? "Recuperando RGB" : phase == "blocked" ? "USB bloqueado; reconexión detenida" : phase == "faulted" ? "Error RGB; vuelve a conectar" : phase == "streaming" ? "RGB conectado" : "RGB desconectado";
                    status.Text += "\n" + I18n.T(label) + " · " + Math.Round(J.N(light["actual_hz"]), 1) + " Hz";
                    if (light["error"] != null) status.Text += " · " + J.S(light["error"]);
                }
                var capture = d.ContainsKey("capture_worker") ? d["capture_worker"] as Dictionary<string, object> : null;
                if (capture != null && (J.S(capture["phase"]) == "faulted" || J.S(capture["phase"]) == "recovering"))
                    status.Text += "\n" + I18n.T("Recuperando captura") + ": " + J.S(capture["error"]);
                if (first || ++tick % 6 == 0)
                {
                    lastLog = J.A(d["log"]);
                    RenderLog();
                    RenderSessions(d);
                    RenderCounters(J.D(d["counters"]));
                }
            }
            catch (Exception e) { status.Text = "Motor no disponible: " + e.Message; }
            finally { busy = false; }
        }

        static string Clock(object ms)
        {
            return DateTimeOffset.FromUnixTimeMilliseconds((long)J.N(ms)).ToLocalTime().ToString("HH:mm:ss.fff");
        }

        void RenderLog()
        {
            var sb = new StringBuilder();
            string f = filter.Text.Trim();
            foreach (var item in Enumerable.Reverse(lastLog).Select(J.D))
            {
                bool ok = J.B(item["ok"]);
                if (errorsOnly.IsChecked == true && ok) continue;
                string line = Clock(item["at"]) + "  " + (ok ? "ok " : "ERR") + "  " + J.S(item["client"]).PadRight(28) + " " + J.S(item["op"]).PadRight(16) + " " + J.S(item["ms"]) + " ms" + (ok ? "" : "  " + J.S(item["error"]));
                if (f.Length > 0 && line.IndexOf(f, StringComparison.OrdinalIgnoreCase) < 0) continue;
                sb.AppendLine(line);
            }
            if (log.Text != sb.ToString()) log.Text = sb.ToString();
        }

        void RenderSessions(Dictionary<string, object> d)
        {
            var sb = new StringBuilder();
            sb.AppendLine("SESIONES");
            foreach (var s in J.A(d["sessions"]).Select(J.D))
                sb.AppendLine("  " + J.S(s["id"]) + " [" + J.S(s["kind"]) + "] pid " + J.S(s["pid"]) + " · heartbeat hace " + J.S(s["heartbeat_ms"]) + " ms · fotograma " + (s["frame_ms"] == null ? "ninguno" : "hace " + J.S(s["frame_ms"]) + " ms, " + J.S(s["frame_keys"]) + " teclas, " + J.S(s["blend"]) + " " + J.S(s["opacity"])) + "\n    teclas [" + String.Join(",", J.A(s["keys"]).Select(J.S)) + "] · " + J.S(s["executable"]));
            sb.AppendLine();
            sb.AppendLine("GRUPOS");
            foreach (var g in J.A(d["groups"]).Select(J.D))
                sb.AppendLine("  " + J.S(g["id"]) + " [" + J.S(g["kind"]) + "] rev " + J.S(g["revision"]) + " · activo " + (g["active_profile"] == null ? "-" : J.S(g["active_profile"])) + " · subperfiles " + String.Join(", ", J.A(g["profiles"]).Select(J.S)) + " · reserva [" + String.Join(",", J.A(g["reserved_keys"]).Select(J.S)) + "]");
            sb.AppendLine();
            sb.AppendLine("PENDIENTES");
            foreach (var p in J.A(d["pending"]).Select(J.D))
                sb.AppendLine("  " + J.S(p["id"]) + " [" + J.S(p["kind"]) + "] " + J.S(p["name"]));
            sb.AppendLine();
            sb.AppendLine("Registro en disco: " + J.S(d["log_path"]));
            if (d.ContainsKey("lighting") && d["lighting"] != null) sb.AppendLine("RGB: " + J.Json(d["lighting"]));
            if (d.ContainsKey("capture_worker")) sb.AppendLine(I18n.T("Proceso de captura") + ": " + J.Json(d["capture_worker"]));
            var rates = d["capture_rates"] as Dictionary<string, object>;
            if (rates != null) sb.AppendLine("Capturas: " + String.Join(" · ", rates.Select(p => p.Key + " " + J.S(p.Value))));
            if (sessions.Text != sb.ToString()) sessions.Text = sb.ToString();
        }

        void RenderCounters(Dictionary<string, object> c)
        {
            var sb = new StringBuilder();
            foreach (var p in c.OrderBy(p => p.Key))
            {
                var v = J.D(p.Value);
                sb.AppendLine(p.Key.Replace("|", "  ").PadRight(48) + J.S(v["count"]).PadLeft(8) + " llamadas " + J.S(v["errors"]).PadLeft(5) + " errores  último " + Math.Round(J.N(v["last_ms"]), 2) + " ms " + Clock(v["last_at"]) + (v["last_error"] == null ? "" : "  · " + J.S(v["last_error"])));
            }
            if (counters.Text != sb.ToString()) counters.Text = sb.ToString();
        }
    }
}
