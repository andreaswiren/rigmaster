using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rigmaster.Models;
using Rigmaster.Services;

namespace Rigmaster.ViewModels;

public partial class ProfilesViewModel : ObservableObject
{
    private readonly FanatecService _fanatec;
    private readonly ProfileService _profileService;
    private readonly ConfigurationService _configService;

    [ObservableProperty] private WheelbaseInfo _wheelbase = new();
    [ObservableProperty] private FfbProfile? _selectedProfile;
    [ObservableProperty] private string _statusMessage = "";
    [ObservableProperty] private bool _isBusy;

    // Editor fields mirror the selected profile so sliders can two-way bind.
    [ObservableProperty] private string _editName = "";
    [ObservableProperty] private string _editManufacturer = "Fanatec";
    [ObservableProperty] private string _editNotes = "";
    [ObservableProperty] private int _sen;
    [ObservableProperty] private int _ff = 50;
    [ObservableProperty] private int _ffs;
    [ObservableProperty] private int _ndp = 25;
    [ObservableProperty] private int _nfr;
    [ObservableProperty] private int _nin;
    [ObservableProperty] private int _intFilter = 6;
    [ObservableProperty] private int _fei = 80;
    [ObservableProperty] private int _forVal = 100;
    [ObservableProperty] private int _spr = 100;
    [ObservableProperty] private int _dpr = 100;
    [ObservableProperty] private int _sho = 100;
    [ObservableProperty] private int _ful;

    public ObservableCollection<FfbProfile> Profiles { get; } = new();
    public IReadOnlyList<BumpPresets.Preset> Presets => BumpPresets.All;

    /// <summary>Configurable in section settings — any manufacturer can be added.</summary>
    public string[] ManufacturerOptions =>
        _configService.Settings.Profiles.FfbManufacturers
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

    /// <summary>Hardware read/apply is only available for Fanatec bases (SDK).</summary>
    public bool IsFanatecSelected =>
        EditManufacturer.Equals("Fanatec", StringComparison.OrdinalIgnoreCase);

    public ProfilesViewModel(FanatecService fanatec, ProfileService profileService, ConfigurationService configService)
    {
        _fanatec = fanatec;
        _profileService = profileService;
        _configService = configService;
        ReloadProfiles();
    }

    // --- Derived, measurable metrics shown live in the editor -------------

    public double EditorTargetTorque => Math.Round(BaseTorqueOrDesign() * Ff / 100.0, 1);

    public int EditorBumpSharpness => BuildTuning() is var t
        ? new FfbProfile { Tuning = t }.BumpSharpness : 0;

    public int EditorBumpAbsorption => new FfbProfile { Tuning = BuildTuning() }.BumpAbsorption;

    public int EditorSteeringWeight => new FfbProfile { Tuning = BuildTuning() }.SteeringWeight;

    public string SenDisplay => Sen <= 0 ? "AUTO" : $"{Sen}°";

    private double BaseTorqueOrDesign() =>
        Wheelbase.Connected && Wheelbase.MaxTorqueNm > 0 ? Wheelbase.MaxTorqueNm
        : SelectedProfile?.DesignTorqueNm ?? 8.0;

    partial void OnFfChanged(int value) => NotifyMetrics();
    partial void OnFeiChanged(int value) => NotifyMetrics();
    partial void OnIntFilterChanged(int value) => NotifyMetrics();
    partial void OnNdpChanged(int value) => NotifyMetrics();
    partial void OnNfrChanged(int value) => NotifyMetrics();
    partial void OnNinChanged(int value) => NotifyMetrics();
    partial void OnSenChanged(int value) => OnPropertyChanged(nameof(SenDisplay));
    partial void OnEditManufacturerChanged(string value) => OnPropertyChanged(nameof(IsFanatecSelected));

    private void NotifyMetrics()
    {
        OnPropertyChanged(nameof(EditorTargetTorque));
        OnPropertyChanged(nameof(EditorBumpSharpness));
        OnPropertyChanged(nameof(EditorBumpAbsorption));
        OnPropertyChanged(nameof(EditorSteeringWeight));
    }

    // --- Wheelbase -------------------------------------------------------

    [RelayCommand]
    public async Task RefreshWheelbaseAsync()
    {
        IsBusy = true;
        try
        {
            Wheelbase = await Task.Run(_fanatec.Refresh);
            StatusMessage = Wheelbase.Connected
                ? $"Connected: {Wheelbase.BaseModel} ({Wheelbase.MaxTorqueNm:0.#} Nm)"
                : "No Fanatec wheel base detected.";
            NotifyMetrics();
        }
        finally
        {
            IsBusy = false;
        }
    }

    [RelayCommand]
    private async Task ReadFromWheelAsync()
    {
        IsBusy = true;
        try
        {
            var tuning = await Task.Run(_fanatec.ReadTuning);
            if (tuning == null)
            {
                StatusMessage = "Could not read tuning menu from the base.";
                return;
            }
            LoadTuningIntoEditor(tuning);
            StatusMessage = "Read current Auto Setup values from the base.";
        }
        finally
        {
            IsBusy = false;
        }
    }

