using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rigmaster.Models;
using Rigmaster.Services;

namespace Rigmaster.ViewModels;

public partial class BrakeProfilesViewModel : ObservableObject
{
    private readonly FanatecService _fanatec;
    private readonly BrakeProfileService _profileService;
    private readonly ConfigurationService _configService;
    private readonly ProfilesViewModel _ffbProfiles; // shares the wheelbase info

    [ObservableProperty] private BrakeProfile? _selectedProfile;
    [ObservableProperty] private string _statusMessage = "";
    [ObservableProperty] private bool _isBusy;

    [ObservableProperty] private string _editName = "";
    [ObservableProperty] private string _editManufacturer = "Fanatec";
    [ObservableProperty] private string _editPedalsModel = "";
    [ObservableProperty] private string _editCurve = "Linear";
    [ObservableProperty] private string _editNotes = "";
    [ObservableProperty] private int _brf = 50;
    [ObservableProperty] private int _bli = 101;
    [ObservableProperty] private double _maxForceKg = 40;
    [ObservableProperty] private int _deadzoneLow;
    [ObservableProperty] private int _deadzoneHigh;

    public ObservableCollection<BrakeProfile> Profiles { get; } = new();

    /// <summary>Configurable in section settings — any pedal manufacturer can be added.</summary>
    public string[] ManufacturerOptions =>
        _configService.Settings.Profiles.PedalManufacturers
            .Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);

    [ObservableProperty] private bool _isSettingsOpen;

    public Models.AppSettings Cfg => _configService.Settings;

    [RelayCommand]
    private void ToggleSettings() => IsSettingsOpen = !IsSettingsOpen;

    [RelayCommand]
    private void SaveSectionSettings()
    {
        _configService.Save();
        OnPropertyChanged(nameof(ManufacturerOptions));
        StatusMessage = "Section settings saved.";
    }

    public WheelbaseInfo Wheelbase => _ffbProfiles.Wheelbase;

    public bool IsFanatecSelected =>
        EditManufacturer.Equals("Fanatec", StringComparison.OrdinalIgnoreCase);

    public string BliDisplay => Bli >= 101 ? "OFF" : Bli.ToString();

    public BrakeProfilesViewModel(FanatecService fanatec, BrakeProfileService profileService,
        ConfigurationService configService, ProfilesViewModel ffbProfiles)
    {
        _fanatec = fanatec;
        _profileService = profileService;
        _configService = configService;
        _ffbProfiles = ffbProfiles;
        _ffbProfiles.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(ProfilesViewModel.Wheelbase))
                OnPropertyChanged(nameof(Wheelbase));
        };
        ReloadProfiles();
    }

    partial void OnEditManufacturerChanged(string value) => OnPropertyChanged(nameof(IsFanatecSelected));
    partial void OnBliChanged(int value) => OnPropertyChanged(nameof(BliDisplay));

    public void ReloadProfiles()
    {
        var defaultId = _configService.Settings.Profiles.DefaultBrakeProfileId;
        Profiles.Clear();
        foreach (var profile in _profileService.Profiles
                     .OrderByDescending(p => p.Id == defaultId)
                     .ThenBy(p => p.Manufacturer).ThenBy(p => p.Name))
        {
            profile.IsDefault = profile.Id == defaultId;
            Profiles.Add(profile);
        }
    }

    /// <summary>Marks the selected profile as the default (Mapping fallback).</summary>
    [RelayCommand]
    private void SetAsDefault()
    {
        if (SelectedProfile == null) return;
        _configService.Settings.Profiles.DefaultBrakeProfileId = SelectedProfile.Id;
        _configService.Save();
        var keep = SelectedProfile;
        ReloadProfiles();
        SelectedProfile = Profiles.FirstOrDefault(p => p.Id == keep.Id);
        StatusMessage = $"'{keep.Name}' is now the default brake profile.";
    }

    partial void OnSelectedProfileChanged(BrakeProfile? value)
    {
        if (value == null) return;
        EditName = value.Name;
        EditManufacturer = value.Manufacturer;
        EditPedalsModel = value.PedalsModel;
        EditCurve = value.Curve;
        EditNotes = value.Notes;
        Brf = value.BrakeForce;
        Bli = value.BrakeLevelIndicator;
        MaxForceKg = value.MaxForceKg;
        DeadzoneLow = value.DeadzoneLowPct;
        DeadzoneHigh = value.DeadzoneHighPct;
    }

    [RelayCommand]
    private void NewProfile()
    {
        var profile = new BrakeProfile();
        if (Wheelbase.Connected && Wheelbase.Pedals.Length > 0 && Wheelbase.Pedals != "None")
            profile.PedalsModel = Wheelbase.Pedals;
        Profiles.Add(profile);
        SelectedProfile = profile;
    }

    [RelayCommand]
    private void SaveProfile()
    {
        if (SelectedProfile == null) return;
        SelectedProfile.Name = EditName;
        SelectedProfile.Manufacturer = EditManufacturer;
        SelectedProfile.PedalsModel = EditPedalsModel;
        SelectedProfile.Curve = EditCurve;
        SelectedProfile.Notes = EditNotes;
        SelectedProfile.BrakeForce = Brf;
        SelectedProfile.BrakeLevelIndicator = Bli;
        SelectedProfile.MaxForceKg = MaxForceKg;
        SelectedProfile.DeadzoneLowPct = DeadzoneLow;
        SelectedProfile.DeadzoneHighPct = DeadzoneHigh;
        _profileService.Upsert(SelectedProfile);
        var keep = SelectedProfile;
        ReloadProfiles();
        SelectedProfile = Profiles.FirstOrDefault(p => p.Id == keep.Id);
        StatusMessage = $"Saved '{keep.Name}'.";
    }

    [RelayCommand]
    private void DeleteProfile()
    {
        if (SelectedProfile == null) return;
        _profileService.Delete(SelectedProfile.Id);
        ReloadProfiles();
        SelectedProfile = null;
        StatusMessage = "Brake profile deleted.";
    }

    /// <summary>Reads BRF/BLI from a connected Fanatec base into the editor.</summary>
    [RelayCommand]
    private async Task ReadFromBaseAsync()
    {
        IsBusy = true;
        try
        {
            var tuning = await Task.Run(_fanatec.ReadTuning);
            if (tuning == null)
            {
                StatusMessage = "Could not read from the base — is a Fanatec wheel base connected?";
                return;
            }
            Brf = tuning.Brf;
            Bli = tuning.Bli;
            StatusMessage = "Read BRF/BLI from the base.";
        }
        finally
        {
            IsBusy = false;
        }
    }

    [RelayCommand]
    private async Task ApplyToBaseAsync()
    {
        IsBusy = true;
        try
        {
            var error = await Task.Run(() => _fanatec.ApplyBrakeSettings(Brf, Bli));
            StatusMessage = error
                ?? $"Brake settings sent (BRF {Brf}, BLI {BliDisplay}). Fanatec marks these read-only in Auto Setup — verify on the wheel display.";
        }
        finally
        {
            IsBusy = false;
        }
    }
}
