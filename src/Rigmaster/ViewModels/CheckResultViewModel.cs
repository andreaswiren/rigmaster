using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Rigmaster.Models;

namespace Rigmaster.ViewModels;

/// <summary>Display wrapper around a CheckResult with an executable fix command.</summary>
public partial class CheckResultViewModel : ObservableObject
{
    private readonly CheckResult _result;
    private readonly Func<Task>? _afterFix;

    public CheckResultViewModel(CheckResult result, Func<Task>? afterFix = null)
    {
        _result = result;
        _afterFix = afterFix;
    }

    public string Name => _result.Name;
    public string Message => _result.Message;
    public string Details => _result.Details;
    public CheckStatus Status => _result.Status;
    public CheckCategory Category => _result.Category;
    public bool CanFix => _result.CanFix;
    public string FixLabel => _result.FixLabel;

    public string StatusGlyph => _result.Status switch
    {
        CheckStatus.OK => "●",
        CheckStatus.Warning => "▲",
        CheckStatus.Error => "■",
        _ => "○",
    };

    [RelayCommand]
    private async Task FixAsync()
    {
        try
        {
            _result.FixAction?.Invoke();
            if (_afterFix != null)
                await _afterFix();
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Fix failed: {ex.Message}");
        }
    }
}
