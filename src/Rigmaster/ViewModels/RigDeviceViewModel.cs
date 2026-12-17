using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rigmaster.Models;
using Rigmaster.Services;

namespace Rigmaster.ViewModels;

/// <summary>
/// A rig-device section page (Shifter, Belt tensioner, Motion). Shows the
/// presence checks for its category and carries its own settings: the list of
/// devices to detect, each via USB id, audio endpoint or process — so any
/// manufacturer is supported.
/// </summary>
public partial class RigDeviceViewModel : ObservableObject
{
    private readonly ConfigurationService _configService;
    private readonly RigHardwareService _rigHardware;
    private readonly RigProfileService _rigProfiles;

    public string Category { get; }
    public string Title { get; }
    public string Description { get; }
    public string[] DetectionTypes => RigHardwareCategories.DetectionTypes;

    public ObservableCollection<CheckResultViewModel> Checks { get; } = new();
    public ObservableCollection<RigHardwareItem> Items { get; } = new();
    public ObservableCollection<RigProfile> Profiles { get; } = new();

    [ObservableProperty] private bool _isBusy;
    [ObservableProperty] private bool _isSettingsOpen;
    [ObservableProperty] private string _statusMessage = "";

    [ObservableProperty] private RigProfile? _selectedRigProfile;
    [ObservableProperty] private string _editProfileName = "";
    [ObservableProperty] private string _editProfileDevice = "";
    [ObservableProperty] private string _editProfileSettings = "";

    public RigDeviceViewModel(string category, string title, string description,
        ConfigurationService configService, RigHardwareService rigHardware, RigProfileService rigProfiles)
    {
        Category = category;
        Title = title;
        Description = description;
        _configService = configService;
        _rigHardware = rigHardware;
        _rigProfiles = rigProfiles;
        LoadItems();
        ReloadProfiles();
    }

    // --- Profiles (reference setups attachable in Mapping) ----------------

    private void ReloadProfiles()
    {
        Profiles.Clear();
        foreach (var profile in _rigProfiles.GetByCategory(Category))
            Profiles.Add(profile);
    }

    partial void OnSelectedRigProfileChanged(RigProfile? value)
    {
        if (value == null) return;
        EditProfileName = value.Name;
        EditProfileDevice = value.Device;
        EditProfileSettings = value.Settings;
    }

    [RelayCommand]
    private void NewProfile()
    {
        var profile = new RigProfile { Category = Category };
        Profiles.Add(profile);
        SelectedRigProfile = profile;
    }

    [RelayCommand]
    private void SaveProfile()
    {
        if (SelectedRigProfile == null) return;
        SelectedRigProfile.Name = EditProfileName;
        SelectedRigProfile.Device = EditProfileDevice;
        SelectedRigProfile.Settings = EditProfileSettings;
        SelectedRigProfile.Category = Category;
        _rigProfiles.Upsert(SelectedRigProfile);
        var keep = SelectedRigProfile;
        ReloadProfiles();
        SelectedRigProfile = Profiles.FirstOrDefault(p => p.Id == keep.Id);
        StatusMessage = $"Profile '{keep.Name}' saved — attach it to cars/tracks on the Mapping page.";
    }

    [RelayCommand]
    private void DeleteProfile()
    {
        if (SelectedRigProfile == null) return;
        _rigProfiles.Delete(SelectedRigProfile.Id);
        ReloadProfiles();
        SelectedRigProfile = null;
        StatusMessage = "Profile deleted.";
    }

    private void LoadItems()
    {
        Items.Clear();
        foreach (var item in _configService.Settings.RigHardware
                     .Where(i => i.Category.Equals(Category, StringComparison.OrdinalIgnoreCase)))
            Items.Add(item);
    }

    [RelayCommand]
    public async Task RefreshAsync()
    {
        if (IsBusy) return;
        IsBusy = true;
        try
        {
            var results = await Task.Run(() => _rigHardware.CheckCategoryItems(Category));
            Checks.Clear();
            foreach (var result in results)
                Checks.Add(new CheckResultViewModel(result, RefreshAsync));
            StatusMessage = results.Count == 0
                ? "No devices configured yet — open Settings below and add what should be present."
                : $"{results.Count(r => r.Status == CheckStatus.OK)}/{results.Count} detected";
        }
        finally
        {
            IsBusy = false;
        }
    }

    [RelayCommand]
    private void ToggleSettings() => IsSettingsOpen = !IsSettingsOpen;

    [RelayCommand]
    private void AddItem() =>
        Items.Add(new RigHardwareItem { Name = "New device", Category = Category, DetectionType = "UsbDevice" });

    [RelayCommand]
    private void RemoveItem(RigHardwareItem item) => Items.Remove(item);

    /// <summary>Writes this category's items back, leaving other categories untouched.</summary>
    [RelayCommand]
    private async Task SaveSettingsAsync()
    {
        var settings = _configService.Settings;
        settings.RigHardware = settings.RigHardware
            .Where(i => !i.Category.Equals(Category, StringComparison.OrdinalIgnoreCase))
            .Concat(Items.Select(i => { i.Category = Category; return i; }))
            .ToList();
        _configService.Save();
        StatusMessage = "Settings saved.";
        await RefreshAsync();
    }
}
