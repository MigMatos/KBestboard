using System;
using System.ComponentModel;
using System.Threading.Tasks;
using System.Windows;
using System.Windows.Controls;

namespace K500
{
    public partial class StudioWindow
    {
        readonly string editorId = Guid.NewGuid().ToString("N");
        bool livePreviewEnabled, liveEnding, closingEditor, closeApproved, saving, closeSmokeTesting;
        CheckBox liveCheck;
        TextBlock draftText;
        Border draftBanner;
        UIElement DraftNotice()
        {
            var panel = new DockPanel();
            var save = Ui.Button("Guardar ahora", Save);
            DockPanel.SetDock(save, Dock.Right);
            panel.Children.Add(save);
            draftText = Ui.Text("", 12, "#F2D6A0");
            draftText.Margin = new Thickness(0, 6, 12, 0);
            panel.Children.Add(draftText);
            draftBanner = new Border { Background = Ui.Brush("#332C20"), BorderBrush = Ui.Brush("#706044"), BorderThickness = new Thickness(1), CornerRadius = new CornerRadius(5), Padding = new Thickness(12, 4, 4, 0), Margin = new Thickness(0, 2, 0, 8), Child = panel };
            UpdateDraftNotice();
            return draftBanner;
        }
        void UpdateDraftNotice()
        {
            if (draftBanner == null)
                return;
            draftBanner.Visibility = dirty || livePreviewEnabled || zonePreviewScene != null ? Visibility.Visible : Visibility.Collapsed;
            draftText.Text = I18n.T(livePreviewEnabled
                ? "PRUEBA EN VIVO" + (connected ? " · " : " · RGB sin conectar · ") + (dirty || zonePreviewScene != null ? "Cambios temporales sin guardar. " : "No guarda automáticamente. ") + "Al desactivarla o salir vuelve el perfil guardado."
                : "CAMBIOS SIN GUARDAR · Se muestran en pantalla. Guarda para conservarlos o activa la prueba en el teclado.");
        }
        async Task SetLivePreview(bool enabled)
        {
            livePreviewEnabled = enabled;
            if (liveCheck != null)
                liveCheck.IsChecked = enabled;
            UpdateDraftNotice();
            if (!enabled)
                await EndLivePreview();
            else
            {
                Notify("Prueba temporal activada. Necesitas Conectar RGB para verla en el teclado.");
                while (polling)
                    await Task.Delay(5);
                await Poll();
            }
        }
        async Task EndLivePreview()
        {
            liveEnding = true;
            try
            {
                while (polling)
                    await Task.Delay(10);
                await Bridge.Call(J.Obj("op", "end_live_preview", "editor_id", editorId));
            }
            catch (Exception e) { Notify("No se pudo cerrar la prueba: " + e.Message + ". Sin conexión se cancela automáticamente en dos segundos.", true); }
            finally { liveEnding = false; }
        }
        enum CloseChoice
        {
            Continue, Save, Discard
        }
        CloseChoice ConfirmCloseDraft()
        {
            var choice = CloseChoice.Continue;
            var w = new Window { Owner = this, Title = "Cambios sin guardar", Width = 530, Height = 255, ResizeMode = ResizeMode.NoResize, WindowStartupLocation = WindowStartupLocation.CenterOwner, Background = Ui.Brush("#18202B"), Foreground = Ui.Brush("#E4EAF5") };
            w.Resources.MergedDictionaries.Add(Resources);
            var p = new StackPanel { Margin = new Thickness(22) };
            w.Content = p;
            p.Children.Add(Ui.Text("¿Qué hacemos con tus cambios?", 21));
            p.Children.Add(Ui.Text(livePreviewEnabled ? "El teclado está mostrando una prueba temporal. Al cerrar, el motor volverá al perfil guardado." : "Hay ajustes del perfil que todavía no están guardados.", 13));
            var actions = new WrapPanel();
            actions.Children.Add(Ui.Button("Guardar y cerrar", () => { choice = CloseChoice.Save; w.Close(); }));
            actions.Children.Add(Ui.Button("Descartar y cerrar", () => { choice = CloseChoice.Discard; w.Close(); }));
            actions.Children.Add(Ui.Button("Seguir editando", () => w.Close()));
            p.Children.Add(actions);
            if (closeSmokeTesting)
                w.Loaded += (s, e) => { CaptureWindow(w, SmokeImagePath("-unsaved")); w.Dispatcher.BeginInvoke(new Action(w.Close)); };
            w.ShowDialog();
            return choice;
        }
        async void EditorClosing(object sender, CancelEventArgs e)
        {
            if (closeApproved || config == null)
                return;
            e.Cancel = true;
            if (closingEditor)
                return;
            if (zoneWindow != null)
            {
                zoneWindow.Activate();
                return;
            }
            closingEditor = true;
            try
            {
                if (dirty)
                {
                    var answer = ConfirmCloseDraft();
                    if (answer == CloseChoice.Continue)
                        return;
                    if (answer == CloseChoice.Save && !await SaveChanges())
                        return;
                }
                livePreviewEnabled = false;
                await EndLivePreview();
                closeApproved = true;
                Close();
            }
            finally { closingEditor = false; }
        }
    }
}
