using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;

namespace K500
{
    public partial class StudioWindow
    {
        string externalGroupId;
        int externalProfileIndex;
        Dictionary<string, object> ExternalGroup
        {
            get { return config == null || externalGroupId == null ? null : J.A(config["external_groups"]).Select(J.D).FirstOrDefault(g => J.S(g["id"]) == externalGroupId); }
        }
        sealed class EditingChoice
        {
            public string Label, Group;
            public int Index;
        }
        List<EditingChoice> EditingChoices()
        {
            var list = Profiles.Select((p, i) => new EditingChoice { Label = J.S(J.D(p)["name"]), Index = i }).ToList();
            foreach (var g in J.A(config["external_groups"]).Select(J.D))
                if (J.A(g["profiles"]).Count > 0) list.Add(new EditingChoice { Label = J.S(g["name"]), Group = J.S(g["id"]), Index = 0 });
            return list;
        }
        void ActivateEditingProfile()
        {
            Edit(() => { if (ExternalGroup == null) config["manual_profile"] = Profile["id"]; else ExternalGroup["active_profile"] = Profile["id"]; }); Save();
        }
        UIElement BuildExternalProfileOptions()
        {
            var p = new DockPanel { Margin = new Thickness(0, 12, 0, 0) };
            var top = new StackPanel(); top.Children.Add(Ui.UserText(J.S(ExternalGroup["name"]) + " / " + J.S(Profile["name"]), 22));
            top.Children.Add(Ui.Text("Subperfil de " + J.S(ExternalGroup["kind"]) + ". Se activa mientras su proceso y sesión están disponibles. Los cambios manuales generan una nueva revisión para la API.", 13));
            top.Children.Add(Ui.Row(Ui.Button("Volver a mis perfiles", () => { externalGroupId = null; BuildUI(); }), Ui.Button("Activar este subperfil", ActivateEditingProfile)));
            DockPanel.SetDock(top, Dock.Top); p.Children.Add(top);
            var pages = new TabControl();
            pages.Items.Add(new TabItem { Header = "Configuración", Content = new ScrollViewer { Content = ProfileConfiguration(), VerticalScrollBarVisibility = ScrollBarVisibility.Auto } });
            pages.Items.Add(new TabItem { Header = "Plugins", Content = new ScrollViewer { Content = PluginConfiguration(), VerticalScrollBarVisibility = ScrollBarVisibility.Auto } });
            var manage = new StackPanel(); var name = Ui.Field(J.S(Profile["name"])); var profile = Profile;
            name.LostKeyboardFocus += (s, e) => { if (!building && !String.IsNullOrWhiteSpace(name.Text) && name.Text != J.S(profile["name"])) Edit(() => profile["name"] = name.Text); }; manage.Children.Add(name);
            manage.Children.Add(Ui.Button("Eliminar subperfil", () => { var group = ExternalGroup; Edit(() => { if (J.S(group["active_profile"]) == J.S(Profile["id"])) group["active_profile"] = null; J.A(group["profiles"]).RemoveAt(externalProfileIndex); externalProfileIndex = 0; externalGroupId = null; }); BuildUI(); }));
            pages.Items.Add(new TabItem { Header = "Organizar", Content = manage }); p.Children.Add(pages); return p;
        }
        UIElement ExternalManager()
        {
            var p = new StackPanel { Margin = new Thickness(0, 14, 0, 0) };
            p.Children.Add(Ui.Text("Aplicaciones y plugins", 23));
            p.Children.Add(Ui.Text("Los subperfiles externos se guardan en grupos separados de tus perfiles. Los plugins necesitan permiso en cada perfil y una reserva de teclas autorizada.", 13));
            p.Children.Add(Ui.Button("Abrir consola de desarrollo (Ctrl+Shift+D)", () => DevConsole.Show(this)));
            var permissions = new StackPanel();
            p.Children.Add(Ui.Button("Revisar permisos y sesiones", async () => {
                try {
                    var result = J.D(await Bridge.Call(J.Obj("op", "api.permissions"))); permissions.Children.Clear();
                    foreach (var item in J.A(result["grants"])) {
                        var grant = J.D(item); string id = J.S(grant["id"]);
                        permissions.Children.Add(Ui.Text(id + " · " + (J.B(grant["denied"]) ? "Rechazado" : J.B(grant["session_only"]) ? "Esta sesión" : grant["expires"] == null ? "Permanente" : "Temporal"), 14));
                        permissions.Children.Add(Ui.Text(J.S(grant["executable"]), 12));
                        permissions.Children.Add(Ui.Button("Revocar " + id, async () => { try { await Bridge.Call(J.Obj("op", "api.revoke", "id", id)); permissions.Children.Clear(); Notify("Permiso revocado. Se detuvo el control de esa aplicación."); } catch (Exception e) { Notify(e.Message, true); } }));
                    }
                    if (J.A(result["grants"]).Count == 0) permissions.Children.Add(Ui.Text("Sin permisos concedidos."));
                } catch (Exception e) { Notify(e.Message, true); }
            })); p.Children.Add(permissions);
            foreach (var item in J.A(config["external_groups"]).ToList())
            {
                var group = J.D(item); var card = new StackPanel(); string gid = J.S(group["id"]);
                card.Children.Add(Ui.UserText(J.S(group["name"]), 19));
                card.Children.Add(Ui.Text(J.S(group["kind"]) + " · " + gid + " · revisión " + J.S(group["revision"]), 12, "#89C6AA"));
                card.Children.Add(Ui.Text(J.S(group["executable"]), 12));
                if (J.S(group["kind"]) == "plugin") card.Children.Add(Ui.Text(J.A(group["reserved_keys"]).Count + " teclas reservadas", 12));
                foreach (var sub in J.A(group["profiles"]).Select((o, i) => new { Value = J.D(o), Index = i }))
                {
                    int index = sub.Index;
                    card.Children.Add(Ui.Button((J.S(group["active_profile"]) == J.S(sub.Value["id"]) ? "● " : "") + J.S(sub.Value["name"]) + " · Editar", () => { Keyboard.ClearFocus(); externalGroupId = gid; externalProfileIndex = index; previewStage = "idle"; layerIndex = 0; tabs.SelectedIndex = 0; BuildUI(); }));
                }
                card.Children.Add(Ui.Button("+ Crear subperfil manual", () => {
                    if (J.A(group["profiles"]).Count >= 64) return;
                    var profile = J.D(J.Clone(Profiles[0])); profile["id"] = gid + "." + Guid.NewGuid().ToString("N"); profile["name"] = "Subperfil manual"; profile["rules"] = new List<object>(); profile["assignments"] = J.Obj(); profile["remaps"] = J.Obj();
                    Edit(() => J.A(group["profiles"]).Add(profile)); BuildUI();
                }));
                card.Children.Add(Ui.Button("Eliminar grupo y revocar acceso", async () => {
                    try { await Bridge.Call(J.Obj("op", "api.revoke", "id", gid)); Edit(() => { J.A(config["external_groups"]).Remove(item); if (externalGroupId == gid) externalGroupId = null; }); Save(); BuildUI(); } catch (Exception e) { Notify(e.Message, true); }
                })); p.Children.Add(Ui.Card(card));
            }
            if (J.A(config["external_groups"]).Count == 0) p.Children.Add(Ui.Text("Las aplicaciones aparecerán aquí después de que aceptes su solicitud de acceso."));
            return new ScrollViewer { Content = p, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
        }
    }
}
