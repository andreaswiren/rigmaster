using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rigmaster.Models;
using Rigmaster.Services;

namespace Rigmaster.ViewModels;

public partial class TracksViewModel : ObservableObject
{
    private readonly IRacingService _iracing;
    private readonly LmuService _lmu;
    private readonly TrackCatalogService _catalog;

    private List<TrackInfo> _iracingAll = new();
    private List<TrackInfo> _lmuAll = new();

    public ObservableCollection<TrackInfo> IRacingTracks { get; } = new();
    public ObservableCollection<TrackInfo> LmuTracks { get; } = new();

    [ObservableProperty] private bool _isBusy;
    [ObservableProperty] private string _iracingStatus = "";
    [ObservableProperty] private string _lmuStatus = "";
    [ObservableProperty] private string _iracingFilter = "";
    [ObservableProperty] private string _lmuFilter = "";

    public TracksViewModel(IRacingService iracing, LmuService lmu, TrackCatalogService catalog)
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
            // Merge live/disk discoveries into the persistent catalog —
            // this is what keeps the lists current over time.
            var iracingFound = await Task.Run(_iracing.GetInstalledTracks);
            _catalog.Merge("iRacing", iracingFound);
            _iracingAll = _catalog.GetTracks("iRacing");

            var lmuFound = await _lmu.GetTracksAsync();
            _catalog.Merge("Le Mans Ultimate", lmuFound);
            _lmuAll = _catalog.GetTracks("Le Mans Ultimate");

            ApplyFilters();

            IracingStatus = BuildStatus(_iracingAll, iracingFound.Count > 0, "install iRacing content to mark tracks as installed");
            LmuStatus = BuildStatus(_lmuAll, lmuFound.Any(t => t.Source == "rest"), "start LMU once to sync the official list");
        }
        finally
        {
            IsBusy = false;
        }
    }

    private static string BuildStatus(List<TrackInfo> all, bool liveData, string hint)
    {
        var installed = all.Count(t => t.Installed);
        return liveData
            ? $"{all.Count} tracks, {installed} installed — synced"
            : $"{all.Count} tracks in catalog, {installed} installed ({hint})";
    }

    partial void OnIracingFilterChanged(string value) => ApplyFilters();
    partial void OnLmuFilterChanged(string value) => ApplyFilters();

    private void ApplyFilters()
    {
        Fill(IRacingTracks, _iracingAll, IracingFilter);
        Fill(LmuTracks, _lmuAll, LmuFilter);
    }

    private static void Fill(ObservableCollection<TrackInfo> target, List<TrackInfo> source, string filter)
    {
        target.Clear();
        foreach (var track in source)
        {
            if (filter.Length == 0 || track.Name.Contains(filter, StringComparison.OrdinalIgnoreCase))
                target.Add(track);
        }
    }
}
