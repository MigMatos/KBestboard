using System;
using System.Threading.Tasks;
using System.Windows;
namespace K500
{
    public partial class StudioWindow
    {
        async Task FirstRunChoice()
        {
            if (J.B(Settings["onboarding_completed"])) return;
            bool startup = MessageBox.Show(this, I18n.T("Start KBestboard with Windows?") + "\n\n" + I18n.T("Keep KBestboard running in the background") + "\n" + I18n.T("You can change this choice in Settings."), "KBestboard", MessageBoxButton.YesNo, MessageBoxImage.Question) == MessageBoxResult.Yes;
            Edit(() => { Settings["start_with_windows"] = startup; Settings["onboarding_completed"] = true; });
            await SaveChanges();
        }
    }
}
