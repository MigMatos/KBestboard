using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Shapes;
using Microsoft.Win32;

namespace K500
{
    public partial class StudioWindow
    {
        UIElement ProfileConfiguration()
        {
            var p = new StackPanel { Margin = new Thickness(0, 14, 12, 0) };
            var cfg = J.D(Profile["settings"]);
            p.Children.Add(Ui.Text("Ajustes de este perfil", 22));
            var own = new CheckBox { Content = "Usar configuración propia", IsChecked = J.B(cfg["enabled"]) };
            own.Click += (s, e) => {
                Edit(() => {
                    cfg["enabled"] = own.IsChecked == true;
                    foreach (string key in new[] { "brightness", "render_fps", "device_fps", "capture" })
                        if (cfg[key] == null) cfg[key] = J.Clone(Settings[key]);
                }); BuildUI();
            }; p.Children.Add(own);
            p.Children.Add(Ui.Text("Al desactivarla se heredan los ajustes generales. Los límites de brillo conservan el tono y dejan las teclas apagadas en negro.", 13));
            if (!J.B(cfg["enabled"])) return p;
            var effective = J.D(J.Clone(Settings));
            foreach (string key in new[] { "brightness", "render_fps", "device_fps", "capture" }) if (cfg[key] != null) effective[key] = cfg[key];
            AddSlider(p, "Brillo general del perfil", 0, 1, J.N(effective["brightness"]), v => Edit(() => cfg["brightness"] = v));
            AddSlider(p, "Mínimo para teclas encendidas", 0, 1, J.N(cfg["brightness_min"]), v => Edit(() => { cfg["brightness_min"] = v; if (cfg["brightness_max"] != null && J.N(cfg["brightness_max"]) < v) cfg["brightness_max"] = v; }));
            AddSlider(p, "Máximo de brillo", 0, 1, cfg["brightness_max"] == null ? 1 : J.N(cfg["brightness_max"]), v => Edit(() => { cfg["brightness_max"] = v; cfg["brightness_min"] = Math.Min(v, J.N(cfg["brightness_min"])); }));
            NumberField(p, "Frecuencia de efectos (1–60 Hz)", effective, "render_fps", 1, 60, f => { Edit(() => { f(); cfg["render_fps"] = effective["render_fps"]; }); });
            NumberField(p, "Envíos RGB solicitados (1–30 Hz; capacidad medida 15)", effective, "device_fps", 1, 30, f => { Edit(() => { f(); cfg["device_fps"] = effective["device_fps"]; }); });
            var capture = J.D(effective["capture"]);
            // A profile owns its capture object once edited; inherited objects remain independent.
            if (cfg["capture"] == null) capture = J.D(J.Clone(capture));
            Action<Action> captureEdit = f => Edit(() => { f(); cfg["capture"] = capture; });
            p.Children.Add(Ui.Text("Captura de audio y pantalla", 18));
            NumberField(p, "Capturas de pantalla (1–60 Hz)", capture, "video_fps", 1, 60, captureEdit);
            if (!capture.ContainsKey("smoothing_ms")) capture["smoothing_ms"] = 0;
            NumberField(p, "Suavizado de la captura (ms, 0 = sin suavizado)", capture, "smoothing_ms", 0, 1000, captureEdit);
            NumberField(p, "Análisis de audio (5–120 Hz)", capture, "audio_fps", 5, 120, captureEdit);
            p.Children.Add(Ui.Text("Audio WASAPI de la salida del sistema; no se guardan grabaciones.", 12));
            var source = Ui.Field(J.S(capture["audio_device"])); source.ToolTip = "ID WASAPI; vacío usa salida predeterminada";
            source.LostKeyboardFocus += (s, e) => { if (!building && source.Text != J.S(capture["audio_device"])) captureEdit(() => capture["audio_device"] = source.Text); }; p.Children.Add(source);
            var application = Ui.Field(J.S(capture["application"]));
            application.LostKeyboardFocus += (s, e) => { if (!building && application.Text != J.S(capture["application"])) captureEdit(() => capture["application"] = application.Text); };
            p.Children.Add(Ui.Text("Aplicación a capturar · vacío usa monitor", 13)); p.Children.Add(application);
            p.Children.Add(Ui.Row(Ui.Button("Elegir aplicación…", () => { var d = new OpenFileDialog { Filter = "Aplicación (*.exe)|*.exe" }; if (d.ShowDialog(this) == true) { captureEdit(() => capture["application"] = d.FileName); BuildUI(); } }), Ui.Button("Usar monitor", () => { captureEdit(() => capture["application"] = ""); BuildUI(); })));
            var front = new CheckBox { Content = "Capturar esta aplicación sólo si está al frente", IsChecked = J.B(capture["application_foreground_only"]) }; front.Click += (s, e) => captureEdit(() => capture["application_foreground_only"] = front.IsChecked == true); p.Children.Add(front);
            var follow = new CheckBox { Content = "Seguir el monitor de la aplicación activa", IsChecked = J.B(capture["follow_active_monitor"]) }; follow.Click += (s, e) => captureEdit(() => capture["follow_active_monitor"] = follow.IsChecked == true); p.Children.Add(follow);
            NumberField(p, "Monitor (índice desde 0)", capture, "monitor", 0, 31, captureEdit);
            p.Children.Add(Ui.Button("Editar región de captura…", () => EditCaptureRegion(capture, captureEdit)));
            p.Children.Add(Ui.Text(capture["region"] == null ? "Región: completa" : "Región: " + String.Join(", ", J.A(capture["region"]).Select(J.S)), 12));
            p.Children.Add(Ui.Text("Ventana minimizada, cerrada, contenido protegido o sin acceso: se usa el color de respaldo. La región es relativa a la ventana o monitor elegido.", 12, "#ADB5BF"));
            p.Children.Add(Ui.Button("Color de respaldo…", () => { using (var d = new System.Windows.Forms.ColorDialog { FullOpen = true }) { if (d.ShowDialog() == System.Windows.Forms.DialogResult.OK) captureEdit(() => capture["fallback"] = new List<object> { d.Color.R / 255.0, d.Color.G / 255.0, d.Color.B / 255.0 }); } }));
            return p;
        }
        void EditCaptureRegion(Dictionary<string, object> capture, Action<Action> mutate)
        {
            var region = capture["region"] == null ? new[] { 0.0, 0.0, 1.0, 1.0 } : J.A(capture["region"]).Select(J.N).ToArray();
            var w = EditorDialog("Región de captura", 780, 590);
            var p = new StackPanel { Margin = new Thickness(24) }; w.Content = p;
            p.Children.Add(Ui.Text("Selecciona el área que dará color al teclado", 22));
            p.Children.Add(Ui.Text("Arrastra en el plano o escribe porcentajes. La selección se aplica sobre la fuente elegida; no se guarda ninguna imagen.", 13));
            var canvas = new Canvas { Height = 250, Background = Ui.Brush("#151B26"), ClipToBounds = true, Cursor = Cursors.Cross };
            var selection = new Rectangle { Fill = new SolidColorBrush(Color.FromArgb(60, 90, 210, 165)), Stroke = new SolidColorBrush(Color.FromRgb(100, 225, 180)), StrokeThickness = 2 };
            canvas.Children.Add(selection); p.Children.Add(canvas);
            var fields = new TextBox[4]; var values = new StackPanel { Orientation = Orientation.Horizontal }; p.Children.Add(values);
            string[] names = { "X %", "Y %", "Ancho %", "Alto %" };
            for (int i = 0; i < 4; i++) { var col = new StackPanel(); col.Children.Add(Ui.Text(names[i], 12)); fields[i] = Ui.Field("", 115); col.Children.Add(fields[i]); values.Children.Add(col); }
            Action draw = () => { Canvas.SetLeft(selection, region[0] * canvas.ActualWidth); Canvas.SetTop(selection, region[1] * canvas.ActualHeight); selection.Width = region[2] * canvas.ActualWidth; selection.Height = region[3] * canvas.ActualHeight; for (int i = 0; i < 4; i++) fields[i].Text = (region[i] * 100).ToString("0.##", System.Globalization.CultureInfo.InvariantCulture); };
            canvas.SizeChanged += (s, e) => draw();
            Point start = new Point(); bool dragging = false;
            canvas.MouseLeftButtonDown += (s, e) => { start = e.GetPosition(canvas); dragging = true; canvas.CaptureMouse(); };
            canvas.MouseMove += (s, e) => { if (!dragging) return; var end = e.GetPosition(canvas); double x = Math.Max(0, Math.Min(1, end.X / canvas.ActualWidth)), y = Math.Max(0, Math.Min(1, end.Y / canvas.ActualHeight)); double sx = start.X / canvas.ActualWidth, sy = start.Y / canvas.ActualHeight; region = new[] { Math.Min(sx, x), Math.Min(sy, y), Math.Max(.01, Math.Abs(sx - x)), Math.Max(.01, Math.Abs(sy - y)) }; region[2] = Math.Min(region[2], 1 - region[0]); region[3] = Math.Min(region[3], 1 - region[1]); draw(); };
            canvas.MouseLeftButtonUp += (s, e) => { dragging = false; canvas.ReleaseMouseCapture(); };
            var presets = new WrapPanel();
            string[] labels = { "Completa", "Izquierda", "Derecha", "Superior", "Inferior", "Centro" };
            double[][] regions = { new[] { 0.0, 0, 1, 1 }, new[] { 0.0, 0, .5, 1 }, new[] { .5, 0, .5, 1 }, new[] { 0.0, 0, 1, .5 }, new[] { 0.0, .5, 1, .5 }, new[] { .25, .25, .5, .5 } };
            for (int i = 0; i < labels.Length; i++) { int n = i; presets.Children.Add(Ui.Button(labels[i], () => { region = (double[])regions[n].Clone(); draw(); })); } p.Children.Add(presets);
            var error = Ui.Text("", 12, "#FFB4AB"); p.Children.Add(error);
            p.Children.Add(Ui.Row(Ui.Button("Aplicar región", () => {
                var n = new double[4]; for (int i = 0; i < 4; i++) if (!Double.TryParse(fields[i].Text, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out n[i])) { error.Text = "Usa porcentajes de 0 a 100."; return; }
                n = n.Select(v => v / 100).ToArray(); if (n.Any(v => Double.IsNaN(v) || Double.IsInfinity(v) || v < 0 || v > 1) || n[2] < .01 || n[3] < .01 || n[0] + n[2] > 1 || n[1] + n[3] > 1) { error.Text = "El área debe quedar dentro de la fuente y medir al menos 1 %."; return; }
                mutate(() => capture["region"] = n.Select(v => (object)v).ToList()); w.DialogResult = true;
            }), Ui.Button("Cancelar", () => w.DialogResult = false)));
            modalEditing = true; try { w.ShowDialog(); } finally { modalEditing = false; } BuildUI();
        }
        UIElement PluginConfiguration()
        {
            var p = new StackPanel { Margin = new Thickness(0, 14, 12, 0) }; var policy = J.D(Profile["plugins"]);
            p.Children.Add(Ui.Text("Plugins sobre este perfil", 22));
            Choice(p, "Permitir dibujar", policy, "mode", new[] { "none", "all", "selected" }, BuildUI);
            p.Children.Add(Ui.Text("Cada plugin sólo puede modificar las teclas autorizadas. Sus horarios se evalúan en la hora local del equipo.", 13));
            foreach (var group in J.A(config["external_groups"]).Select(J.D).Where(g => J.S(g["kind"]) == "plugin"))
            {
                string id = J.S(group["id"]); var ids = J.A(policy["ids"]);
                var check = new CheckBox { Content = J.S(group["name"]), IsChecked = ids.Any(o => J.S(o) == id), IsEnabled = J.S(policy["mode"]) == "selected" };
                check.Click += (s, e) => Edit(() => { ids.RemoveAll(o => J.S(o) == id); if (check.IsChecked == true) ids.Add(id); }); p.Children.Add(check);
                p.Children.Add(Ui.Button("Añadir horario para " + J.S(group["name"]), () => { Edit(() => J.A(policy["windows"]).Add(J.Obj("plugin_id", id, "days", new List<object> { 0, 1, 2, 3, 4, 5, 6 }, "start_minute", 0, "end_minute", 1440, "from_date", null, "through_date", null))); BuildUI(); }));
            }
            var windows = J.A(policy["windows"]);
            foreach (var item in windows.ToList())
            {
                var rule = J.D(item); var card = new StackPanel(); card.Children.Add(Ui.Text(J.S(rule["plugin_id"]), 16));
                var days = Ui.Field(String.Join(",", J.A(rule["days"]).Select(J.S)));
                card.Children.Add(Ui.Text("Días: lunes 0 … domingo 6, separados por coma", 12));
                days.LostKeyboardFocus += (s, e) => { if (building) return; var parsed = days.Text.Split(',').Select(v => { int n; return Int32.TryParse(v.Trim(), out n) ? n : -1; }).Distinct().ToArray(); if (parsed.Length > 0 && parsed.All(v => v >= 0 && v <= 6)) Edit(() => rule["days"] = parsed.Select(v => (object)v).ToList()); else Notify("Días inválidos", true); }; card.Children.Add(days);
                NumberField(card, "Inicio: minutos desde medianoche (0–1439)", rule, "start_minute", 0, 1439, Edit);
                NumberField(card, "Fin: minutos desde medianoche (1–1440)", rule, "end_minute", 1, 1440, Edit);
                foreach (string key in new[] { "from_date", "through_date" })
                {
                    card.Children.Add(Ui.Text(key == "from_date" ? "Desde fecha AAAAMMDD (vacío sin límite)" : "Hasta fecha AAAAMMDD (vacío sin límite)", 12));
                    var date = Ui.Field(J.S(rule[key])); string field = key;
                    date.LostKeyboardFocus += (s, e) => { if (building) return; DateTime d; if (date.Text == "") Edit(() => rule[field] = null); else if (DateTime.TryParseExact(date.Text, "yyyyMMdd", System.Globalization.CultureInfo.InvariantCulture, System.Globalization.DateTimeStyles.None, out d)) Edit(() => rule[field] = Int32.Parse(date.Text)); else Notify("Fecha inválida: AAAAMMDD", true); }; card.Children.Add(date);
                }
                card.Children.Add(Ui.Button("Eliminar horario", () => { Edit(() => windows.Remove(item)); BuildUI(); })); p.Children.Add(Ui.Card(card));
            }
            return p;
        }
    }
}
