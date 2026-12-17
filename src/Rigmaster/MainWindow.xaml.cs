using System.ComponentModel;
using System.Windows;
using Rigmaster.ViewModels;

namespace Rigmaster;

public partial class MainWindow : Window
{
    private bool _allowClose;

    public MainWindow(MainViewModel viewModel)
    {
        InitializeComponent();
        DataContext = viewModel;
    }

    // Checked (not Command) so navigation also works when selection changes
    // programmatically or via UI automation.
    private void NavChecked(object sender, RoutedEventArgs e)
    {
        if (DataContext is not MainViewModel vm ||
            sender is not System.Windows.Controls.RadioButton { Tag: string tag })
            return;

        switch (tag)
        {
            case "Dashboard": vm.ShowDashboardCommand.Execute(null); break;
            case "Profiles": vm.ShowProfilesCommand.Execute(null); break;
            case "Brakes": vm.ShowBrakesCommand.Execute(null); break;
            case "Mapping": vm.ShowMappingCommand.Execute(null); break;
            case "Shifter": vm.ShowShifterCommand.Execute(null); break;
            case "Belt": vm.ShowBeltCommand.Execute(null); break;
            case "Motion": vm.ShowMotionCommand.Execute(null); break;
            case "Audio": vm.ShowAudioCommand.Execute(null); break;
            case "Cars": vm.ShowCarsCommand.Execute(null); break;
            case "Tracks": vm.ShowTracksCommand.Execute(null); break;
            case "Settings": vm.ShowSettingsCommand.Execute(null); break;
        }
    }

    /// <summary>Allows the tray Exit action to really close the window.</summary>
    public void CloseForReal()
    {
        _allowClose = true;
        Close();
    }

    protected override void OnClosing(CancelEventArgs e)
    {
        if (!_allowClose)
        {
            // Close button minimizes to tray; exit happens via the tray menu.
            e.Cancel = true;
            Hide();
            return;
        }
        base.OnClosing(e);
    }
}
