using System;
using System.Collections;
using System.Collections.Generic;
using System.Linq;
using System.IO;
using System.IO.Pipes;
using System.Text;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Security.Principal;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace K500
{
    static class J
    {
        public static Dictionary<string, object> D(object o)
        {
            return (Dictionary<string, object>)o;
        }
        public static List<object> A(object o)
        {
            return (List<object>)o;
        }
        public static string S(object o)
        {
            return o == null ? "" : Convert.ToString(o, System.Globalization.CultureInfo.InvariantCulture);
        }
        public static double N(object o)
        {
            return Convert.ToDouble(o, System.Globalization.CultureInfo.InvariantCulture);
        }
        public static bool B(object o)
        {
            return Convert.ToBoolean(o);
        }
        public static object Normalize(object o)
        {
            var d = o as Dictionary<string, object>;
            if (d != null)
            {
                foreach (var k in d.Keys.ToList())
                    d[k] = Normalize(d[k]);
                return d;
            }
            var a = o as object[];
            if (a != null)
                return a.Select(Normalize).ToList();
            return o;
        }
        static JavaScriptSerializer Serializer()
        {
            return new JavaScriptSerializer { MaxJsonLength = 8 * 1024 * 1024, RecursionLimit = 64 };
        }
        public static object Parse(string s)
        {
            return Normalize(Serializer().DeserializeObject(s));
        }
        public static string Json(object o)
        {
            return Serializer().Serialize(o);
        }
        public static object Clone(object o)
        {
            return Parse(Json(o));
        }
        public static Dictionary<string, object> Obj(params object[] values)
        {
            var d = new Dictionary<string, object>();
            for (int i = 0; i < values.Length; i += 2)
                d[(string)values[i]] = values[i + 1];
            return d;
        }
    }
    sealed class HostLocationException : InvalidOperationException
    {
        public readonly string EditorPath;
        public HostLocationException(string editorPath)
            : base(I18n.T("Hay un motor de KBestboard activo en otra carpeta. Abre su editor o sal del motor desde la bandeja antes de cambiar de copia."))
        {
            EditorPath = editorPath;
        }
    }
    static class Bridge
    {
        [System.Runtime.InteropServices.DllImport("kernel32.dll", SetLastError = true)]
        static extern bool GetNamedPipeServerProcessId(Microsoft.Win32.SafeHandles.SafePipeHandle pipe, out uint pid);
        [System.Runtime.InteropServices.DllImport("kernel32.dll", SetLastError = true)]
        static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
        [System.Runtime.InteropServices.DllImport("kernel32.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode, SetLastError = true)]
        static extern bool QueryFullProcessImageName(IntPtr process, uint flags, StringBuilder name, ref uint size);
        [System.Runtime.InteropServices.DllImport("kernel32.dll")]
        static extern bool CloseHandle(IntPtr handle);
        static string ServerEditor(NamedPipeClientStream pipe)
        {
            uint pid;
            if (!GetNamedPipeServerProcessId(pipe.SafePipeHandle, out pid)) return null;
            var process = OpenProcess(0x1000, false, pid); // PROCESS_QUERY_LIMITED_INFORMATION
            if (process == IntPtr.Zero) return null;
            try
            {
                var path = new StringBuilder(32768); uint size = (uint)path.Capacity;
                if (!QueryFullProcessImageName(process, 0, path, ref size)) return null;
                if (!String.Equals(Path.GetFileName(path.ToString()), "kbestboard-host.exe", StringComparison.OrdinalIgnoreCase)) return null;
                var editor = Path.Combine(Path.GetDirectoryName(path.ToString()), "KBestboard.exe");
                return File.Exists(editor) ? editor : null;
            }
            finally { CloseHandle(process); }
        }
        public static string PipeName = "K500Studio-" + WindowsIdentity.GetCurrent().User.Value;
        public static async Task<object> Call(object message)
        {
            var payload = Encoding.UTF8.GetBytes(J.Json(message));
            var request = message as Dictionary<string, object>;
            bool hello = request != null && request.ContainsKey("op") && J.S(request["op"]) == "hello";
            return await Task.Run(delegate
            {
                using (var pipe = new NamedPipeClientStream(".", PipeName, PipeDirection.InOut, PipeOptions.Asynchronous))
                {
                    pipe.Connect(1500);
                    using (var reader = new BinaryReader(pipe, Encoding.UTF8, true))
                    using (var writer = new BinaryWriter(pipe, Encoding.UTF8, true))
                    {
                        writer.Write(payload.Length);
                        writer.Write(payload);
                        writer.Flush();
                        var readTask = Task.Run(delegate
                        {
                            int size = reader.ReadInt32();
                            if (size <= 0 || size > 8 * 1024 * 1024)
                                throw new IOException("Respuesta demasiado grande");
                            var bytes = reader.ReadBytes(size);
                            if (bytes.Length != size)
                                throw new IOException("Respuesta incompleta");
                            return bytes;
                        });
                        if (!readTask.Wait(5000))
                            throw new IOException("El motor no respondió a tiempo");
                        var response = J.D(J.Parse(Encoding.UTF8.GetString(readTask.Result)));
                        string activeEditor = !J.B(response["ok"]) && hello ? ServerEditor(pipe) : null;
                        writer.Write((byte)1);
                        writer.Flush();
                        if (!J.B(response["ok"]))
                        {
                            if (hello)
                            {
                                string editor = activeEditor;
                                if (editor != null && !String.Equals(Path.GetFullPath(editor), Path.GetFullPath(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "KBestboard.exe")), StringComparison.OrdinalIgnoreCase))
                                    throw new HostLocationException(editor);
                            }
                            throw new InvalidOperationException(J.S(response["error"]));
                        }
                        return response["result"];
                    }
                }
            });
        }
    }
    static class Ui
    {
        public static bool LightTheme;
        public static string ThemeColor(string hex)
        {
            var c = (Color)ColorConverter.ConvertFromString(hex);
            double light = c.R * .2126 + c.G * .7152 + c.B * .0722;
            if (LightTheme)
            {
                if (light < 45) return "#F4F6F8";
                if (light < 100) return "#C0CAD3";
                if (light < 155) return "#25664D";
                return light < 220 ? "#435064" : "#17202D";
            }
            if (light < 35) return "#080C11";
            if (light < 55) return "#141B23";
            return hex;
        }
        public static Brush Brush(string hex)
        {
            return (Brush)new BrushConverter().ConvertFromString(LightTheme ? ThemeColor(hex) : hex);
        }
        public static TextBlock Text(string text, double size = 13, string color = "#DCE2EF")
        {
            return new TextBlock { Text = I18n.T(text), FontSize = size, Foreground = Brush(color), TextWrapping = TextWrapping.Wrap, Margin = new Thickness(0, 0, 0, 8) };
        }
        public static Button Button(string text, Action action)
        {
            var b = new Button { Content = I18n.T(text), Margin = new Thickness(0, 0, 8, 8), Padding = new Thickness(12, 8, 12, 8), MinHeight = 34 };
            b.Click += (s, e) => action();
            return b;
        }
        public static TextBlock UserText(string value, double size = 13, string color = "#DCE2EF")
        {
            var text = Text("", size, color); text.Text = value; I18n.Preserve(text); return text;
        }
        public static ComboBox UserCombo(IEnumerable<string> values)
        {
            var combo = Combo(values); combo.ItemTemplate = null; I18n.Preserve(combo); return combo;
        }
        public static StackPanel Row(params UIElement[] children)
        {
            var p = new StackPanel { Orientation = Orientation.Horizontal };
            foreach (var c in children)
                p.Children.Add(c);
            return p;
        }
        public static Border Card(UIElement content)
        {
            return new Border { Background = LightTheme ? Brush("#151B24") : new LinearGradientBrush(Color.FromRgb(13, 18, 25), Color.FromRgb(8, 12, 18), 90), CornerRadius = new CornerRadius(8), Padding = new Thickness(16), Margin = new Thickness(0, 0, 0, 16), BorderBrush = Brush("#283245"), BorderThickness = new Thickness(1), Child = content };
        }
        public static TextBox Field(string value, double width = Double.NaN)
        {
            return new TextBox { Text = value, Width = width, Margin = new Thickness(0, 0, 8, 8), Padding = new Thickness(9, 7, 9, 7), MinHeight = 34 };
        }
        public static ComboBox Combo(IEnumerable<string> items, string selected = null)
        {
            var c = new ComboBox { ItemTemplate = I18n.ItemTemplate(), MinWidth = 150, Margin = new Thickness(0, 0, 8, 8), Padding = new Thickness(7), MinHeight = 34 };
            foreach (var i in items)
                c.Items.Add(i);
            if (selected != null)
                c.SelectedItem = selected;
            if (c.SelectedIndex < 0 && c.Items.Count > 0)
                c.SelectedIndex = 0;
            return c;
        }
        public static string Prompt(Window owner, string title, string label, string initial)
        {
            var w = new Window { Title = title, Owner = owner, Width = 460, Height = 230, ResizeMode = ResizeMode.NoResize, WindowStartupLocation = WindowStartupLocation.CenterOwner, Background = Brush("#101622"), Foreground = Brush("#E4EAF5"), FontFamily = new FontFamily("Segoe UI") };
            w.Resources.MergedDictionaries.Add(owner.Resources);
            var p = new StackPanel { Margin = new Thickness(24) };
            p.Children.Add(Text(label));
            var t = Field(initial);
            p.Children.Add(t);
            var ok = Button("Aceptar", () => { w.DialogResult = true; });
            ok.IsDefault = true;
            var cancel = Button("Cancelar", () => { w.DialogResult = false; });
            cancel.IsCancel = true;
            p.Children.Add(Row(ok, cancel));
            w.Content = p;
            w.Loaded += (s, e) => { t.Focus(); t.SelectAll(); };
            return w.ShowDialog() == true ? t.Text : null;
        }
    }
}
