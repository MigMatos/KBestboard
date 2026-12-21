using System;
using System.Linq;
using System.IO;
using System.Threading;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Threading.Tasks;
namespace K500
{
    static class Program
    {
        public static string PendingEditor;
        [System.Runtime.InteropServices.DllImport("user32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)] static extern IntPtr FindWindow(string className, string title);
        [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr window);
        [System.Runtime.InteropServices.DllImport("user32.dll")] static extern bool ShowWindow(IntPtr window, int command);
        [STAThread]
        public static void Main(string[] args)
        {
            try
            {
                int p = Array.IndexOf(args, "--pipe");
                if (p >= 0 && p + 1 < args.Length)
                    Bridge.PipeName = args[p + 1];
                int permission = Array.IndexOf(args, "--permission");
                if (permission >= 0 && permission + 1 < args.Length) { var consentApp = new Application(); consentApp.Run(new PermissionWindow(args[permission + 1])); return; }
                if (args.Contains("--dev")) { var devApp = new Application { ShutdownMode = ShutdownMode.OnLastWindowClose }; DevConsole.Show(null); devApp.Run(); return; }
                bool created;
                using (var instance = new Mutex(false, "Local\\K500Editor-" + Bridge.PipeName, out created))
                {
                    if (!created)
                    {
                        var existing = FindWindow(null, "KBestboard 1.2");
                        if (existing != IntPtr.Zero)
                        {
                            ShowWindow(existing, 9);
                            SetForegroundWindow(existing);
                        }
                        return;
                    }
                    var app = new Application();
                    app.DispatcherUnhandledException += (s, e) => { File.AppendAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "editor-error.log"), DateTime.Now + " " + e.Exception + Environment.NewLine); MessageBox.Show(e.Exception.Message, "KBestboard"); e.Handled = true; };
                    var window = new StudioWindow();
                    if (args.Contains("--smoke-test"))
                    {
                        window.WindowStartupLocation = WindowStartupLocation.Manual;
                        window.Left = -10000;
                        window.Top = -10000;
                        window.ShowActivated = false;
                    }
                    app.Run(window);
                }
                // Release the shared editor mutex before opening the active host's copy.
                if (PendingEditor != null)
                    System.Diagnostics.Process.Start(new System.Diagnostics.ProcessStartInfo(PendingEditor, "--pipe \"" + Bridge.PipeName + "\"") { UseShellExecute = false });
            }
            catch (Exception e) { File.WriteAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "editor-error.log"), e.ToString()); MessageBox.Show(e.Message, "KBestboard"); }
        }
    }
    public partial class StudioWindow
    {
        static void CaptureWindow(Window window, string path)
        {
            window.UpdateLayout();
            var bmp = new RenderTargetBitmap((int)window.ActualWidth, (int)window.ActualHeight, 96, 96, PixelFormats.Pbgra32);
            bmp.Render(window);
            var encoder = new PngBitmapEncoder();
            encoder.Frames.Add(BitmapFrame.Create(bmp));
            using (var file = File.Create(path))
                encoder.Save(file);
        }
        string SmokeImagePath(string suffix)
        {
            var args = Environment.GetCommandLineArgs();
            int index = Array.IndexOf(args, "--screenshot");
            string path = index >= 0 && index + 1 < args.Length ? args[index + 1] : Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "editor-smoke.png");
            return Path.Combine(Path.GetDirectoryName(path), Path.GetFileNameWithoutExtension(path) + suffix + ".png");
        }
        async Task SmokeTest()
        {
            try
            {
                if (catalog.Count < 120 || keyboard.Keys.Count != 95)
                    throw new Exception("Catálogo o distribución incompletos");
                keyboard.SelectAll();
                if (keyboard.Selected.Count != 95)
                    throw new Exception("Selección múltiple incorrecta");
                keyboard.Selected.Clear();
                keyboard.Selected.UnionWith(keyboard.Keys.Select(J.D).Where(k => new[] { "W", "A", "S", "D" }.Contains(J.S(k["label"]))).Select(k => (int)J.N(k["id"])));
                keyboard.Changed();
                ApplyComposition(J.D(catalog[36]));
                Undo();
                if (Layers.Count == 0)
                    throw new Exception("Deshacer perdió las capas");
                await Poll();
                if (inspectorTabs.Items.Count != 4)
                    throw new Exception("Faltan pestañas del inspector");
                for (int tab = 0; tab < 4; tab++)
                {
                    inspectorTabs.SelectedIndex = tab;
                    UpdateLayout();
                }
                inspectorTabs.SelectedIndex = 0;
                var snapshot = J.Json(Scene);
                var draft = NewLayer("wave");
                draft["color_mode"] = "single";
                draft["palette"] = new System.Collections.Generic.List<object> { new System.Collections.Generic.List<object> { 1.0, 0.0, 0.0 } };
                var candidate = ComposeZone(Scene, draft, keyboard.Selected, -1);
                var mask = J.A(J.D(J.A(candidate["layers"]).Last())["mask"]);
                if (mask.Count != 4 || J.Json(Scene) != snapshot)
                    throw new Exception("El borrador de zona cambió la escena guardada");
                zoneSmokeTesting = true;
                OpenZoneEditor();
                zoneSmokeTesting = false;
                if (!zoneSmokeOpened || zonePreviewScene != null || J.Json(Scene) != snapshot)
                    throw new Exception("El editor de zona no restauró la vista al cancelar");
                var before = J.D(await Bridge.Call(J.Obj("op", "hello")));
                string stored = J.Json(before["config"]);
                await SetLivePreview(true);
                await Poll();
                var live = J.D(await Bridge.Call(J.Obj("op", "status")));
                if (!J.B(J.D(live["live_preview"])["active"]) || J.B(J.D(live["lighting"])["connected"]))
                    throw new Exception("Prueba de software fuera del simulador");
                await SetLivePreview(false);
                var after = J.D(await Bridge.Call(J.Obj("op", "hello")));
                if (J.Json(after["config"]) != stored)
                    throw new Exception("La vista en vivo guardó cambios sin pedirlo");
                Edit(() => Scene["name"] = J.S(Scene["name"]) + " test");
                closeSmokeTesting = true;
                var closeAnswer = ConfirmCloseDraft();
                closeSmokeTesting = false;
                if (closeAnswer != CloseChoice.Continue || !dirty)
                    throw new Exception("El aviso descartó cambios sin confirmación");
                Undo();
                await ValidateV11Editor();
                double measuredFps = 0;
                if (Environment.GetCommandLineArgs().Contains("--visual-test"))
                {
                    previewStage = "idle"; previewPlaying = true;
                    Scene["layers"] = new System.Collections.Generic.List<object> { NewLayer("wave") };
                    Scene["blackout"] = new System.Collections.Generic.List<object>();
                    BuildUI(); tabs.SelectedIndex = 0; Topmost = true; Activate();
                    await Task.Delay(1000);
                    long count = keyboard.RenderCount;
                    var at = System.Diagnostics.Stopwatch.StartNew();
                    await Task.Delay(6000);
                    measuredFps = (keyboard.RenderCount - count) / at.Elapsed.TotalSeconds;
                }
                UpdateLayout();
                var image = new RenderTargetBitmap((int)ActualWidth, (int)ActualHeight, 96, 96, PixelFormats.Pbgra32);
                image.Render(this);
                var encoder = new PngBitmapEncoder();
                encoder.Frames.Add(BitmapFrame.Create(image));
                var args = Environment.GetCommandLineArgs();
                int i = Array.IndexOf(args, "--screenshot");
                string output = i >= 0 && i + 1 < args.Length ? args[i + 1] : Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "editor-smoke.png");
                using (var file = File.Create(output))
                    encoder.Save(file);
                for (int tab = 0; tab < 4; tab++)
                {
                    tabs.SelectedIndex = tab;
                    UpdateLayout();
                    await Task.Delay(50);
                    if (tab == 1)
                        CaptureWindow(this, SmokeImagePath("-profiles"));
                }
                profilePageIndex = 1;
                J.D(Profile["entry"])["effect"] = "radial";
                BuildUI();
                tabs.SelectedIndex = 1;
                CaptureWindow(this, SmokeImagePath("-entry"));
                File.WriteAllText(output + ".json", J.Json(J.Obj("ok", true, "catalog", catalog.Count, "keys", keyboard.Keys.Count, "tabs", 4, "inspector_tabs", 4, "zone_dialog", zoneSmokeOpened, "live_preview_simulated", true, "preview_fps_measured", measuredFps, "ipc_ms_mean", ipcMs / Math.Max(1, previewCalls), "physical_writes", 0, "macro_execution", false, "v11_editor", true)));
                dirty = false;
                Close();
            }
            catch (Exception e) { File.WriteAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "smoke-error.log"), e.ToString()); dirty = false; Close(); }
        }
    }
}
