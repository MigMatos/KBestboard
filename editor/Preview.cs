using System;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
namespace K500
{
    public partial class StudioWindow
    {
        string previewStage = "idle", previewOtherId;
        bool previewPlaying = true, updatingTimeline;
        double previewProgress, idleTime;
        Slider timeline;
        TextBlock audioMeter;
        void StepPreview(double dt)
        {
            if (previewPlaying)
            {
                idleTime = (idleTime + Math.Min(dt, .2)) % 86400;
                if (previewStage != "idle")
                {
                    var spec = J.D(Profile[previewStage]);
                    double duration = !J.B(spec["enabled"]) || J.S(spec["effect"]) == "none" ? 0 : J.N(spec["duration_ms"]) / 1000;
                    previewProgress = duration <= 0 ? 1 : Math.Min(1, previewProgress + dt / duration);
                    if (previewProgress >= 1)
                        previewPlaying = false;
                }
            }
            if (timeline != null)
            {
                updatingTimeline = true;
                timeline.Value = previewStage == "idle" ? (idleTime % 10) * 10 : previewProgress * 100;
                updatingTimeline = false;
            }
        }
        object PreviewRequest()
        {
            return J.Obj("stage", previewStage, "progress", previewProgress, "time", idleTime, "other_profile", previewOtherId, "spec", J.Clone(Profile[previewStage == "exit" ? "exit" : "entry"]));
        }
        UIElement PreviewControls()
        {
            var p = new StackPanel();
            p.Children.Add(Ui.Text("PREVISUALIZAR", 11, "#AEB8C6"));
            var stage = Ui.Combo(new[] { "Entrada", "Idle · tiempo real", "Salida" }, previewStage == "entry" ? "Entrada" : previewStage == "exit" ? "Salida" : "Idle · tiempo real");
            stage.SelectionChanged += (s, e) => { previewStage = stage.SelectedIndex == 0 ? "entry" : stage.SelectedIndex == 2 ? "exit" : "idle"; previewProgress = 0; idleTime = 0; previewPlaying = true; BuildInspector(); };
            var play = Ui.Button("Reproducir / pausar", () => { if (previewProgress >= 1) previewProgress = 0; previewPlaying = !previewPlaying; });
            p.Children.Add(Ui.Row(stage, play));
            var toggles = new StackPanel { Orientation = Orientation.Horizontal };
            foreach (string field in new[] { "entry", "exit" }) {
                var spec = J.D(Profile[field]);
                var toggle = new CheckBox { Content = field == "entry" ? "Habilitar entrada" : "Habilitar salida", IsChecked = J.B(spec["enabled"]) && J.S(spec["effect"]) != "none" };
                toggle.Click += (s,e) => { Edit(() => { spec["enabled"] = toggle.IsChecked == true; if (toggle.IsChecked == true && J.S(spec["effect"]) == "none") spec["effect"] = "fade"; }); previewStage = field; previewProgress = 0; previewPlaying = true; stage.SelectedIndex = field == "entry" ? 0 : 2; BuildInspector(); };
                toggles.Children.Add(toggle);
            }
            p.Children.Add(toggles);
            timeline = new Slider { Minimum = 0, Maximum = 100, Margin = new Thickness(0, 0, 0, 12), ToolTip = "Arrastra para recorrer la entrada/salida; idle recorre diez segundos" };
            timeline.ValueChanged += (s, e) => { if (!updatingTimeline) { previewPlaying = false; previewProgress = timeline.Value / 100; if (previewStage == "idle") idleTime = previewProgress * 10; } };
            p.Children.Add(timeline);
            var other = new ComboBox { MinHeight = 32, Margin = new Thickness(0, 0, 0, 8) };
            var black = new ComboBoxItem { Content = "Otro extremo: todo apagado", Tag = null };
            other.Items.Add(black);
            other.SelectedItem = black;
            foreach (var item in Profiles)
            {
                var profile = J.D(item);
                var option = new ComboBoxItem { Content = "Otro extremo: " + J.S(profile["name"]), Tag = profile["id"] };
                other.Items.Add(option);
                if (J.S(profile["id"]) == previewOtherId)
                    other.SelectedItem = option;
            }
            other.SelectionChanged += (s, e) => { var item = other.SelectedItem as ComboBoxItem; previewOtherId = item == null || item.Tag == null ? null : J.S(item.Tag); previewProgress = 0; };
            p.Children.Add(other);
            return p;
        }
    }
}
