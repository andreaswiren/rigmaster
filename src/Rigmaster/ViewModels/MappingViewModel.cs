using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rigmaster.Models;
using Rigmaster.Services;

namespace Rigmaster.ViewModels;

/// <summary>
/// Mapping section: bind FFB + brake profiles to car / track / weather
/// combinations, pick default profiles as the fallback, and push a mapping's
/// setup to the hardware in one click.
/// </summary>
public partial class MappingViewModel : ObservableObject
{
    private readonly MappingService _mappingService;
    private readonly ProfileService _profileService;
    private readonly BrakeProfileService _brakeProfileService;
    private readonly ConfigurationService _configService;
    private readonly FanatecService _fanatec;
    private readonly TrackCatalogService _trackCatalog;
    private readonly CarCatalogService _carCatalog;
    private readonly RigProfileService _rigProfiles;

    public ObservableCollection<ProfileMapping> Mappings { get; } = new();
    public ObservableCollection<FfbProfile> FfbOptions { get; } = new();
    public ObservableCollection<BrakeProfile> BrakeOptions { get; } = new();
    public ObservableCollection<RigProfile> ShifterOptions { get; } = new();
    public ObservableCollection<RigProfile> BeltOptions { get; } = new();
    public ObservableCollection<RigProfile> MotionOptions { get; } = new();
    public ObservableCollection<string> CarOptions { get; } = new();
    public ObservableCollection<string> TrackOptions { get; } = new();

    public string[] SimOptions { get; } = { "", "iRacing", "Le Mans Ultimate" };
    public string[] WeatherOptions => WeatherConditions.All;

    [ObservableProperty] private Guid _defaultFfbProfileId;
    [ObservableProperty] private Guid _defaultBrakeProfileId;
    [ObservableProperty] private string _statusMessage = "";
    [ObservableProperty] private bool _isBusy;

    public MappingViewModel(
        MappingService mappingService,
        ProfileService profileService,
        BrakeProfileService brakeProfileService,
        ConfigurationService configService,
        FanatecService fanatec,
        TrackCatalogService trackCatalog,
        CarCatalogService carCatalog,
        RigProfileService rigProfiles)
    {
        _mappingService = mappingService;
        _profileService = profileService;
        _brakeProfileService = brakeProfileService;
        _configService = configService;
        _fanatec = fanatec;
        _trackCatalog = trackCatalog;
        _carCatalog = carCatalog;
        _rigProfiles = rigProfiles;
        Reload();
    }

    /// <summary>Refreshes profile/car/track option lists and the mapping rows.</summary>
    public void Reload()
    {
        FfbOptions.Clear();
        foreach (var profile in _profileService.Profiles.OrderBy(p => p.Name))
            FfbOptions.Add(profile);

        BrakeOptions.Clear();
        foreach (var profile in _brakeProfileService.Profiles.OrderBy(p => p.Name))
            BrakeOptions.Add(profile);

        ShifterOptions.Clear();
        foreach (var profile in _rigProfiles.GetByCategory("Shifter"))
            ShifterOptions.Add(profile);
        BeltOptions.Clear();
        foreach (var profile in _rigProfiles.GetByCategory("Belt tensioner"))
            BeltOptions.Add(profile);
        MotionOptions.Clear();
        foreach (var profile in _rigProfiles.GetByCategory("Motion"))
            MotionOptions.Add(profile);

        TrackOptions.Clear();
        foreach (var track in _trackCatalog.GetTracks("iRacing").Concat(_trackCatalog.GetTracks("Le Mans Ultimate"))
                     .Select(t => t.Name).Distinct().OrderBy(n => n))
            TrackOptions.Add(track);

        Mappings.Clear();
        foreach (var mapping in _mappingService.Mappings)
            Mappings.Add(mapping);

        DefaultFfbProfileId = _configService.Settings.Profiles.DefaultFfbProfileId;
        DefaultBrakeProfileId = _configService.Settings.Profiles.DefaultBrakeProfileId;

        CarOptions.Clear();
        foreach (var car in _carCatalog.GetCars("iRacing").Concat(_carCatalog.GetCars("Le Mans Ultimate"))
                     .Select(c => c.Name).Distinct().OrderBy(n => n))
            CarOptions.Add(car);
    }

