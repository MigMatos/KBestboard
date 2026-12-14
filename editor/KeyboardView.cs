using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Diagnostics;
using System.Windows.Automation.Peers;

namespace K500
{
    sealed class KeyboardView : FrameworkElement
    {
        public List<object> Keys = new List<object>();
        public List<object> Colors = new List<object>();
        public readonly HashSet<int> Selected = new HashSet<int>();
        public event Action SelectionChanged;
        public bool LitFaces, ShowIds, LedFidelity;
        public double LayoutWidth = 597, LayoutHeight = 218;
        readonly Dictionary<string, FormattedText> labels = new Dictionary<string, FormattedText>();
        readonly Stopwatch renderWatch = Stopwatch.StartNew();
        int renderFrames; double renderAt;
        public double RenderFps
        {
            get; private set;
        }
        public long RenderCount
        {
            get; private set;
        }
        Point? start; Point current; HashSet<int> baseline; bool dragging;
        public KeyboardView()
        {
            Height = 290;
            MinHeight = 180;
            Focusable = true;
            Cursor = Cursors.Hand;
            ToolTip = "Clic para seleccionar · Ctrl para alternar · arrastra para seleccionar un grupo";
        }
        Rect Area
        {
            get
            {
                return new Rect(14, 18, Math.Max(100, ActualWidth - 28), Math.Min(ActualHeight - 36, (ActualWidth - 28) * LayoutHeight / LayoutWidth));
            }
        }
        protected override Size MeasureOverride(Size available)
        {
            double width = Double.IsInfinity(available.Width) ? 800 : available.Width;
            return new Size(width, Math.Min(Double.IsInfinity(available.Height) ? 430 : available.Height, width * LayoutHeight / LayoutWidth + 36));
        }
        static byte LedChannel(byte v, double gain)
        {
            return (byte)Math.Round(Math.Min(255, 255 * Math.Pow(v / 255.0, 0.55) * gain));
        }
        public static Color Led(Color c)
        {
            return Color.FromRgb(LedChannel(c.R, 1), LedChannel(c.G, 1), LedChannel(c.B, .92));
        }
        public Rect KeyRect(Dictionary<string, object> k)
        {
            var a = Area;
            return new Rect(a.X + J.N(k["x"]) / LayoutWidth * a.Width, a.Y + J.N(k["y"]) / LayoutHeight * a.Height, Math.Max(5, J.N(k["w"]) / LayoutWidth * a.Width - 1), Math.Max(5, J.N(k["h"]) / LayoutHeight * a.Height - 1));
        }
        protected override void OnRender(DrawingContext dc)
        {
            base.OnRender(dc);
            renderFrames++;
            RenderCount++;
            double now = renderWatch.Elapsed.TotalSeconds;
            if (now - renderAt >= 1)
            {
                RenderFps = renderFrames / (now - renderAt);
                renderFrames = 0;
                renderAt = now;
            }
            var area = Area;
            dc.DrawRoundedRectangle(new LinearGradientBrush(Color.FromRgb(20,25,33),Color.FromRgb(6,9,14),90),new Pen(new SolidColorBrush(Color.FromRgb(54,65,80)),1),area,9,9);
            for (int i = 0; i < Keys.Count; i++)
            {
                var k = J.D(Keys[i]);
                var r = KeyRect(k);
                int id = (int)J.N(k["id"]);
                Color c = Color.FromRgb(0, 0, 0);
                if (i < Colors.Count)
                {
                    var rgb = J.A(Colors[i]);
                    c = Color.FromRgb((byte)J.N(rgb[0]), (byte)J.N(rgb[1]), (byte)J.N(rgb[2]));
                    if (LedFidelity) c = Led(c);
                }
                var face = LitFaces ? Color.FromRgb((byte)(13 + c.R * .8), (byte)(15 + c.G * .8), (byte)(19 + c.B * .8)) : Color.FromRgb((byte)(13 + c.R * .06), (byte)(15 + c.G * .06), (byte)(19 + c.B * .06));
                var border = new SolidColorBrush(c);
                border.Freeze();
                dc.DrawRoundedRectangle(new SolidColorBrush(face), new Pen(border, 1.5), r, 2, 2);
                if (Selected.Contains(id))
                    dc.DrawRoundedRectangle(null, new Pen(Brushes.White, 2), new Rect(r.X - 1, r.Y - 1, r.Width + 2, r.Height + 2), 2, 2);
                string label = ShowIds ? id.ToString() : J.S(k["label"]);
                double size = Math.Max(8, Math.Min(12, r.Height * .32));
                if (label.Length > 6)
                    size *= .78;
                var ink = LitFaces ? (c.R * .3 + c.G * .59 + c.B * .11 > 110 ? Color.FromRgb(10, 12, 16) : Color.FromRgb(235, 238, 243)) : c.R + c.G + c.B == 0 ? Color.FromRgb(90, 96, 106) : Color.FromRgb((byte)(Math.Sqrt(c.R / 255.0) * 255), (byte)(Math.Sqrt(c.G / 255.0) * 255), (byte)(Math.Sqrt(c.B / 255.0) * 255));
                bool light = false;
                string cache = label + ":" + size.ToString("F1") + ":" + light + ":" + r.Width.ToString("F1");
                FormattedText ft;
                if (!labels.TryGetValue(cache, out ft))
                {
                    ft = new FormattedText(label, System.Globalization.CultureInfo.CurrentCulture, FlowDirection.LeftToRight, new Typeface("Segoe UI Semibold"), size, Brushes.White, VisualTreeHelper.GetDpi(this).PixelsPerDip);
                    ft.MaxTextWidth = Math.Max(5, r.Width - 4);
                    ft.TextAlignment = TextAlignment.Center;
                    if (labels.Count > 1500)
                        labels.Clear();
                    labels[cache] = ft;
                }
                ft.SetForegroundBrush(new SolidColorBrush(ink));
                dc.DrawText(ft, new Point(r.X + 2, r.Y + (r.Height - ft.Height) / 2 - 1));
            }
            if (start.HasValue && dragging)
            {
                var r = new Rect(start.Value, current);
                dc.DrawRectangle(new SolidColorBrush(Color.FromArgb(35, 100, 225, 211)), new Pen(Ui.Brush("#82E4DA"), 1), r);
            }
            if (IsKeyboardFocused)
                dc.DrawRoundedRectangle(null, new Pen(Ui.Brush("#82E4DA"), 1), new Rect(3, 3, Math.Max(1, ActualWidth - 6), Math.Max(1, ActualHeight - 6)), 12, 12);
        }
        protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e)
        {
            base.OnMouseLeftButtonDown(e);
            Focus();
            start = e.GetPosition(this);
            current = start.Value;
            baseline = new HashSet<int>(Selected);
            dragging = false;
            CaptureMouse();
        }
        protected override void OnMouseMove(MouseEventArgs e)
        {
            base.OnMouseMove(e);
            if (!start.HasValue)
                return;
            current = e.GetPosition(this);
            if ((current - start.Value).Length > 5)
            {
                dragging = true;
                Selected.Clear();
                if ((Keyboard.Modifiers & (ModifierKeys.Control | ModifierKeys.Shift)) != 0)
                    Selected.UnionWith(baseline);
                var rect = new Rect(start.Value, current);
                foreach (var o in Keys)
                {
                    var k = J.D(o);
                    if (rect.IntersectsWith(KeyRect(k)))
                        Selected.Add((int)J.N(k["id"]));
                }
                Changed();
            }
            InvalidateVisual();
        }
        protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e)
        {
            base.OnMouseLeftButtonUp(e);
            if (start.HasValue && !dragging)
            {
                var point = e.GetPosition(this);
                if ((Keyboard.Modifiers & (ModifierKeys.Control | ModifierKeys.Shift)) == 0)
                    Selected.Clear();
                foreach (var o in Keys)
                {
                    var k = J.D(o);
                    if (KeyRect(k).Contains(point))
                    {
                        int id = (int)J.N(k["id"]);
                        if ((Keyboard.Modifiers & ModifierKeys.Control) != 0 && Selected.Contains(id))
                            Selected.Remove(id);
                        else
                            Selected.Add(id);
                        break;
                    }
                }
                Changed();
            }
            start = null;
            ReleaseMouseCapture();
            InvalidateVisual();
        }
        protected override void OnMouseRightButtonDown(MouseButtonEventArgs e)
        {
            var point = e.GetPosition(this);
            foreach (var item in Keys)
            {
                var k = J.D(item);
                int id = (int)J.N(k["id"]);
                if (KeyRect(k).Contains(point))
                {
                    if (!Selected.Contains(id))
                    {
                        Selected.Clear();
                        Selected.Add(id);
                        Changed();
                    }
                    break;
                }
            }
            base.OnMouseRightButtonDown(e);
        }
        protected override void OnKeyDown(KeyEventArgs e)
        {
            base.OnKeyDown(e);
            if (e.Key == Key.A && (Keyboard.Modifiers & ModifierKeys.Control) != 0)
            {
                SelectAll();
                e.Handled = true;
            }
            if (e.Key == Key.Escape)
            {
                Selected.Clear();
                Changed();
                e.Handled = true;
            }
        }
        public void SelectAll()
        {
            Selected.Clear();
            foreach (var k in Keys)
                Selected.Add((int)J.N(J.D(k)["id"]));
            Changed();
        }
        public void Changed()
        {
            InvalidateVisual();
            if (SelectionChanged != null)
                SelectionChanged();
        }
        protected override AutomationPeer OnCreateAutomationPeer()
        {
            return new FrameworkElementAutomationPeer(this);
        }
    }
}
