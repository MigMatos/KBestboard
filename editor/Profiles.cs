using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using Microsoft.Win32;
namespace K500
{
    public partial class StudioWindow
    {
        int profilePageIndex;
        UIElement BuildProfiles()
        {
            if (ExternalGroup != null) return BuildExternalProfileOptions();
            var root = new DockPanel { Margin = new Thickness(0, 8, 0, 0) };
            var intro = new StackPanel();
            intro.Children.Add(Ui.Text("Un perfil, una configuración completa", 23));
            intro.Children.Add(Ui.Text("1. Elige el perfil que quieres editar.  2. Asócialo a una aplicación o actívalo manualmente.  3. Añade entrada y salida si quieres animar el cambio.", 13, "#ADBFD2"));
            DockPanel.SetDock(intro, Dock.Top);
            root.Children.Add(intro);
            var grid = new Grid();
            grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(255) });
            grid.ColumnDefinitions.Add(new ColumnDefinition());
            root.Children.Add(grid);
            var left = new DockPanel { Margin = new Thickness(0, 8, 22, 0) };
            var add = Ui.Button("+ Crear perfil", NewProfile);
            DockPanel.SetDock(add, Dock.Bottom);
            left.Children.Add(add);
            var list = new ListBox();
            foreach (var o in Profiles)
            {
                var profile = J.D(o);
                var p = new StackPanel();
                p.Children.Add(Ui.UserText(J.S(profile["name"]), 14));
                p.Children.Add(Ui.Text(J.S(profile["id"]) == "general" ? "Respaldo global" : J.A(profile["rules"]).Count + " aplicaciones asociadas", 12, "#ADB5BF"));
                list.Items.Add(p);
            }
            list.SelectedIndex = profileIndex;
            list.SelectionChanged += (s, e) => { if (!building && list.SelectedIndex >= 0) { externalGroupId = null; profileIndex = list.SelectedIndex; layerIndex = 0; BuildUI(); } };
            left.Children.Add(list);
            grid.Children.Add(left);
            var pages = new TabControl();
            Grid.SetColumn(pages, 1);
            grid.Children.Add(pages);
            Func<UIElement, UIElement> scroll = content => new ScrollViewer { Content = content, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
            var usage = new StackPanel { Margin = new Thickness(0, 14, 12, 0) };
            usage.Children.Add(Ui.Text("Editando: " + J.S(Profile["name"]), 19));
            string manual = J.S(config["manual_profile"]);
            usage.Children.Add(Ui.Text(manual == "" ? "Modo actual: automático. Las aplicaciones deciden el perfil del teclado." : "Modo actual: perfil fijado. Las reglas de aplicaciones están temporalmente en pausa.", 13, "#89C6AA"));
            usage.Children.Add(Ui.Row(Ui.Button("Activar este perfil y guardar", () => { Edit(() => config["manual_profile"] = Profile["id"]); Save(); BuildUI(); }), Ui.Button("Volver al modo automático", () => { Edit(() => config["manual_profile"] = null); Save(); BuildUI(); })));
            usage.Children.Add(Ui.Text("Seleccionar un perfil en la lista sólo cambia lo que editas. «Activar» cambia el teclado; la casilla de prueba en vivo permite editarlo sin guardar.", 12, "#ADB5BF"));
            usage.Children.Add(Ui.Text("Usarlo automáticamente con una aplicación", 18));
            if (profileIndex == 0)
                usage.Children.Add(Ui.Text("General se usa cuando ninguna aplicación coincide. Crea otro perfil para asociarlo a un programa.", 13));
            else
            {
                var rules = J.A(Profile["rules"]);
                foreach (var item in rules.ToList())
                {
                    var rule = J.D(item);
                    var card = new StackPanel();
                    card.Children.Add(Ui.UserText(System.IO.Path.GetFileName(J.S(rule["executable"])), 16));
                    card.Children.Add(Ui.UserText(J.S(rule["executable"]), 12, "#ADB5BF"));
                    Check(card, "Usar esta asociación", rule, "enabled");
                    var details = new StackPanel();
                    details.Children.Add(Ui.Text("Texto opcional en el título de la ventana", 12));
                    var title = Ui.Field(J.S(rule["title_contains"]));
                    title.LostKeyboardFocus += (s, e) => { if (building) return; if (title.Text != J.S(rule["title_contains"])) Edit(() => rule["title_contains"] = title.Text); };
                    details.Children.Add(title);
                    var path = Ui.Field(J.S(rule["executable"]));
                    path.LostKeyboardFocus += (s, e) => { if (building) return; if (path.Text != J.S(rule["executable"])) Edit(() => rule["executable"] = path.Text); };
                    details.Children.Add(Ui.Text("Ruta exacta del ejecutable", 12));
                    details.Children.Add(path);
                    card.Children.Add(new Expander { Header = "Opciones de coincidencia", Content = details });
                    card.Children.Add(Ui.Button("Quitar aplicación", () => { Edit(() => rules.Remove(item)); BuildUI(); }));
                    usage.Children.Add(Ui.Card(card));
                }
                usage.Children.Add(Ui.Button("+ Elegir aplicación (.exe)…", () => { var d = new OpenFileDialog { Filter = "Aplicación (*.exe)|*.exe" }; if (d.ShowDialog(this) == true) { Edit(() => rules.Add(J.Obj("executable", d.FileName, "title_contains", "", "enabled", true))); BuildUI(); } }));
                usage.Children.Add(Ui.Text("Al activar esa aplicación, el teclado cambia a este perfil tras 250 ms. Si coinciden varios, se usa el de mayor prioridad.", 12, "#ADB5BF"));
            }
            pages.Items.Add(new TabItem { Header = "Cuándo se usa", Content = scroll(usage) });
            pages.Items.Add(new TabItem { Header = "Configuraci\u00f3n", Content = scroll(ProfileConfiguration()) });
            pages.Items.Add(new TabItem { Header = "Plugins", Content = scroll(PluginConfiguration()) });
            usage.Children.Add(Ui.Button("Editar entrada / salida en Iluminaci\u00f3n", () => { tabs.SelectedIndex = 0; previewStage = "entry"; BuildUI(); }));
            var manage = new StackPanel { Margin = new Thickness(0, 14, 12, 0) };
            manage.Children.Add(Ui.Text("Nombre y organización", 18));
            var name = Ui.Field(J.S(Profile["name"]));
            name.LostKeyboardFocus += (s, e) => { if (building) return; if (!String.IsNullOrWhiteSpace(name.Text) && name.Text != J.S(Profile["name"])) { Edit(() => Profile["name"] = name.Text); BuildUI(); } };
            manage.Children.Add(name);
            manage.Children.Add(Ui.Row(Ui.Button("Duplicar", () => { Edit(() => { var p = J.D(J.Clone(Profile)); p["id"] = Guid.NewGuid().ToString("N"); p["name"] = J.S(p["name"]) + " · copia"; Profiles.Add(p); profileIndex = Profiles.Count - 1; }); BuildUI(); }), Ui.Button("Subir prioridad", () => MoveProfile(-1)), Ui.Button("Bajar prioridad", () => MoveProfile(1))));
            manage.Children.Add(Ui.Text("El primer perfil que coincida con una aplicación tiene prioridad. General queda siempre como respaldo.", 12, "#ADB5BF"));
            manage.Children.Add(Ui.Button("Eliminar perfil…", () =>
            {
                if (profileIndex == 0)
                {
                    Notify("General no se puede eliminar", true);
                    return;
                }
                if (MessageBox.Show(this, "¿Eliminar este perfil? Puedes deshacer antes de guardar.", "Eliminar perfil", MessageBoxButton.YesNo) != MessageBoxResult.Yes)
                    return;
                Edit(() => { if (J.S(config["manual_profile"]) == J.S(Profile["id"])) config["manual_profile"] = null; var off = J.D(Settings["display_off"]); if (J.S(off["mode"]) == "profile" && J.S(off["profile_id"]) == J.S(Profile["id"])) Settings["display_off"] = J.Obj("mode", "off"); Profiles.RemoveAt(profileIndex); profileIndex = 0; });
                BuildUI();
            }));
            manage.Children.Add(Ui.Row(Ui.Button("Exportar configuración…", Export), Ui.Button("Importar configuración…", Import), Ui.Button("Recargar guardado", async () => { if (dirty && MessageBox.Show(this, "¿Descartar los cambios sin guardar?", "Recargar", MessageBoxButton.YesNo) != MessageBoxResult.Yes) return; try { await ReloadSaved(); } catch (Exception e) { Notify(e.Message, true); } })));
            pages.Items.Add(new TabItem { Header = "Organizar", Content = scroll(manage) });
            pages.SelectedIndex = Math.Max(0, Math.Min(profilePageIndex, pages.Items.Count - 1));
            pages.SelectionChanged += (s, e) => { if (e.Source == pages && pages.SelectedIndex >= 0) profilePageIndex = pages.SelectedIndex; };
            return root;
        }
        async System.Threading.Tasks.Task ReloadSaved()
        {
            var h = J.D(await Bridge.Call(J.Obj("op", "hello")));
            string selected = J.S(Profile["id"]);
            config = J.D(h["config"]);
            revision = (long)J.N(h["revision"]);
            layout = J.D(h["layout"]);
            availableLayouts = J.A(h["layouts"]);
            profileIndex = Math.Max(0, Profiles.FindIndex(o => J.S(J.D(o)["id"]) == selected));
            savedSnapshot = J.Json(config);
            dirty = false;
            undo.Clear();
            redo.Clear();
            BuildUI();
        }
        void MoveProfile(int direction)
        {
            int target = profileIndex + direction;
            if (profileIndex == 0 || target < 1 || target >= Profiles.Count)
                return;
            Edit(() => { var p = Profiles[profileIndex]; Profiles.RemoveAt(profileIndex); Profiles.Insert(target, p); profileIndex = target; });
            BuildUI();
        }
    }
}
