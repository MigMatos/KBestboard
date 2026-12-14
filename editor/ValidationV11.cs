using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace K500
{
    public partial class StudioWindow
    {
        async Task ValidateV11Editor()
        {
            string original = J.Json(config); bool originalDirty = dirty; int originalProfile = profileIndex;
            try
            {
                if (I18n.Codes.Any(code => String.IsNullOrEmpty(code))) throw new Exception("Missing locale");
                var userName = Ui.UserText("Perfiles");
                I18n.Localize(userName);
                if (userName.Text != "Perfiles") throw new Exception("User names must not be translated");
                var grouped = J.D(J.Clone(Profile)); grouped["id"] = "fixture.group.child";
                var groups = J.A(config["external_groups"]); int groupCount = groups.Count;
                groups.Add(J.Obj("id", "fixture.group", "name", "Fixture group", "kind", "application", "profiles", new List<object> { grouped, J.Clone(grouped) }));
                var choices = EditingChoices();
                if (choices.Count(c => c.Group == "fixture.group") != 1) throw new Exception("Subprofiles leaked into main selector");
                groups.RemoveAt(groupCount);
                var a = J.D(J.Clone(Profile)); a["id"] = "ui-fixture-a";
                var b = J.D(J.Clone(Profile)); b["id"] = "ui-fixture-b";
                J.A(config["profiles"]).Add(a); J.A(config["profiles"]).Add(b);
                foreach (var p in new[] { a, b })
                {
                    J.D(p["entry"])["effect"] = "radial"; J.D(p["exit"])["effect"] = "square";
                    J.D(p["entry"])["duration_ms"] = 12345;
                    var settings = J.D(p["settings"]); settings["enabled"] = true; settings["capture"] = J.Clone(Settings["capture"]);
                }
                for (int i = 0; i < 16; i++)
                {
                    profileIndex = Profiles.Count - 1 - i % 2; layerIndex = 0;
                    previewStage = i % 3 == 0 ? "entry" : i % 3 == 1 ? "idle" : "exit";
                    BuildUI(); RefreshLayers(); UpdateLayout(); await Poll();
                }
                previewStage = "idle"; BuildUI(); inspectorTabs.SelectedIndex = 1;
                var speedPanel = new StackPanel(); var l = NewLayer("breathe"); l["period_ms"] = 2000;
                IntervalControls(speedPanel, l, f => f(), () => { });
                var slider = speedPanel.Children.OfType<Slider>().Last();
                slider.Value = 1.3; slider.Value = 2.7;
                if (J.N(l["period_ms"]) != 0 || Math.Abs(J.N(l["speed"]) - 2.7) > .001) throw new Exception("La velocidad libre quedó atascada");
                automationSmokeDialogs = true;
                l["cycle_steps"] = new List<object> { J.Obj("name", "Color", "cycles", 1, "layers", new List<object> { NewLayer("solid") }) };
                EditCycles(l);
                OpenActionManager();
                EditCaptureRegion(J.D(J.D(Profile["settings"])["capture"]), f => f());
                automationSmokeDialogs = false;
                previewStage = "entry"; BuildUI(); UpdateLayout(); CaptureWindow(this, SmokeImagePath("-transition-v11"));
                tabs.SelectedIndex = 1; profilePageIndex = 1; previewStage = "idle"; BuildUI(); UpdateLayout(); CaptureWindow(this, SmokeImagePath("-configuration-v11"));
                Settings["light_theme"] = true; BuildUI(); tabs.SelectedIndex = 0; UpdateLayout(); CaptureWindow(this, SmokeImagePath("-light-v11"));
                if (!Ui.LightTheme) throw new Exception("El tema claro no se aplicó");
                object merged;
                var baseline = J.Obj("profiles", new List<object> { J.Obj("id", "one", "name", "base") }, "external_groups", new List<object>());
                var local = J.D(J.Clone(baseline)); J.D(J.A(local["profiles"])[0])["name"] = "draft";
                var remote = J.D(J.Clone(baseline)); J.A(remote["external_groups"]).Add(J.Obj("id", "app", "name", "new"));
                if (!MergeRemoteValue(baseline, local, remote, out merged) || J.S(J.D(J.A(J.D(merged)["profiles"])[0])["name"]) != "draft" || J.A(J.D(merged)["external_groups"]).Count != 1) throw new Exception("La sincronización perdió el borrador");
            }
            finally
            {
                automationSmokeDialogs = false;
                config = J.D(J.Parse(original)); dirty = originalDirty; profileIndex = originalProfile; previewStage = "idle"; BuildUI(); tabs.SelectedIndex = 0;
            }
        }
    }
}
