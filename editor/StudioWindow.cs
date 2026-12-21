using System;
using System.Collections.Generic;
using System.Linq;
using System.IO;
using System.Diagnostics;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Markup;
using System.Windows.Threading;
using Microsoft.Win32;

namespace K500
{
    public partial class StudioWindow : Window
    {
        Dictionary<string, object> config, layout; List<object> catalog, scripts, engines, availableLayouts; long revision;
        int profileIndex, layerIndex; bool dirty, building, polling; string search = "", category = "Todas";
        readonly Stack<string> undo = new Stack<string>(), redo = new Stack<string>();
        KeyboardView keyboard; TabControl tabs; StackPanel inspector; ListBox libraryList, layerList;
        TextBlock message, activeStatus, metricsText, selectionText, sceneTitle; Button saveButton, connectButton;
        readonly Stopwatch previewClock = Stopwatch.StartNew();
        double lastPreviewTick, nextPreviewTick;
        bool connected;
        string savedSnapshot;
        double ipcMs; long previewCalls;
        async void RenderTick(object sender, EventArgs e)
        {
            double now = previewClock.Elapsed.TotalSeconds;
            if (now - nextPreviewTick > .1)
                nextPreviewTick = now;
            if (now + .002 < nextPreviewTick)
                return;
            nextPreviewTick += 1.0 / 60;
            StepPreview(now - lastPreviewTick);
            lastPreviewTick = now;
            await Poll();
        }
        public StudioWindow()
        {
            Title = "KBestboard 1.2";
            Width = 1480;
            Height = 950;
            MinWidth = 1080;
            MinHeight = 740;
            WindowStartupLocation = WindowStartupLocation.CenterScreen;
            Background = Ui.Brush("#0D1320");
            Foreground = Ui.Brush("#DCE2EF");
            FontFamily = new FontFamily("Segoe UI");
            FontSize = 13;
            using (var stream = System.Reflection.Assembly.GetExecutingAssembly().GetManifestResourceStream("Theme.xaml"))
            {
                Resources.MergedDictionaries.Add((ResourceDictionary)XamlReader.Load(stream));
            }
            Content = Ui.Card(Ui.Text("Preparando tu estudio…", 24));
            Loaded += async (s, e) => await Initialize();
            PreviewKeyDown += (s, e) => { if (Keyboard.Modifiers == (ModifierKeys.Control | ModifierKeys.Shift) && e.Key == Key.D) { DevConsole.Show(this); e.Handled = true; return; } if ((Keyboard.Modifiers & ModifierKeys.Control) != 0) { if (e.Key == Key.S) { Save(); e.Handled = true; } else if (e.Key == Key.Z && !(Keyboard.FocusedElement is TextBox)) { Undo(); e.Handled = true; } else if (e.Key == Key.Y && !(Keyboard.FocusedElement is TextBox)) { Redo(); e.Handled = true; } } };
            Closing += EditorClosing;
        }
        async Task Initialize()
        {
            try
            {
                object hello = null;
                try
                {
                    hello = await Bridge.Call(J.Obj("op", "hello"));
                }
                catch (HostLocationException) { throw; }
                catch { }
                if (hello == null)
                {
                    var exe = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "kbestboard-host.exe");
                    if (!File.Exists(exe))
                        throw new FileNotFoundException("No se encuentra kbestboard-host.exe junto al editor.");
                    Process.Start(new ProcessStartInfo(exe, "--background") { UseShellExecute = false, CreateNoWindow = true, WindowStyle = ProcessWindowStyle.Hidden });
                    for (int i = 0; i < 20 && hello == null; i++)
                    {
                        await Task.Delay(250);
                        try
                        {
                            hello = await Bridge.Call(J.Obj("op", "hello"));
                        }
                        catch (HostLocationException) { throw; }
                        catch { if (i == 19) throw; }
                    }
                }
                var h = J.D(hello);
                if (!h.ContainsKey("features") || !J.B(J.D(h["features"])["live_preview"]))
                    throw new InvalidOperationException("El motor abierto es de una versión anterior. Sal de él desde su bandeja y vuelve a abrir KBestboard 1.2.");
                config = J.D(h["config"]);
                I18n.SetLanguage(J.S(Settings["language"]));
                savedSnapshot = J.Json(config);
                layout = J.D(h["layout"]);
                availableLayouts = J.A(h["layouts"]);
                catalog = J.A(h["catalog"]);
                scripts = J.A(h["scripts"]);
                engines = J.A(h["engines"]);
                revision = (long)J.N(h["revision"]);
                AddScriptCatalog();
                BuildUI();
                if (!Environment.GetCommandLineArgs().Any(a => a == "--smoke-test" || a == "--visual-test")) await FirstRunChoice();
                CompositionTarget.Rendering += RenderTick;
                Closed += (s, e) => CompositionTarget.Rendering -= RenderTick;
                if (Environment.GetCommandLineArgs().Contains("--smoke-test") || Environment.GetCommandLineArgs().Contains("--visual-test"))
                {
                    await Task.Delay(1000);
                    await SmokeTest();
                }
            }
            catch (Exception e)
            {
                var p = new StackPanel { Margin = new Thickness(40) };
                p.Children.Add(Ui.Text("No se pudo abrir el estudio", 26));
                p.Children.Add(Ui.Text(e.Message));
                var location = e as HostLocationException;
                if (location != null)
                {
                    p.Children.Add(Ui.UserText(location.EditorPath));
                    p.Children.Add(Ui.Button("Abrir editor del motor activo", () =>
                    {
                        try
                        {
                            Program.PendingEditor = location.EditorPath;
                            Close();
                        }
                        catch (Exception openError) { MessageBox.Show(this, openError.Message, "KBestboard"); }
                    }));
                }
                p.Children.Add(Ui.Button("Reintentar", async () => await Initialize()));
                Content = p;
            }
        }
        void AddScriptCatalog()
        {
            catalog.RemoveAll(o => J.S(J.D(o)["category"]) == "Tus efectos");
            foreach (var o in scripts)
            {
                var m = J.D(o);
                var layer = NewLayer("script:" + J.S(m["id"]));
                layer["name"] = m["name"];
                catalog.Add(J.Obj("id", "script:" + J.S(m["id"]), "category", "Tus efectos", "scene", J.Obj("blackout", new List<object>(), "name", m["name"], "layers", new List<object> { layer })));
            }
        }
        List<object> Profiles
        {
            get
            {
                return J.A(config["profiles"]);
            }
        }
        Dictionary<string, object> Profile
        {
            get
            {
                var group = ExternalGroup;
                if (group != null && J.A(group["profiles"]).Count > 0) return J.D(J.A(group["profiles"])[Math.Min(externalProfileIndex, J.A(group["profiles"]).Count - 1)]);
                externalGroupId = null;
                return J.D(Profiles[Math.Max(0, Math.Min(profileIndex, Profiles.Count - 1))]);
            }
        }
        Dictionary<string, object> Scene
        {
            get
            {
                return J.D(Profile["scene"]);
            }
        }
        List<object> Layers
        {
            get
            {
                return J.A(Scene["layers"]);
            }
        }
        Dictionary<string, object> Settings
        {
            get
            {
                return J.D(config["settings"]);
            }
        }
        void Snapshot()
        {
            if (building)
                return;
            undo.Push(J.Json(config));
            if (undo.Count > 64)
            {
                var keep = undo.Take(64).Reverse().ToArray();
                undo.Clear();
                foreach (var s in keep)
                    undo.Push(s);
            }
            redo.Clear();
        }
        void Changed()
        {
            dirty = savedSnapshot == null || J.Json(config) != savedSnapshot;
            UpdateDraftNotice();
            if (saveButton != null)
                saveButton.Content = I18n.T("Guardar y aplicar •");
        }
        void Edit(Action action)
        {
            Snapshot();
            action();
            Changed();
        }
        void Undo()
        {
            if (undo.Count == 0)
                return;
            redo.Push(J.Json(config));
            config = J.D(J.Parse(undo.Pop()));
            dirty = savedSnapshot == null || J.Json(config) != savedSnapshot;
            BuildUI();
            Notify("Cambio deshecho");
        }
        void Redo()
        {
            if (redo.Count == 0)
                return;
            undo.Push(J.Json(config));
            config = J.D(J.Parse(redo.Pop()));
            dirty = savedSnapshot == null || J.Json(config) != savedSnapshot;
            BuildUI();
            Notify("Cambio rehecho");
        }
        async void Save()
        {
            await SaveChanges();
        }
        async Task<bool> SaveChanges()
        {
            if (config == null || saving)
                return false;
            saving = true;
            string submitted = J.Json(config);
            saveButton.IsEnabled = false;
            try
            {
                var result = J.D(await Bridge.Call(J.Obj("op", "save", "config", J.Parse(submitted), "revision", revision)));
                revision = (long)J.N(result["revision"]);
                if (result.ContainsKey("external_groups")) {
                    var stored = J.D(J.Parse(submitted)); stored["external_groups"] = J.Clone(result["external_groups"]);
                    foreach (var group in J.A(config["external_groups"]).Select(J.D)) {
                        var canonical = J.A(result["external_groups"]).Select(J.D).FirstOrDefault(g => J.S(g["id"]) == J.S(group["id"]));
                        if (canonical != null) group["revision"] = canonical["revision"];
                    }
                    submitted = J.Json(stored);
                }
                savedSnapshot = submitted;
                dirty = J.Json(config) != submitted;
                saveButton.Content = I18n.T(dirty ? "Guardar y aplicar •" : "Guardar y aplicar");
                UpdateDraftNotice();
                Notify(dirty ? "Guardado. Hay cambios posteriores pendientes." : "Guardado. El motor usará estos perfiles al cerrar el editor.");
            }
            catch (Exception e) { Notify(e.Message, true); return false; }
            finally { saving = false; saveButton.IsEnabled = true; }
            return !dirty;
        }
        void Notify(string text, bool error = false)
        {
            if (message != null)
            {
                message.Text = I18n.T(text);
                message.Foreground = Ui.Brush(error ? "#FFB4AB" : "#A9B9CF");
            }
        }
        async Task Poll()
        {
            if (polling || liveEnding || closingEditor || config == null || WindowState == WindowState.Minimized)
                return;
            polling = true;
            try
            {
                var request = J.Obj("op", "status", "preview_fps", 60);
                if (tabs.SelectedIndex == 0 || livePreviewEnabled)
                {
                    request["preview_scene"] = J.Clone(EditingScene);
                    request["preview_animation"] = PreviewRequest();
                    request["preview_settings"] = J.Clone(Profile["settings"]);
                    request["preview_plugins"] = J.Clone(Profile["plugins"]);
                    request["preview_actions"] = J.Clone(Profile["actions"]);
                    request["preview_profile_id"] = Profile["id"];
                }
                if (livePreviewEnabled)
                {
                    request["live_preview"] = true;
                    request["editor_id"] = editorId;
                    request["unsaved"] = dirty || zonePreviewScene != null;
                }
                var sent = Stopwatch.StartNew();
                var s = J.D(await Bridge.Call(request));
                ipcMs += sent.Elapsed.TotalMilliseconds;
                previewCalls++;
                var frame = J.D(s["frame"]);
                keyboard.Colors = J.A(frame["colors"]);
                keyboard.InvalidateVisual();
                if (zoneKeyboard != null)
                {
                    zoneKeyboard.Colors = keyboard.Colors;
                    zoneKeyboard.InvalidateVisual();
                }
                UpdateDraftNotice();
                var lighting = J.D(s["lighting"]);
                connected = J.B(lighting["connected"]) || (lighting.ContainsKey("phase") && (J.S(lighting["phase"]) == "recovering" || J.S(lighting["phase"]) == "blocked"));
                connectButton.Content = I18n.T(connected ? "Desconectar RGB" : "Conectar RGB");
                activeStatus.Text = J.S(s["rule"]) + " · " + (connected ? "RGB" : "Preview");
                if (s.ContainsKey("paused") && J.B(s["paused"]))
                    activeStatus.Text += " · " + I18n.T("Iluminación en pausa · Revisa Ajustes");
                if (lighting.ContainsKey("phase")) {
                    string phase = J.S(lighting["phase"]);
                    if (phase == "recovering" || phase == "blocked" || phase == "faulted")
                        activeStatus.Text += " · " + I18n.T(phase == "recovering" ? "Recuperando RGB" : phase == "blocked" ? "USB bloqueado; reconexión detenida" : "Error RGB; vuelve a conectar");
                }
                if (audioMeter != null)
                    audioMeter.Text = I18n.T("Nivel capturado") + ": " + (J.N(s["audio_level"]) * 100).ToString("0.0") + " %";
                await SynchronizeRemote((long)J.N(s["revision"]));
                var m = J.D(s["metrics"]);
                metricsText.Text = String.Format(System.Globalization.CultureInfo.InvariantCulture, I18n.T("Motor  {0:0.0} MB  ·  {1:0.00}% CPU  ·  {2} fps"), J.N(m["working_set_mb"]), J.N(m["cpu_percent"]), J.N(m["effective_fps"])) + String.Format(System.Globalization.CultureInfo.InvariantCulture, I18n.T(" · vista {0:0} fps · USB {1:0.0} Hz"), keyboard.RenderFps, J.N(lighting["actual_hz"]));
                var errors = J.A(frame["errors"]);
                if (errors.Count > 0)
                    Notify(J.S(errors[0]), true);
                if (captureStatus != null)
                    captureStatus.Text = I18n.T(J.S(s["audio"])) + "\n" + I18n.T(J.S(s["video"]));
                if (J.S(s["warning"]) != "")
                    Notify(J.S(s["warning"]), true);
            }
            catch (Exception e) { if (livePreviewEnabled && e.Message.Contains("Otra ventana")) { livePreviewEnabled = false; if (liveCheck != null) liveCheck.IsChecked = false; UpdateDraftNotice(); } Notify("Motor: " + e.Message, true); }
            finally { polling = false; }
        }
        void NewProfile()
        {
            string name = Ui.Prompt(this, "Nuevo perfil", "Nombre del perfil", "Mi aplicación");
            if (String.IsNullOrWhiteSpace(name))
                return;
            Edit(() => { var p = J.D(J.Clone(Profile)); p["id"] = Guid.NewGuid().ToString("N"); p["name"] = name; p["rules"] = new List<object>(); Profiles.Add(p); externalGroupId = null; profileIndex = Profiles.Count - 1; });
            BuildUI();
        }
        void Export()
        {
            var dialog = new SaveFileDialog { Filter = I18n.T("Configuration (*.json)|*.json"), FileName = "KBestboard-profiles.json" };
            if (dialog.ShowDialog(this) == true)
            {
                try
                {
                    File.WriteAllText(dialog.FileName, J.Json(config), new System.Text.UTF8Encoding(false));
                    Notify("Configuración exportada");
                }
                catch (Exception e) { Notify(e.Message, true); }
            }
        }
        async void Import()
        {
            var dialog = new OpenFileDialog { Filter = "Configuración K500 (*.json)|*.json" };
            if (dialog.ShowDialog(this) != true)
                return;
            try
            {
                var f = new FileInfo(dialog.FileName);
                if (f.Length > 8 * 1024 * 1024)
                    throw new Exception("Archivo demasiado grande");
                var candidate = J.D(J.Parse(File.ReadAllText(dialog.FileName)));
                var validated = J.D(await Bridge.Call(J.Obj("op", "validate_config", "config", candidate)));
                candidate = J.D(validated["config"]);
                if (MessageBox.Show(this, "La importación reemplazará los perfiles del editor. Puedes deshacer antes de guardar.", "Importar configuración", MessageBoxButton.OKCancel) != MessageBoxResult.OK)
                    return;
                Snapshot();
                config = candidate;
                profileIndex = 0;
                layerIndex = 0;
                Changed();
                BuildUI();
                Notify("Configuración validada e importada para revisión.");
            }
            catch (Exception e) { Notify("No se pudo importar: " + e.Message, true); }
        }
        static Dictionary<string, object> NewLayer(string engine)
        {
            return J.Obj("intensity_min", 0.0, "intensity_max", 1.0, "cycle_steps", new List<object>(), "name", engine, "engine", engine, "enabled", true, "opacity", 1.0, "blend", "normal", "speed", 0.65, "scale", 1.0, "angle", 0.0, "palette", new List<object> { new List<object> { 0.1, 0.8, 1.0 }, new List<object> { 0.55, 0.22, 1.0 }, new List<object> { 1.0, 0.12, 0.5 } }, "brightness", 1.0, "period_ms", 0, "exclude_mask", new List<object>(), "activity", "all", "audio_input_min", 0.0, "audio_input_max", 1.0, "color_mode", "palette", "audio_orientation", "horizontal", "audio_gain", 2.5, "audio_floor", 0.0, "clock_seconds", "off", "clock_24h", true, "clock_blink", true, "pixel_frames", new List<object>(), "mask", new List<object>(), "reverse", false, "seed", 1);
        }
    }
}
