using System;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Interop;
static class CaptureFixture
{
    [STAThread] static void Main()
    {
        var app = new Application();
        var grid = new Grid(); grid.ColumnDefinitions.Add(new ColumnDefinition()); grid.ColumnDefinitions.Add(new ColumnDefinition());
        var red = new Border { Background = Brushes.Red }; var blue = new Border { Background = Brushes.Blue }; Grid.SetColumn(blue, 1); grid.Children.Add(red); grid.Children.Add(blue);
        var window = new Window { Title = "K500 capture fixture", Width = 640, Height = 360, Left = 80, Top = 100, ShowActivated = false, Content = grid };
        app.Run(window);
    }
}