    [RelayCommand]
    private async Task ApplyToWheelAsync()
    {
        if (!IsFanatecSelected)
        {
            StatusMessage = $"{EditManufacturer} bases can't be set via the Fanatec SDK — " +
                            "use this profile as a reference in the vendor's own software.";
            return;
        }

        IsBusy = true;
        try
        {
            var tuning = BuildTuning();

            // Torque-match: if the profile was tuned on a different base,
            // rescale FF so the absolute Nm at the rim stays the same.
            if (SelectedProfile != null && Wheelbase.Connected && Wheelbase.MaxTorqueNm > 0 &&
                Math.Abs(SelectedProfile.DesignTorqueNm - Wheelbase.MaxTorqueNm) > 0.1)
            {
                tuning.Ff = SelectedProfile.ScaledFfFor(Wheelbase.MaxTorqueNm);
            }

            var error = await Task.Run(() => _fanatec.ApplyTuning(tuning));
            StatusMessage = error ?? $"Applied to base — FF {tuning.Ff}% ≈ {EditorTargetTorque:0.#} Nm at the rim.";
        }
        finally
        {
            IsBusy = false;
        }
    }

    // --- Profiles --------------------------------------------------------

    public void ReloadProfiles()
    {
        var defaultId = _configService.Settings.Profiles.DefaultFfbProfileId;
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
        _configService.Settings.Profiles.DefaultFfbProfileId = SelectedProfile.Id;
        _configService.Save();
        var keep = SelectedProfile;
        ReloadProfiles();
        SelectedProfile = Profiles.FirstOrDefault(p => p.Id == keep.Id);
        StatusMessage = $"'{keep.Name}' is now the default FFB profile.";
    }

    partial void OnSelectedProfileChanged(FfbProfile? value)
    {
        if (value == null) return;
        EditName = value.Name;
        EditManufacturer = value.Manufacturer;
        EditNotes = value.Notes;
        LoadTuningIntoEditor(value.Tuning);
    }

    [RelayCommand]
    private void NewProfile()
    {
        var profile = new FfbProfile
        {
            Name = "New profile",
            DesignTorqueNm = Wheelbase.Connected && Wheelbase.MaxTorqueNm > 0 ? Wheelbase.MaxTorqueNm : 8.0,
        };
        Profiles.Add(profile);
        SelectedProfile = profile;
    }

    /// <summary>
    /// Pre-named profile creation from the Cars page. The car binding itself
    /// is done on the Mapping page once the profile is saved.
    /// </summary>
    public void NewProfileForCar(CarInfo car)
    {
        var profile = new FfbProfile
        {
            Name = car.Name,
            DesignTorqueNm = Wheelbase.Connected && Wheelbase.MaxTorqueNm > 0 ? Wheelbase.MaxTorqueNm : 8.0,
        };
        Profiles.Add(profile);
        SelectedProfile = profile;
        StatusMessage = $"Profile '{car.Name}' created — save it, then bind it to the car on the Mapping page.";
    }

    [RelayCommand]
    private void SaveProfile()
    {
        if (SelectedProfile == null) return;
        SelectedProfile.Name = EditName;
        SelectedProfile.Manufacturer = EditManufacturer;
        SelectedProfile.Notes = EditNotes;
        SelectedProfile.Tuning = BuildTuning();
        if (Wheelbase.Connected && Wheelbase.MaxTorqueNm > 0)
            SelectedProfile.DesignTorqueNm = Wheelbase.MaxTorqueNm;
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
        StatusMessage = "Profile deleted.";
    }

    [RelayCommand]
    private void ApplyPreset(BumpPresets.Preset preset)
    {
        var tuning = preset.Build(BaseTorqueOrDesign());
        LoadTuningIntoEditor(tuning);
        StatusMessage = $"Preset '{preset.Name}' loaded — tuned for {BaseTorqueOrDesign():0.#} Nm.";
    }

    private void LoadTuningIntoEditor(TuningSetup t)
    {
        Sen = t.SenDegrees;
        Ff = t.Ff;
        Ffs = t.Ffs;
        Ndp = t.Ndp;
        Nfr = t.Nfr;
        Nin = t.Nin;
        IntFilter = t.Int;
        Fei = t.Fei;
        ForVal = t.For;
        Spr = t.Spr;
        Dpr = t.Dpr;
        Sho = t.Sho;
        Ful = t.Ful;
        NotifyMetrics();
    }

    private TuningSetup BuildTuning() => new()
    {
        SenDegrees = Sen,
        Ff = Ff,
        Ffs = Ffs,
        Ndp = Ndp,
        Nfr = Nfr,
        Nin = Nin,
        Int = IntFilter,
        Fei = Fei,
        For = ForVal,
        Spr = Spr,
        Dpr = Dpr,
        Sho = Sho,
        Ful = Ful,
        // Brake values live in brake profiles now; keep whatever the profile had.
        Brf = SelectedProfile?.Tuning.Brf ?? 50,
        Bli = SelectedProfile?.Tuning.Bli ?? 101,
    };
}