    [RelayCommand]
    private void AddMapping() => Mappings.Add(new ProfileMapping
    {
        FfbProfileId = DefaultFfbProfileId,
        BrakeProfileId = DefaultBrakeProfileId,
    });

    [RelayCommand]
    private void RemoveMapping(ProfileMapping mapping) => Mappings.Remove(mapping);

    [RelayCommand]
    private void SaveAll()
    {
        _mappingService.Save(Mappings);
        _configService.Settings.Profiles.DefaultFfbProfileId = DefaultFfbProfileId;
        _configService.Settings.Profiles.DefaultBrakeProfileId = DefaultBrakeProfileId;
        _configService.Save();
        StatusMessage = $"Saved {Mappings.Count} mapping(s) and defaults.";
    }

    /// <summary>Pushes a mapping's FFB + brake profile to the wheel base.</summary>
    [RelayCommand]
    private async Task ApplyMappingAsync(ProfileMapping mapping)
    {
        await ApplyProfilesAsync(
            _profileService.Profiles.FirstOrDefault(p => p.Id == mapping.FfbProfileId),
            _brakeProfileService.Profiles.FirstOrDefault(p => p.Id == mapping.BrakeProfileId));

        // Rig profiles are reference setups — remind which ones this mapping calls for.
        var rigNames = new[] { mapping.ShifterProfileId, mapping.BeltProfileId, mapping.MotionProfileId }
            .Select(id => _rigProfiles.Profiles.FirstOrDefault(p => p.Id == id))
            .Where(p => p != null)
            .Select(p => $"{p!.Category}: {p.Name}")
            .ToList();
        if (rigNames.Count > 0)
            StatusMessage += $" Rig setup for this combo → {string.Join(", ", rigNames)} (see section pages for the settings).";
    }

    /// <summary>Pushes the default profiles to the wheel base.</summary>
    [RelayCommand]
    private async Task ApplyDefaultsAsync()
    {
        await ApplyProfilesAsync(
            _profileService.Profiles.FirstOrDefault(p => p.Id == DefaultFfbProfileId),
            _brakeProfileService.Profiles.FirstOrDefault(p => p.Id == DefaultBrakeProfileId));
    }

    private async Task ApplyProfilesAsync(FfbProfile? ffb, BrakeProfile? brake)
    {
        if (ffb == null && brake == null)
        {
            StatusMessage = "Nothing to apply — pick profiles first.";
            return;
        }

        IsBusy = true;
        try
        {
            var messages = new List<string>();
            var wheelbase = await Task.Run(_fanatec.Refresh);

            if (ffb != null)
            {
                if (!ffb.IsFanatec)
                {
                    messages.Add($"FFB '{ffb.Name}' is a {ffb.Manufacturer} reference profile (not SDK-applied).");
                }
                else if (!wheelbase.Connected)
                {
                    messages.Add("No Fanatec base connected — FFB not applied.");
                }
                else
                {
                    var tuning = ffb.Tuning.Clone();
                    if (wheelbase.MaxTorqueNm > 0 && Math.Abs(ffb.DesignTorqueNm - wheelbase.MaxTorqueNm) > 0.1)
                        tuning.Ff = ffb.ScaledFfFor(wheelbase.MaxTorqueNm);
                    var error = await Task.Run(() => _fanatec.ApplyTuning(tuning));
                    messages.Add(error ?? $"FFB '{ffb.Name}' applied ({tuning.Ff}% FF).");
                }
            }

            if (brake != null)
            {
                if (!brake.IsFanatec)
                {
                    messages.Add($"Brake '{brake.Name}' is a {brake.Manufacturer} reference profile (set in vendor software).");
                }
                else if (!wheelbase.Connected)
                {
                    messages.Add("No Fanatec base connected — brakes not applied.");
                }
                else
                {
                    var error = await Task.Run(() =>
                        _fanatec.ApplyBrakeSettings(brake.BrakeForce, brake.BrakeLevelIndicator));
                    messages.Add(error ?? $"Brake '{brake.Name}' applied (BRF {brake.BrakeForce}).");
                }
            }

            StatusMessage = string.Join(" ", messages);
        }
        finally
        {
            IsBusy = false;
        }
    }
}
