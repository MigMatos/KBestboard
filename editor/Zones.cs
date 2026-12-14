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
        Window zoneWindow;
        bool zoneSmokeTesting, zoneSmokeOpened;
        KeyboardView zoneKeyboard;
        Dictionary<string, object> zonePreviewScene;
        Dictionary<string, object> EditingScene
        {
            get
            {
                return zonePreviewScene ?? Scene;
            }
        }

        static Dictionary<string, object> ComposeZone(Dictionary<string, object> original, Dictionary<string, object> draft, IEnumerable<int> keys, int replaceIndex)
        {
            var ids = keys.Distinct().OrderBy(v => v).ToArray();
            if (ids.Length == 0 || ids.Any(v => v < 1 || v > 95))
                throw new InvalidOperationException("Selecciona entre 1 y 95 teclas válidas.");
            var scene = J.D(J.Clone(original));
            var layers = J.A(scene["layers"]);
            var layer = J.D(J.Clone(draft));
            layer["mask"] = ids.Select(v => (object)v).ToList();
            if (replaceIndex >= 0 && replaceIndex < layers.Count)
                layers[replaceIndex] = layer;
            else
            {
                if (layers.Count >= 32)
                    throw new InvalidOperationException("La escena ya tiene 32 capas. Elige actualizar una capa existente.");
                layers.Add(layer);
            }
            // Explicitly configuring a dark key makes it available to this zone.
            scene["blackout"] = J.A(scene["blackout"]).Where(v => !ids.Contains((int)J.N(v))).ToList();
            return scene;
        }
        void OpenZoneEditor()
        {
            if (keyboard.Selected.Count == 0)
            {
                Notify("Selecciona una o varias teclas y pulsa Configurar selección.", true);
                return;
            }
            if (zoneWindow != null)
            {
                zoneWindow.Activate();
                return;
            }
            var ids = keyboard.Selected.OrderBy(v => v).ToArray();
            var original = J.D(J.Clone(Scene));
            int originalIndex = layerIndex;
            bool replace = false, applied = false, modified = false;
            var draft = NewLayer("solid");
            draft["name"] = "Zona · " + ids.Length + " teclas";
            draft["color_mode"] = "single";
            var oldStage = previewStage;
            previewStage = "idle";
            zoneWindow = new Window { Owner = this, Title = "Configurar zona · " + ids.Length + " teclas", Width = 970, Height = 710, MinWidth = 800, MinHeight = 600, WindowStartupLocation = WindowStartupLocation.CenterOwner, Background = Ui.Brush("#121923"), Foreground = Ui.Brush("#E4EAF5"), FontFamily = new FontFamily("Segoe UI"), FontSize = 13 };
            zoneWindow.Resources.MergedDictionaries.Add(Resources);
            var root = new DockPanel { Margin = new Thickness(22) };
            zoneWindow.Content = root;
            var header = new StackPanel();
            header.Children.Add(Ui.Text("Personaliza esta selección", 23));
            string labels = String.Join(" · ", J.A(layout["keys"]).Select(J.D).Where(k => ids.Contains((int)J.N(k["id"]))).Select(k => J.S(k["label"])));
            header.Children.Add(Ui.Text(labels, 13, "#ADBFD2"));
            header.Children.Add(Ui.Text("Los ajustes se previsualizan mientras editas. Aplicar zona los incorpora al perfil; Guardar los conserva al cerrar.", 12, "#ADB5BF"));
            DockPanel.SetDock(header, Dock.Top);
            root.Children.Add(header);
            var bottom = new StackPanel();
            var error = Ui.Text("", 12, "#FFB4AB");
            bottom.Children.Add(error);
            var actions = new WrapPanel();
            actions.Children.Add(Ui.Button("Aplicar zona", () =>
            {
                try
                {
                    var candidate = ComposeZone(original, draft, ids, replace ? originalIndex : -1);
                    Edit(() => Profile["scene"] = candidate);
                    layerIndex = replace ? originalIndex : J.A(candidate["layers"]).Count - 1;
                    zonePreviewScene = null;
                    sceneTitle.Text = J.S(Scene["name"]);
                    RefreshLayers();
                    applied = true;
                    zoneWindow.Close();
                    Notify("Zona aplicada. Guarda el perfil para conservarla.");
                }
                catch (Exception e) { error.Text = e.Message; }
            }));
            actions.Children.Add(Ui.Button("Cancelar", () => { modified = false; zoneWindow.Close(); }));
            bottom.Children.Add(actions);
            DockPanel.SetDock(bottom, Dock.Bottom);
            root.Children.Add(bottom);
            var content = new Grid();
            content.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
            content.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(365) });
            root.Children.Add(content);
            var left = new StackPanel { Margin = new Thickness(0, 12, 22, 0) };
            zoneKeyboard = new KeyboardView { Keys = J.A(layout["keys"]), LayoutWidth = J.N(layout["width"]), LayoutHeight = J.N(layout["height"]), Colors = keyboard.Colors, Height = 215, IsHitTestVisible = false };
            zoneKeyboard.Selected.UnionWith(ids);
            left.Children.Add(zoneKeyboard);
            var destination = Ui.Combo(new[] { "Añadir una capa a esta zona", "Actualizar la capa seleccionada" });
            left.Children.Add(Ui.Text("¿Cómo se incorpora al perfil?", 14));
            left.Children.Add(destination);
            left.Children.Add(Ui.Text("Una nueva capa conserva las anteriores y afecta sólo a las teclas resaltadas. Actualizar sustituye el área y los ajustes de la capa seleccionada.", 12, "#ADB5BF"));
            var blocked = ids.Count(id => J.A(original["blackout"]).Any(v => (int)J.N(v) == id));
            if (blocked > 0)
                left.Children.Add(Ui.Text(blocked + " teclas estaban bloqueadas en negro. Aplicar esta zona las habilitará.", 12, "#E8C186"));
            var live = new CheckBox { Content = "Ver también en el teclado", IsChecked = livePreviewEnabled, Margin = new Thickness(0, 18, 0, 8) };
            live.Click += async (s, e) => { await SetLivePreview(live.IsChecked == true); };
            left.Children.Add(live);
            left.Children.Add(Ui.Text("Sin esta casilla, la prueba se queda en pantalla. Cancelar vuelve a la escena anterior.", 12, "#ADB5BF"));
            content.Children.Add(left);
            var pages = new TabControl();
            Grid.SetColumn(pages, 1);
            content.Children.Add(pages);
            Action preview = () => { try { zonePreviewScene = ComposeZone(original, draft, ids, replace ? originalIndex : -1); error.Text = ""; } catch (Exception e) { zonePreviewScene = null; error.Text = e.Message; } };
            Action rebuild = null;
            Action<Action> mutate = a => { a(); modified = true; preview(); };
            rebuild = () =>
            {
                int selected = pages.SelectedIndex;
                pages.Items.Clear();
                var color = new StackPanel { Margin = new Thickness(4, 12, 10, 0) };
                var name = Ui.Field(J.S(draft["name"]));
                name.ToolTip = "Nombre de la zona";
                name.TextChanged += (s, e) => mutate(() => draft["name"] = name.Text);
                color.Children.Add(name);
                var modes = new[] { "single", "palette", "rgb", "random" };
                var mode = Ui.Combo(modes.Select(OptionName), OptionName(J.S(draft["color_mode"])));
                mode.SelectionChanged += (s, e) => { if (mode.SelectedIndex >= 0) mutate(() => draft["color_mode"] = modes[mode.SelectedIndex]); };
                color.Children.Add(Ui.Text("Modo de color", 12));
                color.Children.Add(mode);
                PaletteControls(color, draft, mutate, rebuild);
                AddSlider(color, "Brillo de la zona", 0, 1, J.N(draft["brightness"]), v => mutate(() => draft["brightness"] = v));
                pages.Items.Add(new TabItem { Header = "Color", Content = new ScrollViewer { Content = color, VerticalScrollBarVisibility = ScrollBarVisibility.Auto } });
                var motion = new StackPanel { Margin = new Thickness(4, 12, 10, 0) };
                EffectSelector(motion, draft, mutate, rebuild);
                IntervalControls(motion, draft, mutate, rebuild);
                var reverse = new CheckBox { Content = "Invertir movimiento", IsChecked = J.B(draft["reverse"]) };
                reverse.Click += (s, e) => mutate(() => draft["reverse"] = reverse.IsChecked == true);
                motion.Children.Add(reverse);
                motion.Children.Add(Ui.Text("Tras aplicar puedes ajustar audio, reloj y otras fuentes en la pestaña Fuente del inspector.", 12, "#ADB5BF"));
                pages.Items.Add(new TabItem { Header = "Animación", Content = new ScrollViewer { Content = motion, VerticalScrollBarVisibility = ScrollBarVisibility.Auto } });
                pages.SelectedIndex = Math.Max(0, selected);
            };
            destination.SelectionChanged += (s, e) => { replace = destination.SelectedIndex == 1; if (replace && Layers.Count > 0) draft = J.D(J.Clone(Layers[originalIndex])); else if (replace) { destination.SelectedIndex = 0; return; } modified = true; preview(); rebuild(); };
            zoneWindow.Closing += (s, e) => { if (!applied && modified && MessageBox.Show(zoneWindow, "¿Descartar los ajustes de esta zona?", "Zona sin aplicar", MessageBoxButton.YesNo, MessageBoxImage.Question) != MessageBoxResult.Yes) e.Cancel = true; };
            zoneWindow.Closed += (s, e) => { zonePreviewScene = null; zoneKeyboard = null; zoneWindow = null; previewStage = oldStage; };
            if (zoneSmokeTesting)
                zoneWindow.Loaded += async (s, e) =>
                {
                    zoneSmokeOpened = pages.Items.Count == 2 && zoneKeyboard.Selected.Count == ids.Length && zonePreviewScene != null;
                    await System.Threading.Tasks.Task.Delay(250);
                    await Poll();
                    CaptureWindow(zoneWindow, SmokeImagePath("-zone"));
                    await zoneWindow.Dispatcher.InvokeAsync(new Action(() => { modified = false; zoneWindow.Close(); }));
                };
            rebuild();
            preview();
            zoneWindow.ShowDialog();
        }
    }
}
