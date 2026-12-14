using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;

namespace K500
{
    public partial class StudioWindow
    {
        void Choice(Panel panel, string label, Dictionary<string, object> value, string field, IEnumerable<string> options, Action refresh = null)
        {
            panel.Children.Add(Ui.Text(label, 12));
            var ids = options.ToArray();
            var combo = Ui.Combo(ids.Select(OptionName), OptionName(J.S(value[field])));
            combo.SelectionChanged += (s, e) => { if (combo.SelectedIndex < 0) return; string id = ids[combo.SelectedIndex]; Edit(() => value[field] = value[field] is string ? (object)id : Int32.Parse(id)); if (refresh != null) refresh(); };
            panel.Children.Add(combo);
        }
        static string OptionName(string id)
        {
            var names = new Dictionary<string, string>{
            {"cycle_palette","Paleta por ciclo"},{"cycle_rgb","RGB por ciclo"},{"screen","Aclarar (pantalla)"},{"max","Conservar luz m\u00e1xima"},{"brightness_mask","Brillo de referencia"},{"brightness_max","Aclarar conservando color"},{"color","Color con intensidad inferior"},{"difference","Diferencia"},{"invert","Invertir colores"},{"press","Al pulsar"},{"release","Al soltar"},{"circle","C\u00edrculo"},{"cross","Cruz"},{"row","Fila"},{"column","Columna"},{"layers","De las capas"},{"spectrum","Espectro (arcoíris desde la tecla)"},{"keys","Teclas pulsadas"},{"pressed","Desde las teclas"},{"overlay","Superponer"},{"replace","Reemplazar"},{"ignore","Ignorar"},{"selected","S\u00f3lo seleccionados"},{"palette","Paleta personalizada"},{"rgb","RGB continuo"},{"random","Aleatorio"},{"single","Color único"},
            {"horizontal","Horizontal"},{"vertical","Vertical"},{"all","Todas las permitidas"},{"lit","Sólo ya encendidas"},{"unlit","Sólo apagadas"},
            {"none","Instantáneo"},{"fade","Fundido"},{"radial","Círculo"},{"square","Cuadrado"},{"diamond","Rombo"},{"wipe","Barrido"},
            {"preserve","Conservar colores"},{"rainbow","Arcoíris"},{"wave","Ola de colores"},
            {"center","Centro del teclado"},{"retained","Alrededor de teclas compartidas"},{"target_lit","Alrededor de encendidas del destino"},{"target_unlit","Alrededor de apagadas del destino"},
            {"source_lit","Alrededor de encendidas del origen"},{"source_unlit","Alrededor de apagadas del origen"},{"selection","Alrededor de una selección"},
            {"normal","Reemplazar"},{"add","Sumar luz"},{"multiply","Multiplicar brillo"},{"off","Sin segundos"},{"bar","Barra de segundos"},{"scroll","Hora desplazándose"}};
            string text;
            return names.TryGetValue(id, out text) ? text : id;
        }
        void Check(Panel panel, string label, Dictionary<string, object> value, string field)
        {
            var c = new CheckBox { Content = label, IsChecked = J.B(value[field]) };
            c.Click += (s, e) => Edit(() => value[field] = c.IsChecked == true);
            panel.Children.Add(c);
        }
        void LayerExtras(Dictionary<string, object> layer)
        {
            string engine = J.S(layer["engine"]);
            if (new[] { "equalizer", "spectrum", "audio_pulse", "audio_mood" }.Contains(engine))
            {
                Choice(inspector, "Dirección de las barras", layer, "audio_orientation", new[] { "horizontal", "vertical" });
                AddSlider(inspector, "Sensibilidad de audio", .1, 12, J.N(layer["audio_gain"]), v => Edit(() => layer["audio_gain"] = v));
                AddSlider(inspector, "Brillo mínimo", 0, 1, J.N(layer["audio_floor"]), v => Edit(() => layer["audio_floor"] = v));
                audioMeter = Ui.Text("Nivel capturado…", 12, "#89C6AA");
                inspector.Children.Add(audioMeter);
                var min = Ui.Field((J.N(layer["audio_input_min"]) * 100).ToString("0.##", System.Globalization.CultureInfo.InvariantCulture), 75);
                var max = Ui.Field((J.N(layer["audio_input_max"]) * 100).ToString("0.##", System.Globalization.CultureInfo.InvariantCulture), 75);
                inspector.Children.Add(Ui.Text("Rango de entrada: mínimo → máximo (%)", 12));
                inspector.Children.Add(Ui.Row(min, max, Ui.Button("Aplicar rango", () => { double a, b; if (Double.TryParse(min.Text, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out a) && Double.TryParse(max.Text, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out b) && a >= 0 && b <= 100 && b - a >= .01) Edit(() => { layer["audio_input_min"] = a / 100; layer["audio_input_max"] = b / 100; }); else Notify("Rango: 0 ≤ mínimo < máximo ≤ 100", true); })));
                inspector.Children.Add(Ui.Button("Ayuda: música a volumen bajo", () => { Edit(() => { layer["audio_input_min"] = 0.0; layer["audio_input_max"] = .15; }); BuildInspector(); }));
                inspector.Children.Add(Ui.Text("Cada capa usa su selección de teclas como zona independiente. «Color tonal» estima graves/agudos; no clasifica géneros.", 12, "#ADB5BF"));
            }
            if (engine == "clock")
            {
                Choice(inspector, "Segundos: off / barra / desplazamiento", layer, "clock_seconds", new[] { "off", "bar", "scroll" });
                Check(inspector, "Formato de 24 horas", layer, "clock_24h");
                Check(inspector, "Parpadeo de los dos puntos", layer, "clock_blink");
                inspector.Children.Add(Ui.Text("Reloj experimental de 17 × 6 posiciones: las teclas anchas y los huecos deforman algunos píxeles. Usa la hora local de Windows.", 12, "#ADB5BF"));
            }
            if (!new[] { "equalizer", "spectrum", "audio_pulse", "audio_mood", "clock", "pixel_art", "screen", "screen_dominant" }.Contains(engine))
                inspector.Children.Add(Ui.Text("Este efecto funciona sin audio ni captura. Configura su color y movimiento en las otras pestañas.", 13));
            if (engine.StartsWith("screen"))
            {
                inspector.Children.Add(Ui.Text("Usa la fuente y región del perfil (o los ajustes generales). La captura sólo se activa cuando una capa la necesita.", 13));
                inspector.Children.Add(Ui.Button("Configurar captura…", () => { profilePageIndex = 1; tabs.SelectedIndex = 1; BuildUI(); }));
                AddSlider(inspector, "Colores puros (quita el blanco de las mezclas que el teclado no reproduce bien)", 0, 1, layer.ContainsKey("vivid") ? J.N(layer["vivid"]) : 0, v => Edit(() => layer["vivid"] = Math.Round(v, 2)));
                if (!layer.ContainsKey("rgb_auto")) layer["rgb_auto"] = false;
                Check(inspector, "Si la pantalla muestra muchos colores a la vez, usar arcoíris con su velocidad", layer, "rgb_auto");
                foreach (var f in new[] { "rgb_hold_ms", "rgb_fade_in_ms", "rgb_fade_out_ms" }) if (!layer.ContainsKey(f)) layer[f] = 0;
                NumberField(inspector, "Arcoíris: esperar y medir antes de activar (ms)", layer, "rgb_hold_ms", 0, 60000, f => Edit(f));
                NumberField(inspector, "Arcoíris: fundido de entrada (ms)", layer, "rgb_fade_in_ms", 0, 10000, f => Edit(f));
                NumberField(inspector, "Arcoíris: fundido de salida (ms)", layer, "rgb_fade_out_ms", 0, 10000, f => Edit(f));
                AddSlider(inspector, "Pantalla oscura: activar alternativa con este % de negro (0 = nunca)", 0, 1, layer.ContainsKey("dark_ratio") ? J.N(layer["dark_ratio"]) : 0, v => Edit(() => layer["dark_ratio"] = Math.Round(v, 2)));
                var darkIds = new[] { "auto", "", "rainbow", "wave", "plasma", "aurora", "breathe", "radial" };
                var darkNames = new[] { "Auto (colores intensos de la pantalla)", "Color fijo (blanco si no se elige)", "Prisma", "Onda", "Plasma", "Aurora", "Respiración", "Anillos" };
                var current = layer.ContainsKey("dark_engine") ? J.S(layer["dark_engine"]) : "";
                var darkBox = Ui.Combo(darkNames, darkNames[Math.Max(0, Array.IndexOf(darkIds, current))]);
                darkBox.SelectionChanged += (s, e) => Edit(() => layer["dark_engine"] = darkIds[Math.Max(0, darkBox.SelectedIndex)]);
                inspector.Children.Add(Ui.Text("Alternativa en pantalla oscura", 11, "#AABBD1"));
                inspector.Children.Add(darkBox);
                foreach (var f in new[] { "dark_hold_ms", "dark_fade_in_ms", "dark_fade_out_ms" }) if (!layer.ContainsKey(f)) layer[f] = 0;
                NumberField(inspector, "Pantalla oscura: esperar antes de activar (ms)", layer, "dark_hold_ms", 0, 60000, f => Edit(f));
                NumberField(inspector, "Pantalla oscura: fundido de entrada (ms)", layer, "dark_fade_in_ms", 0, 10000, f => Edit(f));
                NumberField(inspector, "Pantalla oscura: fundido de salida (ms)", layer, "dark_fade_out_ms", 0, 10000, f => Edit(f));
            }
            if (engine == "pixel_art")
            {
                inspector.Children.Add(Ui.Button("Editar dibujo y fotogramas…", () => EditPixelArt(layer)));
                inspector.Children.Add(Ui.Text("102 píxeles, hasta 60 fotogramas. Los huecos físicos no tienen LED. En modo palette se conservan los colores pintados; RGB y random recolorean la silueta.", 12, "#ADB5BF"));
            }
        }
        UIElement TransitionEditor(string label, string field)
        {
            var box = new StackPanel { Margin = new Thickness(0, 14, 12, 0), MaxWidth = 780, HorizontalAlignment = HorizontalAlignment.Left };
            var spec = J.D(Profile[field]);
            box.Children.Add(Ui.Text(label, 21));
            Check(box, "Transici\u00f3n habilitada", spec, "enabled");
            box.Children.Add(Ui.Text(field == "entry" ? "La entrada acompaña el cambio hacia este perfil. Las teclas que ambos perfiles comparten siguen encendidas." : "La salida acompaña el cambio desde este perfil hacia otro. Sólo desaparecen las teclas que ya no se necesitan.", 13, "#ADBFD2"));
            Choice(box, "¿Cómo cambia?", spec, "effect", new[] { "none", "fade", "radial", "square", "diamond", "random", "wipe", "rgb" }.Concat(scripts.Select(o => "script:" + J.S(J.D(o)["id"]))), BuildUI);
            if (J.S(spec["effect"]) != "none")
            {
                var values = new List<int> { 8000, 4000, 1500, 600, 200 };
                var labels = new List<string> { "Muy lento · 8 s", "Lento · 4 s", "Normal · 1.5 s", "Rápido · 0.6 s", "Muy rápido · 0.2 s" };
                int current = (int)J.N(spec["duration_ms"]);
                if (!values.Contains(current))
                {
                    values.Add(current);
                    labels.Add("Personalizada · " + current + " ms");
                }
                var timing = Ui.Combo(labels, labels[values.IndexOf(current)]);
                timing.SelectionChanged += (s, e) => { if (timing.SelectedIndex >= 0) { Edit(() => spec["duration_ms"] = values[timing.SelectedIndex]); BuildUI(); } };
                box.Children.Add(Ui.Text("Duración", 12));
                box.Children.Add(timing);
                NumberField(box, "Duraci\u00f3n exacta (ms)", spec, "duration_ms", 0, 60000, Edit);
                Choice(box, "Desde dónde se expande", spec, "origin", new[] { "retained", "target_lit", "target_unlit", "source_lit", "source_unlit", "center", "selection" });
                box.Children.Add(Ui.Text("Por defecto parte de las teclas que siguen encendidas. Invertir el recorrido hace que se contraiga hacia ellas.", 12, "#ADB5BF"));
                box.Children.Add(Ui.Button("Elegir teclas de origen…", () => { if (PickKeys()) { Edit(() => { spec["origin"] = "selection"; spec["origin_keys"] = keyboard.Selected.Select(v => (object)v).ToList(); }); BuildUI(); } }));
                Check(box, "Invertir recorrido · expansión / contracción", spec, "reverse");
                Choice(box, "Color durante el cambio", spec, "color_style", new[] { "preserve", "single", "rainbow", "wave", "random" }, BuildUI);
                if (J.S(spec["color_style"]) == "single")
                    box.Children.Add(Ui.Button("Elegir color…", () => { using (var d = new System.Windows.Forms.ColorDialog { FullOpen = true }) { if (d.ShowDialog() == System.Windows.Forms.DialogResult.OK) Edit(() => spec["palette"] = new List<object> { new List<object> { d.Color.R / 255.0, d.Color.G / 255.0, d.Color.B / 255.0 } }); } }));
            }
            else
                box.Children.Add(Ui.Text("Cambio instantáneo. No hay tiempos ni recorridos que configurar.", 13, "#89C6AA"));
            box.Children.Add(Ui.Text("Probar entre dos perfiles", 17));
            var other = new ComboBox { MinHeight = 34, Margin = new Thickness(0, 0, 0, 10) };
            var black = new ComboBoxItem { Content = "Todo apagado", Tag = null };
            other.Items.Add(black);
            other.SelectedItem = black;
            foreach (var o in Profiles)
            {
                var p = J.D(o);
                var item = new ComboBoxItem { Content = J.S(p["name"]), Tag = p["id"] };
                other.Items.Add(item);
                if (J.S(p["id"]) == previewOtherId)
                    other.SelectedItem = item;
            }
            other.SelectionChanged += (s, e) => { var item = other.SelectedItem as ComboBoxItem; previewOtherId = item == null || item.Tag == null ? null : J.S(item.Tag); };
            box.Children.Add(Ui.Text(field == "entry" ? "Perfil desde el que vienes" : "Perfil al que te diriges", 12));
            box.Children.Add(other);
            box.Children.Add(Ui.Button(field == "entry" ? "Previsualizar entrada" : "Previsualizar salida", () => { previewStage = field; previewProgress = 0; idleTime = 0; previewPlaying = true; tabs.SelectedIndex = 0; BuildUI(); }));
            box.Children.Add(Ui.Text("Se abre la vista del teclado con su barra de reproducción. Sólo se envía al teclado físico si activas la casilla de prueba en vivo.", 12, "#ADB5BF"));
            return box;
        }
        void EditPixelArt(Dictionary<string, object> layer)
        {
            var frames = J.A(J.Clone(layer["pixel_frames"]));
            if (frames.Count == 0)
            {
                var pixels = Enumerable.Repeat<object>(null, 102).ToList();
                string[] heart = { "00000110011000000", "00001111111100000", "00001111111100000", "00000111111000000", "00000011110000000", "00000001100000000" };
                for (int y = 0; y < 6; y++)
                    for (int x = 0; x < 17; x++)
                        if (heart[y][x] == '1')
                            pixels[y * 17 + x] = new List<object> { 1.0, .08, .25 };
                frames.Add(J.Obj("duration_ms", 500, "pixels", pixels));
            }
            var w = new Window { Owner = this, Title = "Pixel art · 17 × 6", Width = 850, Height = 480, Background = Ui.Brush("#17191C"), Foreground = Ui.Brush("#E6E8EB"), WindowStartupLocation = WindowStartupLocation.CenterOwner };
            w.Resources.MergedDictionaries.Add(Resources);
            var body = new StackPanel { Margin = new Thickness(20) };
            w.Content = body;
            int index = 0;
            object paint = new List<object> { 1.0, .08, .25 };
            Action render = null;
            render = () =>
            {
                body.Children.Clear();
                body.Children.Add(Ui.Text("Clic para pintar; clic derecho para borrar. El dibujo se aplica al pulsar «Aplicar».", 13));
                var choose = Ui.Combo(Enumerable.Range(1, frames.Count).Select(i => "Fotograma " + i), "Fotograma " + (index + 1));
                choose.SelectionChanged += (s, e) => { index = choose.SelectedIndex; render(); };
                body.Children.Add(Ui.Row(choose, Ui.Button("Color…", () => { using (var d = new System.Windows.Forms.ColorDialog { FullOpen = true }) { if (d.ShowDialog() == System.Windows.Forms.DialogResult.OK) paint = new List<object> { d.Color.R / 255.0, d.Color.G / 255.0, d.Color.B / 255.0 }; } }), Ui.Button("Borrador", () => paint = null)));
                var frame = J.D(frames[index]);
                var pixels = J.A(frame["pixels"]);
                var grid = new UniformGrid { Rows = 6, Columns = 17, Height = 210 };
                var occupied = new HashSet<int>(J.A(layout["keys"]).Select(k => (int)J.N(J.D(k)["led_reference"])));
                for (int y = 0; y < 6; y++)
                    for (int x = 0; x < 17; x++)
                    {
                        int n = y * 17 + x;
                        var b = new Button { Margin = new Thickness(2), ToolTip = "Columna " + (x + 1) + ", fila " + (y + 1) + (occupied.Contains(x * 6 + y) ? "" : " · hueco sin LED"), Opacity = occupied.Contains(x * 6 + y) ? 1 : .3 };
                        Action color = () => { b.Background = pixels[n] == null ? Ui.Brush("#24272C") : new SolidColorBrush(ToColor(pixels[n])); };
                        color();
                        b.Click += (s, e) => { pixels[n] = J.Clone(paint); color(); };
                        b.PreviewMouseRightButtonDown += (s, e) => { pixels[n] = null; color(); e.Handled = true; };
                        grid.Children.Add(b);
                    }
                body.Children.Add(grid);
                var duration = Ui.Field(J.S(frame["duration_ms"]), 90);
                duration.LostKeyboardFocus += (s, e) => { if (building) return; int ms; if (Int32.TryParse(duration.Text, out ms) && ms >= 20 && ms <= 60000) frame["duration_ms"] = ms; else duration.Text = J.S(frame["duration_ms"]); };
                body.Children.Add(Ui.Row(Ui.Text("Duración (ms)"), duration, Ui.Button("Duplicar", () => { if (frames.Count < 60) { frames.Insert(index + 1, J.Clone(frame)); index++; render(); } }), Ui.Button("Quitar", () => { if (frames.Count > 1) { frames.RemoveAt(index); index = Math.Min(index, frames.Count - 1); render(); } }), Ui.Button("Vaciar", () => { frame["pixels"] = Enumerable.Repeat<object>(null, 102).ToList(); render(); })));
                body.Children.Add(Ui.Row(Ui.Button("Aplicar", () => { Edit(() => layer["pixel_frames"] = frames); w.Close(); }), Ui.Button("Cancelar", () => w.Close())));
            };
            render();
            w.ShowDialog();
        }
        static Color ToColor(object value)
        {
            var c = J.A(value);
            return Color.FromRgb((byte)(J.N(c[0]) * 255), (byte)(J.N(c[1]) * 255), (byte)(J.N(c[2]) * 255));
        }
        void SetSelectionColor()
        {
            if (keyboard.Selected.Count == 0)
            {
                Notify("Selecciona una o más teclas", true);
                return;
            }
            if (Layers.Count >= 32)
            {
                Notify("Máximo 32 capas", true);
                return;
            }
            using (var dialog = new System.Windows.Forms.ColorDialog { FullOpen = true })
            {
                if (dialog.ShowDialog() != System.Windows.Forms.DialogResult.OK)
                    return;
                var w = new Window { Owner = this, Title = "Color por tecla", Width = 410, Height = 230, WindowStartupLocation = WindowStartupLocation.CenterOwner, Background = Ui.Brush("#1B2028"), Foreground = Ui.Brush("#E9EDF4") };
                w.Resources.MergedDictionaries.Add(Resources);
                var p = new StackPanel { Margin = new Thickness(20) };
                w.Content = p;
                p.Children.Add(Ui.Text(keyboard.Selected.Count + " teclas · " + dialog.Color.Name, 16));
                double brightness = 1;
                AddSlider(p, "Brillo", 0, 1, brightness, v => brightness = v);
                p.Children.Add(Ui.Button("Aplicar color", () =>
                {
                    Edit(() => { var l = NewLayer("solid"); l["name"] = "Color de " + keyboard.Selected.Count + " teclas"; l["color_mode"] = "single"; l["palette"] = new List<object> { new List<object> { dialog.Color.R / 255.0, dialog.Color.G / 255.0, dialog.Color.B / 255.0 } }; l["mask"] = keyboard.Selected.Select(v => (object)v).ToList(); l["brightness"] = brightness; Layers.Add(l); layerIndex = Layers.Count - 1; Scene["blackout"] = J.A(Scene["blackout"]).Where(v => !keyboard.Selected.Contains((int)J.N(v))).ToList(); });
                    RefreshLayers();
                    w.Close();
                }));
                w.ShowDialog();
            }
        }
    }
}
