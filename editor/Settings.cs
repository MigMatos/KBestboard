using System;
using System.Collections.Generic;
using System.Linq;
using System.IO;
using System.Windows;
using System.Windows.Controls;
using Microsoft.Win32;
namespace K500
{
    public partial class StudioWindow
    {
        TextBlock captureStatus;
        UIElement BuildSettings()
        {
            var p = new StackPanel { Margin = new Thickness(0, 8, 0, 0) };
            p.Children.Add(Ui.Text("Motor y capturas", 25));
            p.Children.Add(Ui.Text("El editor se descarga al cerrarlo. El motor mantiene los perfiles y la bandeja; sin salida física ni vista previa suspende efectos y capturas.", 13, "#A9B9CF"));
            p.Children.Add(Ui.Text("Idioma", 14));
            var language = Ui.Combo(I18n.Names, I18n.Names[Math.Max(0, Array.IndexOf(I18n.Codes, I18n.Language))]);
            language.SelectionChanged += (s,e) => { if (e.Source != language || language.SelectedIndex < 0) return; Edit(() => Settings["language"] = I18n.Codes[language.SelectedIndex]); I18n.SetLanguage(I18n.Codes[language.SelectedIndex]); BuildUI(); };
            p.Children.Add(language);
            p.Children.Add(Ui.Text("Keyboard layout",14));
            var layoutIds = new[] { "" }.Concat(availableLayouts.Select(o=>J.S(J.D(o)["id"]))).ToArray();
            var layoutChoice=Ui.Combo(new[] { "Auto (Windows input language)" }.Concat(layoutIds.Skip(1)), J.S(Settings["keyboard_layout"]) == "" ? "Auto (Windows input language)" : J.S(Settings["keyboard_layout"]));
            layoutChoice.SelectionChanged += async (s,e) => {if(e.Source!=layoutChoice || layoutChoice.SelectedIndex<0)return;Edit(()=>Settings["keyboard_layout"]=layoutIds[layoutChoice.SelectedIndex]);if(await SaveChanges())await ReloadSaved();};p.Children.Add(layoutChoice);
            var appearance = new CheckBox { Content = "Tema claro (desactivar para AMOLED)", IsChecked = J.B(Settings["light_theme"]) };
            appearance.Click += (s,e) => { Edit(() => Settings["light_theme"] = appearance.IsChecked == true); BuildUI(); };
            p.Children.Add(appearance);
            var runtime = new StackPanel();
            runtime.Children.Add(Ui.Text("Motor residente", 18));
            var autostart = new CheckBox { Content = "Iniciar el motor con Windows (usuario actual)", IsChecked = J.B(Settings["start_with_windows"]) };
            autostart.Click += (s, e) => Edit(() => Settings["start_with_windows"] = autostart.IsChecked == true);
            runtime.Children.Add(autostart);
            Check(runtime, "Reconectar RGB al iniciar (requiere modo música preparado)", Settings, "auto_connect_lighting");
            Check(runtime, "Priorizar fluidez sobre el límite adaptativo de CPU", Settings, "high_performance");
            var paused = new CheckBox { Content = "Pausar iluminación y captura", IsChecked = J.B(Settings["paused"]) };
            paused.Click += (s, e) => Edit(() => Settings["paused"] = paused.IsChecked == true);
            runtime.Children.Add(paused);
            var reduced = new CheckBox { Content = "Reducir movimiento (fotograma estático de los efectos)", IsChecked = J.B(Settings["reduced_motion"]) };
            reduced.Click += (s, e) => Edit(() => Settings["reduced_motion"] = reduced.IsChecked == true);
            runtime.Children.Add(reduced);
            AddSlider(runtime, "Brillo general", 0, 1, J.N(Settings["brightness"]), v => Edit(() => Settings["brightness"] = v));
            var fps = Ui.Combo(new[] { "5", "10", "12", "15", "20", "30", "60" }, J.S(Settings["render_fps"]));
            fps.SelectionChanged += (s, e) => Edit(() => Settings["render_fps"] = Int32.Parse(J.S(fps.SelectedItem)));
            runtime.Children.Add(Ui.Text("Frecuencia máxima de efectos (se reduce ante carga alta)", 12));
            runtime.Children.Add(fps);
            Choice(runtime, "Envíos RGB solicitados (Hz; máximo medido: 15)", Settings, "device_fps", new[] { "5", "8", "10", "12", "15", "20", "30" });
            runtime.Children.Add(Ui.Text("Límite RGB global (incluye subperfiles externos)", 12));
            var limits = new[] { "Sin límite adicional", "5", "8", "10", "12", "15", "20" };
            var limit = Ui.Combo(limits, !Settings.ContainsKey("device_fps_limit") || Settings["device_fps_limit"] == null ? limits[0] : J.S(Settings["device_fps_limit"]));
            limit.SelectionChanged += (s, e) => { if (limit.SelectedIndex < 0) return; Edit(() => Settings["device_fps_limit"] = limit.SelectedIndex == 0 ? null : (object)Int32.Parse(J.S(limit.SelectedItem))); };
            runtime.Children.Add(limit);
            runtime.Children.Add(Ui.Text("Los valores superiores se limitan a la capacidad medida del teclado. La vista previa permanece independiente a 60 fps.", 12));
            AddSlider(runtime, "Límite de brillo del dispositivo (0–255; rango completo)", 0, 255, J.N(Settings["device_brightness_limit"]), v => Edit(() => Settings["device_brightness_limit"] = (int)v));
            AddSlider(runtime, "Compensación de carga (0–0,9): iguala la caída de brillo cuando muchas teclas se encienden a la vez", 0, 0.9, Settings.ContainsKey("load_compensation") ? J.N(Settings["load_compensation"]) : 0, v => Edit(() => Settings["load_compensation"] = Math.Round(v, 2)));
            var off = J.D(Settings["display_off"]);
            var modes = new[] { "Apagar todas las teclas", "Mantener perfil normal", "Usar un perfil personalizado" };
            var behavior = Ui.Combo(modes, modes[J.S(off["mode"]) == "keep" ? 1 : J.S(off["mode"]) == "profile" ? 2 : 0]);
            runtime.Children.Add(Ui.Text("Cuando Windows apaga la pantalla", 13));
            behavior.SelectionChanged += (s, e) => { Edit(() => Settings["display_off"] = behavior.SelectedIndex == 2 ? J.Obj("mode", "profile", "profile_id", Profile["id"]) : J.Obj("mode", behavior.SelectedIndex == 1 ? "keep" : "off")); BuildUI(); };
            runtime.Children.Add(behavior);
            if (J.S(off["mode"]) == "profile")
            {
                var target = new ComboBox { Margin = new Thickness(0, 0, 0, 12), MinHeight = 34 };
                foreach (var item in Profiles)
                {
                    var profile = J.D(item);
                    var option = new ComboBoxItem { Content = J.S(profile["name"]), Tag = profile["id"] };
                    target.Items.Add(option);
                    if (J.S(profile["id"]) == J.S(off["profile_id"]))
                        target.SelectedItem = option;
                }
                target.SelectionChanged += (s, e) => { var item = target.SelectedItem as ComboBoxItem; if (item != null) Edit(() => off["profile_id"] = item.Tag); };
                runtime.Children.Add(target);
                runtime.Children.Add(Ui.Text("Puedes asignar un perfil con reloj, pixel art o cualquier combinación de capas. Al encender la pantalla vuelve la selección normal.", 12));
            }
            runtime.Children.Add(Ui.Text("Estos ajustes se aplican al guardar. La vista previa de capas es inmediata.", 11, "#AABBD1"));
            p.Children.Add(Ui.Card(runtime));
            var cap = J.D(Settings["capture"]);
            var capture = new StackPanel();
            capture.Children.Add(Ui.Text("Audio y pantalla", 18));
            captureStatus = Ui.Text("Captura detenida hasta activar una composición audiovisual", 12, "#82E4DA");
            capture.Children.Add(captureStatus);
            capture.Children.Add(Ui.Button("Reintentar captura", async () => { try { await Bridge.Call(J.Obj("op", "retry_capture")); Notify("Recuperando captura"); } catch (Exception e) { Notify(e.Message, true); } }));
            capture.Children.Add(Ui.Text("Audio: mezcla de salida del sistema; no se guarda ninguna grabación. Los perfiles deciden cuándo activar el efecto, no filtran el audio por proceso.", 12, "#A9B9CF"));
            var audio = Ui.Combo(new[] { "Salida predeterminada" });
            var monitors = Ui.Combo(new[] { "Monitor 0" });
            audio.IsEnabled = false;
            monitors.IsEnabled = false;
            capture.Children.Add(Ui.Button("Detectar fuentes", async () => { try { var sources = J.D(await Bridge.Call(J.Obj("op", "sources"))); var audios = J.A(sources["audio"]); audio.Items.Clear(); audio.Items.Add("Salida predeterminada"); foreach (var id in audios) audio.Items.Add(J.S(id)); audio.SelectedItem = String.IsNullOrEmpty(J.S(cap["audio_device"])) ? "Salida predeterminada" : J.S(cap["audio_device"]); if (audio.SelectedIndex < 0) audio.SelectedIndex = 0; audio.IsEnabled = true; monitors.Items.Clear(); foreach (var m in J.A(sources["monitors"])) monitors.Items.Add(J.S(m)); if (monitors.Items.Count > 0) monitors.SelectedIndex = Math.Min((int)J.N(cap["monitor"]), monitors.Items.Count - 1); monitors.IsEnabled = true; } catch (Exception e) { Notify(e.Message, true); } }));
            audio.SelectionChanged += (s, e) => { if (audio.IsEnabled && audio.SelectedIndex >= 0) Edit(() => cap["audio_device"] = audio.SelectedIndex == 0 ? "" : J.S(audio.SelectedItem)); };
            monitors.SelectionChanged += (s, e) => { if (monitors.IsEnabled && monitors.SelectedIndex >= 0) Edit(() => cap["monitor"] = monitors.SelectedIndex); };
            capture.Children.Add(audio);
            capture.Children.Add(monitors);
            var follow = new CheckBox { Content = "Seguir el monitor de la aplicación activa", IsChecked = J.B(cap["follow_active_monitor"]) };
            follow.Click += (s, e) => Edit(() => cap["follow_active_monitor"] = follow.IsChecked == true);
            capture.Children.Add(follow);
            capture.Children.Add(Ui.Text("Capturas por segundo", 12));
            var vf = Ui.Combo(new[] { "1", "2", "5", "10", "12", "15", "30", "60" }, J.S(cap["video_fps"]));
            vf.SelectionChanged += (s, e) => Edit(() => cap["video_fps"] = Int32.Parse(J.S(vf.SelectedItem)));
            capture.Children.Add(vf);
            Choice(capture, "Análisis de audio por segundo", cap, "audio_fps", new[] { "10", "15", "30", "60", "90", "120" });
            capture.Children.Add(Ui.Text("Sin editor, las capturas se limitan a los envíos RGB útiles y el análisis de audio a su doble. No se acumulan fotogramas atrasados.", 12));
            var region = Ui.Field(cap["region"] == null ? "" : String.Join(", ", J.A(cap["region"]).Select(J.S)));
            capture.Children.Add(Ui.Text("Región opcional: x, y, ancho, alto (0 a 1). Vacío = monitor completo.", 12));
            region.LostKeyboardFocus += (s, e) => { if (building) return; if (String.IsNullOrWhiteSpace(region.Text)) { if (cap["region"] != null) Edit(() => cap["region"] = null); return; } try { var values = region.Text.Split(',').Select(part => Double.Parse(part.Trim(), System.Globalization.CultureInfo.InvariantCulture)).ToArray(); if (values.Length != 4 || values.Any(v => Double.IsNaN(v) || Double.IsInfinity(v) || v < 0 || v > 1) || values[2] < .01 || values[3] < .01 || values[0] + values[2] > 1 || values[1] + values[3] > 1) throw new Exception(); Edit(() => cap["region"] = values.Select(v => (object)v).ToList()); } catch { Notify("Región inválida. Ejemplo: 0, 0, 0.5, 1", true); } };
            capture.Children.Add(region);
            capture.Children.Add(Ui.Text("Reducción en GPU a 32 × 12 colores. Pantalla bloqueada, contenido protegido o fuente perdida: suspensión y color de respaldo.", 12, "#A9B9CF"));
            capture.Children.Add(Ui.Button("Elegir color de respaldo", () => { using (var dialog = new System.Windows.Forms.ColorDialog { FullOpen = true }) { if (dialog.ShowDialog() == System.Windows.Forms.DialogResult.OK) Edit(() => cap["fallback"] = new List<object> { dialog.Color.R / 255.0, dialog.Color.G / 255.0, dialog.Color.B / 255.0 }); } }));
            p.Children.Add(Ui.Card(capture));
            var safety = new StackPanel();
            safety.Children.Add(Ui.Text("Estado de compatibilidad", 18));
            safety.Children.Add(Ui.Text("Iluminación RGB temporal: verificada en esta unidad\nTransporte: hasta 15 Hz comprobados; 12 Hz recomendado\nFirmware y controladores: sin modificaciones", 13, "#E8C186"));
            safety.Children.Add(Ui.Text("Cerrar el editor mantiene el motor en la bandeja. Para salir completamente, usa el menú de la bandeja. Si mueves el portable, desactiva y vuelve a activar el inicio con Windows.", 12, "#A9B9CF"));
            p.Children.Add(Ui.Card(safety));
            return new ScrollViewer { Content = p, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
        }
        UIElement BuildExtensions()
        {
            var tabs = new TabControl();
            tabs.Items.Add(new TabItem { Header = "Aplicaciones y plugins", Content = ExternalManager() });
            tabs.Items.Add(new TabItem { Header = "Efectos JSON", Content = BuildEffectExtensions() });
            return tabs;
        }
        UIElement BuildEffectExtensions()
        {
            var p = new StackPanel { Margin = new Thickness(0, 8, 0, 0) };
            p.Children.Add(Ui.Text("Una biblioteca que puede crecer", 25));
            p.Children.Add(Ui.Text("Añade motores mediante paquetes JSON. No necesitas recompilar el programa para crear una nueva expresión de luz.", 13, "#A9B9CF"));
            var info = new StackPanel();
            info.Children.Add(Ui.Text("Expresiones acotadas · API 1", 18));
            info.Children.Add(Ui.Text("Cada paquete calcula posición en la paleta e intensidad con x, y, tiempo, audio y semilla. Máximo 128 instrucciones por expresión y 32 valores de pila. Sin bucles, archivos, red ni acceso HID.", 13, "#A9B9CF"));
            info.Children.Add(Ui.Button("Importar efecto .json", async () => { var dialog = new OpenFileDialog { Filter = "Paquete de efecto (*.json)|*.json" }; if (dialog.ShowDialog(this) != true) return; try { if (new FileInfo(dialog.FileName).Length > 128 * 1024) throw new Exception("Paquete demasiado grande"); var manifest = J.Parse(File.ReadAllText(dialog.FileName)); var result = J.D(await Bridge.Call(J.Obj("op", "install_effect", "manifest", manifest))); revision = (long)J.N(result["revision"]); scripts.Add(manifest); AddScriptCatalog(); BuildUI(); Notify("Efecto instalado. Disponible en Tus efectos y en el selector de motores."); } catch (Exception e) { Notify(e.Message, true); } }));
            info.Children.Add(Ui.Button("Abrir carpeta de ejemplos", () => { string path = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "examples"); if (Directory.Exists(path)) System.Diagnostics.Process.Start("explorer.exe", path); }));
            p.Children.Add(Ui.Card(info));
            foreach (var o in scripts)
            {
                var m = J.D(o);
                var card = new StackPanel();
                card.Children.Add(Ui.Text(J.S(m["name"]), 18));
                card.Children.Add(Ui.Text(J.S(m["description"]), 13, "#A9B9CF"));
                card.Children.Add(Ui.Text("API 1 · " + J.S(m["id"]), 11, "#82E4DA"));
                p.Children.Add(Ui.Card(card));
            }
            if (scripts.Count == 0)
                p.Children.Add(Ui.Text("No hay extensiones instaladas. El portable incluye ejemplos para comenzar.", 14, "#A9B9CF"));
            return new ScrollViewer { Content = p, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
        }
    }
}
