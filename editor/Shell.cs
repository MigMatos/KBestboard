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
        void BuildUI()
        {
            if (building) return;
            building = true;
            try {
            ApplyTheme();
            int selectedTab = tabs == null ? 0 : tabs.SelectedIndex;
            var selected = keyboard == null ? new HashSet<int>() : new HashSet<int>(keyboard.Selected);
            profileIndex = Math.Min(profileIndex, Profiles.Count - 1);
            layerIndex = Math.Min(layerIndex, Math.Max(0, Layers.Count - 1));
            Background = Ui.LightTheme ? (Brush)new SolidColorBrush(Color.FromRgb(244, 246, 248)) : new LinearGradientBrush(Color.FromRgb(2, 4, 7), Color.FromRgb(11, 16, 22), 80);
            var shell = new DockPanel { Margin = new Thickness(18, 12, 18, 10) };
            var header = new DockPanel();
            var actions = Ui.Row(Ui.Button("Deshacer", Undo), Ui.Button("Rehacer", Redo));
            connectButton = Ui.Button(connected ? "Desconectar RGB" : "Conectar RGB", async () =>
            {
                connectButton.IsEnabled = false;
                try
                {
                    await Bridge.Call(connected ? J.Obj("op", "disconnect_lighting") : J.Obj("op", "connect_lighting", "prepared_music_mode", true));
                    await Poll();
                }
                catch (Exception e) { Notify(e.Message, true); }
                finally { connectButton.IsEnabled = true; }
            });
            connectButton.ToolTip = "Streaming/music mode must already be enabled; close other lighting controllers before connecting.";
            actions.Children.Add(connectButton);
            saveButton = Ui.Button(dirty ? "Guardar y aplicar •" : "Guardar y aplicar", Save);
            saveButton.Background = Ui.Brush("#265244");
            actions.Children.Add(saveButton);
            DockPanel.SetDock(actions, Dock.Right);
            header.Children.Add(actions);
            var brand = Ui.UserText("KBestboard", 20, "#F3F4F5");
            brand.Margin = new Thickness(0, 4, 24, 0);
            var options = EditingChoices();
            var profiles = Ui.UserCombo(options.Select(o => o.Label));
            profiles.Width = 235;
            profiles.SelectedIndex = Math.Max(0, options.FindIndex(o => o.Group == externalGroupId && (externalGroupId != null || o.Index == profileIndex)));
            profiles.SelectionChanged += (s, e) => { if (!building && e.Source == profiles && profiles.SelectedIndex >= 0) { System.Windows.Input.Keyboard.ClearFocus(); var option = options[profiles.SelectedIndex]; externalGroupId = option.Group; if (externalGroupId == null) profileIndex = option.Index; else externalProfileIndex = option.Index; layerIndex = 0; previewProgress = 0; BuildUI(); } };
            var selectors = Ui.Row(brand, profiles);
            if (ExternalGroup != null) {
                var children=J.A(ExternalGroup["profiles"]);var sub=Ui.UserCombo(children.Select(o=>J.S(J.D(o)["name"])));sub.Width=180;sub.SelectedIndex=Math.Min(externalProfileIndex,children.Count-1);
                sub.SelectionChanged += (s,e) => {if(!building && e.Source==sub && sub.SelectedIndex>=0){System.Windows.Input.Keyboard.ClearFocus();externalProfileIndex=sub.SelectedIndex;layerIndex=0;previewProgress=0;BuildUI();}};
                selectors.Children.Add(sub);
            }
            header.Children.Add(Ui.Row(selectors, Ui.Button("+ Perfil", NewProfile), Ui.Button("Usar perfil", ActivateEditingProfile), Ui.Button("Autom\u00e1tico", () => { Edit(() => config["manual_profile"] = null); Save(); })));
            DockPanel.SetDock(header, Dock.Top);
            shell.Children.Add(header);
            var notice = DraftNotice();
            DockPanel.SetDock(notice, Dock.Top);
            shell.Children.Add(notice);
            var footer = new DockPanel { Margin = new Thickness(0, 10, 0, 0) };
            metricsText = Ui.Text("Motor residente", 11, "#B1B7C0");
            DockPanel.SetDock(metricsText, Dock.Right);
            footer.Children.Add(metricsText);
            activeStatus = Ui.Text("Perfil activo", 12, "#B1B7C0");
            message = Ui.Text("La vista previa muestra lo que editas. «Guardar y aplicar» actualiza el teclado conectado.", 12, "#B1B7C0");
            footer.Children.Add(new StackPanel { Children = { activeStatus, message } });
            DockPanel.SetDock(footer, Dock.Bottom);
            shell.Children.Add(footer);
            keyboard = new KeyboardView { Keys = J.A(layout["keys"]), LayoutWidth = J.N(layout["width"]), LayoutHeight = J.N(layout["height"]) };
            keyboard.Selected.UnionWith(selected);
            var context = new ContextMenu();
            var configure = new MenuItem { Header = "Configurar selección…" };
            configure.Click += (s, e) => OpenZoneEditor();
            context.Items.Add(configure);
            keyboard.ContextMenu = context;
            keyboard.MouseLeftButtonUp += (s, e) => { if (e.ClickCount == 2) Dispatcher.BeginInvoke(new Action(OpenZoneEditor)); };
            keyboard.SelectionChanged += () => { if (selectionText != null) selectionText.Text = keyboard.Selected.Count + " teclas seleccionadas"; };
            tabs = new TabControl();
            tabs.Items.Add(new TabItem { Header = NavHeader("\uE790", "Iluminación"), Content = BuildLights() });
            tabs.Items.Add(new TabItem { Header = NavHeader("\uE8A5", "Perfiles"), Content = BuildProfiles() });
            tabs.Items.Add(new TabItem { Header = NavHeader("\uE74C", "Extensiones"), Content = BuildExtensions() });
            tabs.Items.Add(new TabItem { Header = NavHeader("\uE713", "Ajustes"), Content = BuildSettings() });
            tabs.SelectedIndex = Math.Max(0, Math.Min(selectedTab, tabs.Items.Count - 1));
            shell.Children.Add(tabs);
            Content = shell;
            I18n.Localize(shell);
            } finally { building = false; }
        }
        UIElement BuildLights()
        {
            var root = new Grid();
            root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(245) });
            root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star), MinWidth = 410 });
            root.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(335) });
            var libraryTabs = new TabControl { Margin = new Thickness(0, 0, 12, 0) };
            var enginesPanel = new WrapPanel();
            foreach (var o in engines)
            {
                var description = J.A(o);
                string id = J.S(description[0]), name = J.S(description[1]);
                var b = Ui.Button(name, () => { if (Layers.Count >= 32) { Notify("Máximo 32 capas", true); return; } Edit(() => { var l = NewLayer(id); l["name"] = name; Layers.Add(l); layerIndex = Layers.Count - 1; }); RefreshLayers(); });
                b.Width = 96;
                b.Height = 48;
                b.Padding = new Thickness(5);
                b.Content = new TextBlock { Text = name, FontSize = 12, TextWrapping = TextWrapping.Wrap, TextAlignment = TextAlignment.Center };
                b.ToolTip = "Añadir capa · " + name;
                enginesPanel.Children.Add(b);
            }
            libraryTabs.Items.Add(new TabItem { Header = "Efectos", Content = new ScrollViewer { Content = enginesPanel, VerticalScrollBarVisibility = ScrollBarVisibility.Auto } });
            var library = new DockPanel();
            var find = new StackPanel();
            var query = Ui.Field(search);
            query.ToolTip = "Buscar escena";
            query.TextChanged += (s, e) => { search = query.Text; FilterLibrary(); };
            find.Children.Add(query);
            var categories = Ui.Combo(new[] { "Todas" }.Concat(catalog.Select(o => J.S(J.D(o)["category"])).Distinct()), category);
            categories.SelectionChanged += (s, e) => { category = J.S(categories.SelectedItem); FilterLibrary(); };
            find.Children.Add(categories);
            DockPanel.SetDock(find, Dock.Top);
            library.Children.Add(find);
            var apply = Ui.Button("Usar escena seleccionada", () => { var item = libraryList.SelectedItem as ListBoxItem; if (item != null) ApplyComposition(J.D(item.Tag)); });
            DockPanel.SetDock(apply, Dock.Bottom);
            library.Children.Add(apply);
            libraryList = new ListBox();
            VirtualizingStackPanel.SetIsVirtualizing(libraryList, true);
            library.Children.Add(libraryList);
            FilterLibrary();
            libraryTabs.Items.Add(new TabItem { Header = "Escenas", Content = library });
            root.Children.Add(libraryTabs);
            var center = new DockPanel { Margin = new Thickness(8, 0, 18, 0) };
            Grid.SetColumn(center, 1);
            root.Children.Add(center);
            var heading = new StackPanel();
            sceneTitle = Ui.UserText(J.S(Scene["name"]), 20);
            heading.Children.Add(sceneTitle);
            heading.Children.Add(Ui.Text("VISTA PREVIA · 60 FPS", 11, "#B1B7C0"));
            liveCheck = new CheckBox { Content = "Ver cambios en el teclado · sin guardar", IsChecked = livePreviewEnabled, ToolTip = "Envía temporalmente la escena y animación que editas. Al desactivar, minimizar o cerrar vuelve la configuración guardada." };
            liveCheck.Click += async (s, e) => await SetLivePreview(liveCheck.IsChecked == true);
            heading.Children.Add(liveCheck);
            DockPanel.SetDock(heading, Dock.Top);
            center.Children.Add(heading);
            var tools = new StackPanel { Margin = new Thickness(0, 12, 0, 0) };
            tools.Children.Add(PreviewControls());
            tools.Children.Add(Ui.Button("Acciones al pulsar / soltar...", OpenActionManager));
            selectionText = Ui.Text(keyboard.Selected.Count + " teclas seleccionadas", 13);
            tools.Children.Add(selectionText);
            tools.Children.Add(Ui.Row(Ui.Button("Todas", () => keyboard.SelectAll()), Ui.Button("Ninguna", () => { keyboard.Selected.Clear(); keyboard.Changed(); }), Ui.Button("Elegir por nombre…", ChooseKeys)));
            var groups = Ui.Combo(new[] { "Cargar grupo…" }.Concat(J.D(config["groups"]).Keys));
            groups.SelectionChanged += (s, e) => { if (groups.SelectedIndex > 0) { keyboard.Selected.Clear(); foreach (var k in J.A(J.D(config["groups"])[J.S(groups.SelectedItem)])) keyboard.Selected.Add((int)J.N(k)); keyboard.Changed(); } };
            tools.Children.Add(Ui.Row(groups, Ui.Button("Guardar grupo", SaveGroup)));
            tools.Children.Add(Ui.Row(Ui.Button("Configurar selección…", OpenZoneEditor), Ui.Button("Mantener apagadas", () => { if (keyboard.Selected.Count == 0) return; Edit(() => Scene["blackout"] = J.A(Scene["blackout"]).Select(J.N).Select(v => (int)v).Union(keyboard.Selected).Select(v => (object)v).ToList()); }), Ui.Button("Liberar apagadas", () => { Edit(() => Scene["blackout"] = J.A(Scene["blackout"]).Where(v => !keyboard.Selected.Contains((int)J.N(v))).ToList()); })));
            tools.Children.Add(Ui.Text("Clic · Ctrl para alternar · arrastra un rectángulo. En el inspector puedes aplicar la capa a la selección.", 12, "#B1B7C0"));
            tools.Children.Add(Ui.Text("Los colores de la vista previa muestran la escena antes del límite de brillo del dispositivo.", 12, "#B1B7C0"));
            DockPanel.SetDock(tools, Dock.Bottom);
            center.Children.Add(tools);
            keyboard.VerticalAlignment = VerticalAlignment.Center;
            keyboard.Height = Double.NaN;
            keyboard.MaxHeight = 430;
            center.Children.Add(keyboard);
            var right = new Grid();
            right.RowDefinitions.Add(new RowDefinition { Height = new GridLength(235) });
            right.RowDefinitions.Add(new RowDefinition());
            Grid.SetColumn(right, 2);
            root.Children.Add(right);
            var layers = new DockPanel();
            var lh = new StackPanel();
            lh.Children.Add(Ui.Text("Capas · de abajo hacia arriba", 15));
            lh.Children.Add(Ui.Row(Ui.Button("Duplicar", () => { if (Layers.Count > 0 && Layers.Count < 32) { Edit(() => { Layers.Insert(layerIndex + 1, J.Clone(Layers[layerIndex])); layerIndex++; }); RefreshLayers(); } }), Ui.Button("↑", () => MoveLayer(-1)), Ui.Button("↓", () => MoveLayer(1)), Ui.Button("Quitar", () => { if (Layers.Count > 0) { Edit(() => { Layers.RemoveAt(layerIndex); layerIndex = Math.Max(0, layerIndex - 1); }); RefreshLayers(); } })));
            DockPanel.SetDock(lh, Dock.Top);
            layers.Children.Add(lh);
            var clip = Ui.Row(Ui.Button("Copiar", () => { if (Layers.Count > 0) layerClipboard = J.Clone(Layers[layerIndex]); }), Ui.Button("Pegar", () => { if (layerClipboard != null && Layers.Count < 32) { Edit(() => { Layers.Add(J.Clone(layerClipboard)); layerIndex = Layers.Count - 1; }); RefreshLayers(); } }));
            DockPanel.SetDock(clip, Dock.Bottom);
            layers.Children.Add(clip);
            layerList = new ListBox();
            layerList.SelectionChanged += (s, e) => { if (!refreshingLayers && e.Source == layerList && layerList.SelectedIndex >= 0) { layerIndex = layerList.SelectedIndex; BuildInspector(); } };
            layers.Children.Add(layerList);
            right.Children.Add(layers);
            inspectorTabs = new TabControl { Margin = new Thickness(0, 10, 0, 0) };
            inspectorTabs.SelectionChanged += (s, e) => { if (e.Source == inspectorTabs && inspectorTabs.SelectedIndex >= 0) inspectorTabIndex = inspectorTabs.SelectedIndex; };
            Grid.SetRow(inspectorTabs, 1);
            right.Children.Add(inspectorTabs);
            RefreshLayers();
            return root;
        }
    }
}
