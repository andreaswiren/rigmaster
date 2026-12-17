using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rigmaster.Models;
using Rigmaster.Services;

namespace Rigmaster.ViewModels;

public partial class CarsViewModel : ObservableObject
{
    private readonly IRacingService _iracing;
    private readonly LmuService _lmu;
    private readonly CarCatalogService _catalog;

    private List<CarInfo> _iracingAll = new();
    private List<CarInfo> _lmuAll = new();

    public ObservableCollection<CarInfo> IRacingCars { get; } = new();
    public ObservableCollection<CarInfo> LmuCars { get; } = new();

    [ObservableProperty] private bool _isBusy;
    [ObservableProperty] private string _iracingStatus = "";
    [ObservableProperty] private string _lmuStatus = "";
    [ObservableProperty] private string _iracingFilter = "";
    [ObservableProperty] private string _lmuFilter = "";
    [ObservableProperty] private CarInfo? _currentCar;

    /// <summary>Raised when the user wants an FFB profile for a car.</summary>
    public event EventHandler<CarInfo>? CreateProfileRequested;

    public CarsViewModel(IRacingService iracing, LmuService lmu, CarCatalogService catalog)
    {
        _iracing = iracing;
        _lmu = lmu;
        _catalog = catalog;
    }

    [RelayCommand]
    public async Task RefreshAsync()
    {
        if (IsBusy) return;
        IsBusy = true;
        try
        {
            // Merge live/disk discoveries into the persistent full-roster catalog.
            var iracingFound = await Task.Run(_iracing.GetInstalledCars);
            _catalog.Merge("iRacing", iracingFound);
            _iracingAll = _catalog.GetCars("iRacing");

            var lmuFound = await _lmu.GetCarsAsync();
            _catalog.Merge("Le Mans Ultimate", lmuFound);
            _lmuAll = _catalog.GetCars("Le Mans Ultimate");

            ApplyFilters();

            IracingStatus = BuildStatus(_iracingAll, iracingFound.Count > 0,
                "install iRacing content to mark cars as installed");
            LmuStatus = BuildStatus(_lmuAll, lmuFound.Any(c => c.Source == "rest"),
                "start LMU once to sync the official list");

            CurrentCar = _iracingAll.FirstOrDefault(c => c.IsCurrent)
                ?? _lmuAll.FirstOrDefault(c => c.IsCurrent);
        }
        finally
        {
            IsBusy = false;
        }
    }

    private static string BuildStatus(List<CarInfo> all, bool liveData, string hint)
    {
        var installed = all.Count(c => c.Installed);
        return liveData
            ? $"{all.Count} cars, {installed} installed — synced"
            : $"{all.Count} cars in catalog, {installed} installed ({hint})";
    }

    partial void OnIracingFilterChanged(string value) => ApplyFilters();
    partial void OnLmuFilterChanged(string value) => ApplyFilters();

    private void ApplyFilters()
    {
        Fill(IRacingCars, _iracingAll, IracingFilter);
        Fill(LmuCars, _lmuAll, LmuFilter);
    }

    private static void Fill(ObservableCollection<CarInfo> target, List<CarInfo> source, string filter)
    {
        target.Clear();
        foreach (var car in source)
        {
            if (filter.Length == 0 ||
                car.Name.Contains(filter, StringComparison.OrdinalIgnoreCase) ||
                car.CarClass.Contains(filter, StringComparison.OrdinalIgnoreCase))
                target.Add(car);
        }
    }

    [RelayCommand]
    private void CreateProfile(CarInfo car) => CreateProfileRequested?.Invoke(this, car);
}
