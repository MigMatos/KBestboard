using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
namespace K500
{
    public partial class StudioWindow
    {
        object layerClipboard;
        void FilterLibrary()
        {
            if (libraryList == null)
                return;
            bool was = building;
            building = true;
            libraryList.Items.Clear();
            foreach (var o in catalog)
            {
                var c = J.D(o);
                var scene = J.D(c["scene"]);
                string name = J.S(scene["name"]);
                if ((category != "Todas" && J.S(c["category"]) != category) || name.IndexOf(search, StringComparison.OrdinalIgnoreCase) < 0)
                    continue;
                var p = new StackPanel();
                p.Children.Add(Ui.Text(name, 13));
                p.Children.Add(Ui.Text(J.S(c["category"]) + "  ·  " + J.A(scene["layers"]).Count + " capas", 10, "#93A8C2"));
                libraryList.Items.Add(new ListBoxItem { Content = p, Tag = c });
            }
            building = was;
        }
        void ApplyComposition(Dictionary<string, object> composition)
        {
            Edit(() => { Profile["scene"] = J.Clone(composition["scene"]); layerIndex = 0; });
            sceneTitle.Text = J.S(Scene["name"]);
            RefreshLayers();
            Notify("Composición aplicada a la vista previa. Guarda para conservarla.");
        }
        bool refreshingLayers, rebuildingInspector;
        void RefreshLayers()
        {
            if (layerList == null)
                return;
            refreshingLayers = true;
            try {
            layerList.Items.Clear();
            for (int i = 0; i < Layers.Count; i++)
            {
                var l = J.D(Layers[i]);
                var p = new StackPanel();
                p.Children.Add(Ui.UserText((J.B(l["enabled"]) ? "" : I18n.T("[Pausada] ")) + J.S(l["name"]), 13));
                int mask = J.A(l["mask"]).Count;
                p.Children.Add(Ui.Text((mask == 0 ? "Todas las teclas" : mask + " teclas") + " · " + J.S(l["blend"]), 10, "#93A8C2"));
                layerList.Items.Add(p);
            }
            layerIndex = Math.Min(layerIndex, Math.Max(0, Layers.Count - 1));
            if (Layers.Count > 0)
                layerList.SelectedIndex = layerIndex;
            } finally { refreshingLayers = false; }
            BuildInspector();
        }
        void MoveLayer(int delta)
        {
            int dest = layerIndex + delta;
            if (dest < 0 || dest >= Layers.Count)
                return;
            Edit(() => { var l = Layers[layerIndex]; Layers.RemoveAt(layerIndex); Layers.Insert(dest, l); layerIndex = dest; });
            RefreshLayers();
        }
        int inspectorTabIndex;
        TabControl inspectorTabs;
        void InspectorPage(string title, Action build)
        {
            inspector = new StackPanel { Margin = new Thickness(2, 12, 10, 0) };
            build();
            inspectorTabs.Items.Add(new TabItem { Header = title, Content = new ScrollViewer { Content = inspector, VerticalScrollBarVisibility = ScrollBarVisibility.Auto } });
        }
        void BuildInspector()
        {
            if (inspectorTabs == null || rebuildingInspector)
                return;
            rebuildingInspector = true;
            try {
            int selected = inspectorTabIndex;
            inspectorTabs.Items.Clear();
            audioMeter = null;
            if (previewStage != "idle") {
                inspectorTabs.Items.Add(new TabItem { Header = previewStage == "entry" ? "Entrada" : "Salida", Content = new ScrollViewer { Content = TransitionEditor(previewStage == "entry" ? "Al activar" : "Al abandonar", previewStage), VerticalScrollBarVisibility = ScrollBarVisibility.Auto } });
                return;
            }
            if (Layers.Count == 0)
            {
                inspectorTabs.Items.Add(new TabItem { Header = "Capa", Content = Ui.Text("Elige un efecto a la izquierda o configura una selección de teclas.") });
                return;
            }
            var l = J.D(Layers[Math.Min(layerIndex, Layers.Count - 1)]);
            InspectorPage("Color", () =>
            {
                inspector.Children.Add(Ui.Text("Color de la capa", 17));
                var name = Ui.Field(J.S(l["name"]));
                name.ToolTip = "Nombre de esta capa";
                name.LostKeyboardFocus += (s, e) => { if (building) return; if (name.Text != J.S(l["name"]) && !String.IsNullOrWhiteSpace(name.Text)) { Edit(() => l["name"] = name.Text); RefreshLayers(); } };
                inspector.Children.Add(name);
                Check(inspector, "Capa activa", l, "enabled");
                Choice(inspector, "Cómo colorear las teclas", l, "color_mode", new[] { "single", "palette", "rgb", "random", "cycle_palette", "cycle_rgb" });
                PaletteControls(inspector, l, Edit, BuildInspector);
                AddSlider(inspector, "Brillo", 0, 1, J.N(l["brightness"]), v => Edit(() => l["brightness"] = v));
                var advanced = new StackPanel();
                AddSlider(advanced, "Opacidad de la capa", 0, 1, J.N(l["opacity"]), v => Edit(() => l["opacity"] = v));
                Choice(advanced, "Combinar con capas inferiores", l, "blend", BlendIds);
                inspector.Children.Add(new Expander { Header = "Mezcla de capas", Content = advanced });
            });
            InspectorPage("Animación", () =>
            {
                inspector.Children.Add(Ui.Text("Animación continua · idle", 17));
                EffectSelector(inspector, l, Edit, BuildInspector);
                IntervalControls(inspector, l, Edit, BuildInspector);
                Check(inspector, "Invertir movimiento", l, "reverse");
                var geometry = new StackPanel();
                AddSlider(geometry, "Escala", .1, 5, J.N(l["scale"]), v => Edit(() => l["scale"] = v));
                AddSlider(geometry, "Ángulo", -180, 180, J.N(l["angle"]), v => Edit(() => l["angle"] = v));
                inspector.Children.Add(new Expander { Header = "Geometría del efecto", Content = geometry });
                EnvelopeControls(inspector, l, Edit);
                inspector.Children.Add(Ui.Button("Secuencia por ciclos...", () => EditCycles(l)));
                inspector.Children.Add(new Expander { Header = "Acciones de teclado", Content = ActionControls() });
            });
            InspectorPage("Zona", () =>
            {
                int count = J.A(l["mask"]).Count;
                inspector.Children.Add(Ui.Text(count == 0 ? "Todo el teclado" : count + " teclas de esta capa", 17));
                inspector.Children.Add(Ui.Button("Usar selección del teclado", () => { if (keyboard.Selected.Count == 0) { Notify("Selecciona una o más teclas", true); return; } Edit(() => l["mask"] = keyboard.Selected.OrderBy(v => v).Select(v => (object)v).ToList()); RefreshLayers(); }));
                inspector.Children.Add(Ui.Button("Ver teclas de esta capa", () => { keyboard.Selected.Clear(); if (J.A(l["mask"]).Count == 0) keyboard.SelectAll(); else { keyboard.Selected.UnionWith(J.A(l["mask"]).Select(v => (int)J.N(v))); keyboard.Changed(); } }));
                inspector.Children.Add(Ui.Button("Aplicar a todas", () => { Edit(() => l["mask"] = new List<object>()); RefreshLayers(); }));
                Choice(inspector, "Aplicar la animación a…", l, "activity", new[] { "all", "lit", "unlit" });
                inspector.Children.Add(Ui.Text("Encendidas y apagadas se calcula sobre las capas inferiores, antes de aplicar esta capa.", 12, "#ADB5BF"));
                inspector.Children.Add(Ui.Button("Excluir las teclas seleccionadas", () => { Edit(() => l["exclude_mask"] = keyboard.Selected.Select(v => (object)v).ToList()); RefreshLayers(); }));
                inspector.Children.Add(Ui.Text(J.A(l["exclude_mask"]).Count + " teclas excluidas", 12));
                inspector.Children.Add(Ui.Button("Quitar exclusiones", () => { Edit(() => l["exclude_mask"] = new List<object>()); RefreshLayers(); }));
                inspector.Children.Add(Ui.Button("Abrir editor de selección…", OpenZoneEditor));
            });
            InspectorPage("Fuente", () => LayerExtras(l));
            inspectorTabs.SelectedIndex = Math.Min(selected, inspectorTabs.Items.Count - 1);
            } finally { rebuildingInspector = false; }
        }
        void EffectSelector(Panel parent, Dictionary<string, object> layer, Action<Action> mutate, Action rebuild)
        {
            var ids = engines.Select(o => J.S(J.A(o)[0])).Concat(scripts.Select(o => "script:" + J.S(J.D(o)["id"]))).ToArray();
            var labels = engines.Select(o => J.S(J.A(o)[1])).Concat(scripts.Select(o => J.S(J.D(o)["name"]))).ToArray();
            parent.Children.Add(Ui.Text("Efecto", 12));
            var select = Ui.Combo(labels, labels[Math.Max(0, Array.IndexOf(ids, J.S(layer["engine"])))]);
            select.SelectionChanged += (s, e) => { if (select.SelectedIndex >= 0) { mutate(() => layer["engine"] = ids[select.SelectedIndex]); rebuild(); } };
            parent.Children.Add(select);
        }
        void IntervalControls(Panel parent, Dictionary<string, object> l, Action<Action> mutate, Action rebuild)
        {
            var values = new System.Collections.Generic.List<int> { 0, 20000, 8000, 2000, 800, 250 };
            var labels = new System.Collections.Generic.List<string> { "Libre · usar velocidad", "Muy lento · 20 s", "Lento · 8 s", "Normal · 2 s", "Rápido · 0.8 s", "Muy rápido · 0.25 s" };
            int current = (int)J.N(l["period_ms"]);
            if (!values.Contains(current))
            {
                values.Add(current);
                labels.Add("Personalizado · " + current + " ms");
            }
            parent.Children.Add(Ui.Text("Ritmo", 12));
            var preset = Ui.Combo(labels, labels[values.IndexOf(current)]);
            bool speedEditing = false;
            preset.SelectionChanged += (s, e) => { if (!speedEditing && e.Source == preset && preset.SelectedIndex >= 0) { mutate(() => l["period_ms"] = values[preset.SelectedIndex]); rebuild(); } };
            parent.Children.Add(preset);
            var custom = Ui.Field(J.S(l["period_ms"]));
            parent.Children.Add(Ui.Text("Intervalo base (ms). 0 usa la velocidad libre.", 12));
            custom.LostKeyboardFocus += (s, e) => { if (building) return; int ms; if (Int32.TryParse(custom.Text, out ms) && (ms == 0 || (ms >= 50 && ms <= 600000))) { if (ms != (int)J.N(l["period_ms"])) mutate(() => l["period_ms"] = ms); } else { custom.Text = J.S(l["period_ms"]); Notify("Usa 0 o un intervalo de 50 a 600000 ms", true); } };
            parent.Children.Add(custom);
            AddSlider(parent, "Velocidad libre", 0, 10, J.N(l["speed"]), v => { mutate(() => { l["period_ms"] = 0; l["speed"] = v; }); speedEditing = true; preset.SelectedIndex = 0; speedEditing = false; custom.Text = "0"; });
        }
        void PaletteControls(Panel parent, Dictionary<string, object> l, Action<Action> mutate, Action rebuild)
        {
            parent.Children.Add(Ui.Text("Paleta · clic en un color para editarlo", 12));
            var colors = J.A(l["palette"]);
            var swatches = new WrapPanel();
            for (int i = 0; i < colors.Count; i++)
            {
                int index = i;
                var c = ToColor(colors[i]);
                var b = Ui.Button("", () => { using (var d = new System.Windows.Forms.ColorDialog { FullOpen = true, Color = System.Drawing.Color.FromArgb(c.R, c.G, c.B) }) { if (d.ShowDialog() == System.Windows.Forms.DialogResult.OK) { mutate(() => colors[index] = new List<object> { d.Color.R / 255.0, d.Color.G / 255.0, d.Color.B / 255.0 }); rebuild(); } } });
                b.Width = 42;
                b.Height = 36;
                b.Background = new SolidColorBrush(c);
                b.ToolTip = c.ToString();
                swatches.Children.Add(b);
            }
            swatches.Children.Add(Ui.Button("+", () => { if (colors.Count < 16) { mutate(() => colors.Add(new List<object> { 1.0, 1.0, 1.0 })); rebuild(); } }));
            if (colors.Count > 1)
                swatches.Children.Add(Ui.Button("−", () => { mutate(() => colors.RemoveAt(colors.Count - 1)); rebuild(); }));
            parent.Children.Add(swatches);
            parent.Children.Add(Ui.Text("Color único usa el primer color. RGB y aleatorio generan sus propios colores.", 12, "#ADB5BF"));
        }
        void AddSlider(Panel parent, string name, double min, double max, double value, Action<double> changed)
        {
            Func<double, string> display = v => min == 0 && max == 1 ? (v * 100).ToString("0") + " %" : v.ToString("0.##");
            var label = Ui.Text(name + "  " + display(value), 11, "#AABBD1");
            parent.Children.Add(label);
            var slider = new Slider { Minimum = min, Maximum = max, Value = value, Margin = new Thickness(0, 0, 12, 12), SmallChange = (max - min) / 100 };
            slider.ValueChanged += (s, e) => { label.Text = I18n.T(name) + "  " + display(slider.Value); changed(slider.Value); };
            parent.Children.Add(slider);
        }
        void SaveGroup()
        {
            if (keyboard.Selected.Count == 0)
            {
                Notify("Selecciona las teclas del grupo", true);
                return;
            }
            var name = Ui.Prompt(this, "Guardar grupo", "Nombre", "Mi grupo");
            if (String.IsNullOrWhiteSpace(name))
                return;
            if (J.D(config["groups"]).ContainsKey(name) && MessageBox.Show(this, "¿Reemplazar el grupo existente?", name, MessageBoxButton.YesNo) != MessageBoxResult.Yes)
                return;
            Edit(() => J.D(config["groups"])[name] = keyboard.Selected.OrderBy(i => i).Select(i => (object)i).ToList());
            BuildUI();
        }
        void ChooseKeys()
        {
            PickKeys();
        }
        bool PickKeys()
        {
            var w = new Window { Title = "Seleccionar teclas", Owner = this, Width = 510, Height = 620, WindowStartupLocation = WindowStartupLocation.CenterOwner, Background = Ui.Brush("#101622"), Foreground = Ui.Brush("#DCE2EF") };
            w.Resources.MergedDictionaries.Add(Resources);
            var dock = new DockPanel { Margin = new Thickness(20) };
            var list = new ListBox { SelectionMode = SelectionMode.Multiple };
            foreach (var o in keyboard.Keys)
            {
                var k = J.D(o);
                var item = new ListBoxItem { Content = J.S(k["label"]) + "  · posición " + J.S(k["id"]), Tag = (int)J.N(k["id"]) };
                list.Items.Add(item);
                if (keyboard.Selected.Contains((int)item.Tag))
                    item.IsSelected = true;
            }
            var bottom = Ui.Row(Ui.Button("Aplicar selección", () => { keyboard.Selected.Clear(); foreach (ListBoxItem item in list.SelectedItems) keyboard.Selected.Add((int)item.Tag); keyboard.Changed(); w.DialogResult = true; }), Ui.Button("Todas", () => list.SelectAll()), Ui.Button("Limpiar", () => list.UnselectAll()));
            DockPanel.SetDock(bottom, Dock.Bottom);
            dock.Children.Add(bottom);
            dock.Children.Add(list);
            w.Content = dock;
            return w.ShowDialog() == true;
        }
    }
}
