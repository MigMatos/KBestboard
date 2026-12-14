using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;

namespace K500
{
    public partial class StudioWindow
    {
        bool modalEditing;
        bool automationSmokeDialogs;
        int automationSmokeDialogIndex;
        Window actionsManager;
        static readonly string[] BlendIds = { "normal", "add", "multiply", "screen", "max", "brightness_mask", "brightness_max", "color", "difference", "invert" };
        void EnvelopeControls(Panel parent, Dictionary<string, object> layer, Action<Action> mutate)
        {
            parent.Children.Add(Ui.Text("Rango de intensidad · 0 a 100 %", 14));
            AddSlider(parent, "Mínimo", 0, 1, J.N(layer["intensity_min"]), v => mutate(() => { layer["intensity_min"] = v; layer["intensity_max"] = Math.Max(v, J.N(layer["intensity_max"])); }));
            AddSlider(parent, "Máximo", 0, 1, J.N(layer["intensity_max"]), v => mutate(() => { layer["intensity_max"] = v; layer["intensity_min"] = Math.Min(v, J.N(layer["intensity_min"])); }));
            parent.Children.Add(Ui.Text("Respiración usa un ciclo completo por intervalo. El límite USB se aplica al resultado final.", 12, "#ADB5BF"));
        }
        void LocalChoice(Panel p, string label, Dictionary<string, object> value, string field, IEnumerable<string> options, Action changed)
        {
            p.Children.Add(Ui.Text(label, 12));
            var ids = options.ToArray(); var combo = Ui.Combo(ids.Select(OptionName), OptionName(J.S(value[field])));
            combo.SelectionChanged += (s, e) => { if (e.Source == combo && combo.SelectedIndex >= 0) { value[field] = ids[combo.SelectedIndex]; if (changed != null) changed(); } };
            p.Children.Add(combo);
        }
        void NumberField(Panel p, string label, Dictionary<string, object> value, string field, double min, double max, Action<Action> mutate, bool integer = true)
        {
            p.Children.Add(Ui.Text(label, 12)); var input = Ui.Field(J.S(value[field]));
            input.LostKeyboardFocus += (s, e) => {
                if (building) return;
                double n;
                if (Double.TryParse(input.Text, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out n) && !Double.IsNaN(n) && !Double.IsInfinity(n) && n >= min && n <= max && (field != "period_ms" || n == 0 || n >= 50) && (!integer || n == Math.Floor(n))) { if (J.N(value[field]) != n) mutate(() => value[field] = integer ? (object)(int)n : n); }
                else { input.Text = J.S(value[field]); Notify(label + ": " + min + "–" + max, true); }
            };
            p.Children.Add(input);
        }
        Window EditorDialog(string title, double width = 920, double height = 730)
        {
            var w = new Window { Owner = this, Title = title, Width = width, Height = height, MinWidth = 700, MinHeight = 500, Background = Ui.Brush("#080C11"), Foreground = Ui.Brush("#DCE2EF"), WindowStartupLocation = WindowStartupLocation.CenterOwner };
            w.Resources.MergedDictionaries.Add(Resources);
            w.Loaded += async (s,e) => { if (automationSmokeDialogs) { await System.Threading.Tasks.Task.Delay(150); CaptureWindow(w, SmokeImagePath("-dialog-v11-" + (++automationSmokeDialogIndex))); w.DialogResult = false; } };
            return w;
        }
        void EditCycles(Dictionary<string, object> layer)
        {
            var steps = J.A(J.Clone(layer["cycle_steps"]));
            var w = EditorDialog("Secuencia por ciclos · " + J.S(layer["name"]));
            var root = new DockPanel { Margin = new Thickness(20) }; w.Content = root;
            var bottom = Ui.Row(Ui.Button("Aplicar secuencia", () => { Edit(() => layer["cycle_steps"] = steps); w.DialogResult = true; }), Ui.Button("Cancelar", () => w.DialogResult = false));
            DockPanel.SetDock(bottom, Dock.Bottom); root.Children.Add(bottom);
            var header = new StackPanel(); header.Children.Add(Ui.Text("Cada ciclo puede tener una composición distinta", 21));
            header.Children.Add(Ui.Text("Los pasos se repiten en orden. La respiración modula la composición de cada paso usando su rango mínimo y máximo.", 13));
            DockPanel.SetDock(header, Dock.Top); root.Children.Add(header);
            var body = new StackPanel(); root.Children.Add(new ScrollViewer { Content = body, VerticalScrollBarVisibility = ScrollBarVisibility.Auto });
            int stepIndex = 0; Action render = null;
            render = () => {
                body.Children.Clear();
                body.Children.Add(Ui.Row(Ui.Button("+ Paso de color", () => { if (steps.Count >= 32) return; var l = NewLayer("solid"); l["color_mode"] = "single"; steps.Add(J.Obj("name", "Paso " + (steps.Count + 1), "cycles", 1, "layers", new List<object> { l })); stepIndex = steps.Count - 1; render(); }), Ui.Button("+ Copiar composición actual", () => { if (steps.Count >= 32) return; var content = J.A(J.Clone(Layers.Take(8).ToList())); foreach (var l in content.Select(J.D)) l["cycle_steps"] = new List<object>(); if (content.Count == 0) content.Add(NewLayer("solid")); steps.Add(J.Obj("name", "Composición", "cycles", 1, "layers", content)); stepIndex = steps.Count - 1; render(); })));
                if (steps.Count == 0) { body.Children.Add(Ui.Text("Sin pasos: la capa usa su efecto y su modo de color habitual.")); return; }
                stepIndex = Math.Max(0, Math.Min(stepIndex, steps.Count - 1));
                var choose = Ui.Combo(steps.Select((o, i) => (i + 1) + " · " + J.S(J.D(o)["name"]))); choose.SelectedIndex = stepIndex;
                choose.SelectionChanged += (s, e) => { if (e.Source == choose && choose.SelectedIndex >= 0) { stepIndex = choose.SelectedIndex; render(); } }; body.Children.Add(choose);
                var step = J.D(steps[stepIndex]);
                NumberField(body, "Ciclos de este paso", step, "cycles", 1, 1000, a => a());
                body.Children.Add(Ui.Row(Ui.Button("Subir paso", () => { if (stepIndex == 0) return; var o = steps[stepIndex]; steps.RemoveAt(stepIndex); steps.Insert(--stepIndex, o); render(); }), Ui.Button("Bajar paso", () => { if (stepIndex >= steps.Count - 1) return; var o = steps[stepIndex]; steps.RemoveAt(stepIndex); steps.Insert(++stepIndex, o); render(); }), Ui.Button("Eliminar paso", () => { steps.RemoveAt(stepIndex); render(); })));
                EditLayerSet(body, J.A(step["layers"]), render);
                body.Children.Add(Ui.Button("Previsualizar este paso", () => { zonePreviewScene = J.Obj("name", "Paso", "blackout", new List<object>(), "layers", J.Clone(step["layers"])); previewStage = "idle"; idleTime = 0; previewPlaying = true; }));
            };
            modalEditing = true;
            try { render(); w.ShowDialog(); } finally { modalEditing = false; zonePreviewScene = null; }
        }
        void EditLayerSet(Panel parent, List<object> layers, Action rebuild)
        {
            parent.Children.Add(Ui.Text("Capas del paso / acción", 17));
            parent.Children.Add(Ui.Button("+ Añadir efecto", () => { if (layers.Count < 8) { layers.Add(NewLayer("solid")); rebuild(); } }));
            foreach (var item in layers.ToList())
            {
                var l = J.D(item); var p = new StackPanel();
                Action<Action> mutate = a => a();
                EffectSelector(p, l, mutate, rebuild);
                LocalChoice(p, "Color", l, "color_mode", new[] { "single", "palette", "rgb", "random", "cycle_palette", "cycle_rgb" }, null);
                PaletteControls(p, l, mutate, rebuild);
                LocalChoice(p, "Mezcla", l, "blend", BlendIds, null);
                AddSlider(p, "Brillo", 0, 1, J.N(l["brightness"]), v => l["brightness"] = v);
                NumberField(p, "Intervalo (ms; 0 usa velocidad libre)", l, "period_ms", 0, 600000, mutate);
                AddSlider(p, "Velocidad libre", 0, 10, J.N(l["speed"]), v => { l["period_ms"] = 0; l["speed"] = v; });
                p.Children.Add(Ui.Text(J.A(l["mask"]).Count == 0 ? "Todas las teclas" : J.A(l["mask"]).Count + " teclas", 12));
                Action<string> mask = side => { l["mask"] = J.A(layout["keys"]).Select(J.D).Where(k => side == "left" ? J.N(k["x"]) < J.N(layout["width"]) / 2 : J.N(k["x"]) >= J.N(layout["width"]) / 2).Select(k => k["id"]).ToList(); rebuild(); };
                p.Children.Add(Ui.Row(Ui.Button("Mitad izquierda", () => mask("left")), Ui.Button("Mitad derecha", () => mask("right")), Ui.Button("Todas", () => { l["mask"] = new List<object>(); rebuild(); }), Ui.Button("Selección", () => { if (PickKeys()) { l["mask"] = keyboard.Selected.Select(v => (object)v).ToList(); rebuild(); } })));
                p.Children.Add(Ui.Button("Quitar capa", () => { if (layers.Count > 1) { layers.Remove(item); rebuild(); } }));
                parent.Children.Add(Ui.Card(p));
            }
        }
        UIElement ActionControls()
        {
            var p = new StackPanel(); p.Children.Add(Ui.Text("Acciones al pulsar o soltar", 18));
            p.Children.Add(Ui.Text("Lectura de teclas sólo para iluminación. Las combinaciones requieren todas sus teclas; las repeticiones automáticas no crean nuevas acciones.", 12));
            var actions = J.A(Profile["actions"]);
            foreach (var item in actions.ToList())
            {
                var a = J.D(item); var row = new StackPanel();
                Check(row, J.S(a["name"]), a, "enabled");
                row.Children.Add(Ui.Row(Ui.Button("Configurar…", () => EditAction(a)), Ui.Button("Eliminar", () => { Edit(() => actions.Remove(item)); RefreshActionManager(); })));
                p.Children.Add(Ui.Card(row));
            }
            p.Children.Add(Ui.Button("+ Crear acción", () => {
                if (actions.Count >= 32) return;
                var a = J.Obj("id", Guid.NewGuid().ToString("N"), "name", "Onda de tecla", "enabled", true, "keys", new List<object>(), "event", "press", "shape", "circle", "origin", "pressed", "duration_ms", 1000, "delay_ms", 0, "cooldown_ms", 50, "radius", 1.0, "blend", "screen", "opacity", 1.0, "idle", "overlay", "transitions", "overlay", "layers", new List<object> { NewLayer("rainbow") });
                if (EditAction(a)) { Edit(() => actions.Add(a)); RefreshActionManager(); }
            })); return p;
        }
        void RefreshActionManager() { BuildUI(); if (actionsManager != null) actionsManager.Content = new ScrollViewer { Content = ActionControls(), VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Margin = new Thickness(20) }; }
        void OpenActionManager() {
            if (actionsManager != null) { actionsManager.Activate(); return; }
            actionsManager = EditorDialog("Acciones de teclado", 780, 600);
            actionsManager.Content = new ScrollViewer { Content = ActionControls(), VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Margin = new Thickness(20) };
            modalEditing = true; try { actionsManager.ShowDialog(); } finally { actionsManager = null; modalEditing = false; }
        }
        bool EditAction(Dictionary<string, object> original)
        {
            var a = J.D(J.Clone(original)); var w = EditorDialog("Acción de teclado");
            var root = new DockPanel { Margin = new Thickness(20) }; w.Content = root;
            var foot = Ui.Row(Ui.Button("Aplicar acción", () => { Edit(() => { original.Clear(); foreach (var kv in a) original[kv.Key] = kv.Value; }); w.DialogResult = true; }), Ui.Button("Cancelar", () => w.DialogResult = false));
            DockPanel.SetDock(foot, Dock.Bottom); root.Children.Add(foot);
            var p = new StackPanel(); root.Children.Add(new ScrollViewer { Content = p, VerticalScrollBarVisibility = ScrollBarVisibility.Auto });
            Action render = null; render = () => {
                p.Children.Clear();
                var name = Ui.Field(J.S(a["name"])); name.TextChanged += (s, e) => a["name"] = name.Text; p.Children.Add(name);
                p.Children.Add(Ui.Text(J.A(a["keys"]).Count == 0 ? "Disparador: cualquier tecla" : "Disparador: combinación de " + J.A(a["keys"]).Count + " teclas", 16));
                p.Children.Add(Ui.Row(Ui.Button("Elegir tecla / combinación", () => { if (PickKeys() && keyboard.Selected.Count <= 16) { a["keys"] = keyboard.Selected.Select(v => (object)v).ToList(); render(); } }), Ui.Button("Cualquier tecla", () => { a["keys"] = new List<object>(); render(); })));
                LocalChoice(p, "Evento", a, "event", new[] { "press", "release" }, null);
                LocalChoice(p, "Forma", a, "shape", new[] { "circle", "cross", "row", "column", "square", "diamond", "keys", "all" }, null);
                if (!a.ContainsKey("color")) a["color"] = "layers";
                LocalChoice(p, "Color", a, "color", new[] { "layers", "spectrum" }, null);
                LocalChoice(p, "Origen", a, "origin", new[] { "pressed", "center" }, null);
                NumberField(p, "Duración (ms)", a, "duration_ms", 50, 60000, f => f());
                NumberField(p, "Retraso (ms)", a, "delay_ms", 0, 60000, f => f());
                NumberField(p, "Intervalo mínimo entre disparos (ms)", a, "cooldown_ms", 0, 60000, f => f());
                AddSlider(p, "Alcance", .01, 2, J.N(a["radius"]), v => a["radius"] = v);
                LocalChoice(p, "Mezcla", a, "blend", BlendIds, null);
                LocalChoice(p, "Durante idle", a, "idle", new[] { "overlay", "replace", "ignore" }, null);
                LocalChoice(p, "Durante entrada / salida", a, "transitions", new[] { "overlay", "replace", "ignore" }, null);
                EditLayerSet(p, J.A(a["layers"]), render);
            };
            modalEditing = true; try { render(); return w.ShowDialog() == true; } finally { modalEditing = false; }
        }
    }
}
