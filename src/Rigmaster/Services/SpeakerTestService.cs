using System.IO;
using System.Speech.Synthesis;
using NAudio.CoreAudioApi;
using NAudio.Wave;
using NAudio.Wave.SampleProviders;

namespace Rigmaster.Services;

/// <summary>
/// Surround-sound speaker verification and bass-shaker test signals.
///
/// Surround sweep: for every channel of the selected output device, speaks
/// the speaker's name ("Front left", "Center", …) followed by a humming tone,
/// routed exclusively to that channel — so a mis-wired or dead speaker is
/// obvious immediately.
///
/// Shaker test: a low-frequency burst pattern resembling riding a kerb,
/// played to the bass-shaker output device (the same device SimHub ShakeIt
/// drives), which verifies amp + shaker + routing end-to-end.
/// </summary>
public class SpeakerTestService
{
    // Standard WAVEFORMATEXTENSIBLE channel order.
    private static readonly string[] ChannelNames =
    {
        "Front left", "Front right", "Center", "Subwoofer",
        "Rear left", "Rear right", "Side left", "Side right",
    };

    private readonly object _playLock = new();

    /// <summary>
    /// Full surround sweep on the device: each channel gets a spoken name and
    /// a hum. Reports per-channel progress through <paramref name="progress"/>.
    /// </summary>
    public Task<string> RunSurroundSweepAsync(string deviceNameFragment, IProgress<string>? progress = null) =>
        // The whole operation — device lookup included — runs on one background
        // thread: MMDevice is a COM object and must not cross apartments.
        Task.Run(() =>
        {
            var device = FindDevice(deviceNameFragment);
            if (device == null)
                return $"No active output matching '{deviceNameFragment}'.";

            using (device)
            {
                // Render at the device's native mix rate so WASAPI shared mode
                // needs no resampler — resampling multichannel float streams
                // is exactly where silent playback happens.
                int rate = device.AudioClient.MixFormat.SampleRate;
                int channels = Math.Min(device.AudioClient.MixFormat.Channels, ChannelNames.Length);
                if (channels < 1)
                    return "Device reports no output channels.";

                for (int channel = 0; channel < channels; channel++)
                {
                    var name = ChannelNames[channel];
                    progress?.Report($"Testing {name} ({channel + 1}/{channels})…");

                    // The subwoofer can't reproduce speech — hum only, at LFE depth.
                    ISampleProvider source = channel == 3
                        ? Hum(45, 1.6, 0.7, rate)
                        : new ConcatenatingSampleProvider(new[] { Speech(name, rate), Hum(160, 1.2, 0.5, rate) });

                    PlayOnChannel(device, source, channel, channels);
                    Thread.Sleep(250);
                }
                return $"Surround sweep complete — {channels} channels tested on {device.FriendlyName}. " +
                       "No sound? Virtual devices (e.g. Sonar) only reach your ears via the physical output they route to.";
            }
        });

    /// <summary>
    /// Kerb-strike vibration: bursts of 42 Hz, the rhythm of riding kerb
    /// slats, on all channels of the shaker output device.
    /// </summary>
    public Task<string> RunKerbEffectAsync(string deviceNameFragment) =>
        Task.Run(() =>
        {
            var device = FindDevice(deviceNameFragment);
            if (device == null)
                return $"No active output matching '{deviceNameFragment}' — configure the shaker device in Settings.";

            using (device)
            {
                int rate = device.AudioClient.MixFormat.SampleRate;
                int channels = device.AudioClient.MixFormat.Channels;
                var burst = new BurstProvider(rate, frequency: 42, burstMs: 110, gapMs: 70, burstCount: 10, gain: 0.85f);
                var multi = new MultiplexingSampleProvider(new ISampleProvider[] { burst }, channels);
                for (int c = 0; c < channels; c++)
                    multi.ConnectInputToOutput(0, c);

                Play(device, multi);
                return $"Kerb effect played on {device.FriendlyName} ({channels} ch). If the shakers stayed silent, check amp power and SimHub's ShakeIt output device.";
            }
        });

    /// <summary>Steady low rumble for shaker level calibration.</summary>
    public Task<string> RunShakerRumbleAsync(string deviceNameFragment) =>
        Task.Run(() =>
        {
            var device = FindDevice(deviceNameFragment);
            if (device == null)
                return $"No active output matching '{deviceNameFragment}' — configure the shaker device in Settings.";

            using (device)
            {
                int rate = device.AudioClient.MixFormat.SampleRate;
                int channels = device.AudioClient.MixFormat.Channels;
                var rumble = Hum(40, 2.5, 0.8, rate);
                var multi = new MultiplexingSampleProvider(new ISampleProvider[] { rumble }, channels);
                for (int c = 0; c < channels; c++)
                    multi.ConnectInputToOutput(0, c);

                Play(device, multi);
                return $"Rumble played on {device.FriendlyName}.";
            }
        });

    // --- internals ---------------------------------------------------------
    // Everything below runs on the Task.Run thread that created the device.

    private static MMDevice? FindDevice(string nameFragment)
    {
        if (string.IsNullOrWhiteSpace(nameFragment)) return null;
        using var enumerator = new MMDeviceEnumerator();
        foreach (var device in enumerator.EnumerateAudioEndPoints(DataFlow.Render, DeviceState.Active))
        {
            if (device.FriendlyName.Contains(nameFragment, StringComparison.OrdinalIgnoreCase))
                return device;
            device.Dispose();
        }
        return null;
    }

    private void PlayOnChannel(MMDevice device, ISampleProvider monoSource, int channel, int totalChannels)
    {
        var multi = new MultiplexingSampleProvider(new[] { monoSource }, totalChannels);
        multi.ConnectInputToOutput(0, channel);
        Play(device, multi);
    }

    private void Play(MMDevice device, ISampleProvider source)
    {
        lock (_playLock)
        {
            using var output = new WasapiOut(device, AudioClientShareMode.Shared, useEventSync: true, latency: 100);
            output.Init(source);
            output.Play();
            while (output.PlaybackState == PlaybackState.Playing)
                Thread.Sleep(50);
        }
    }

    /// <summary>Spoken text as a mono sample provider at the device's mix rate.</summary>
    private static ISampleProvider Speech(string text, int sampleRate)
    {
        var stream = new MemoryStream();
        using (var synth = new SpeechSynthesizer())
        {
            synth.SetOutputToWaveStream(stream);
            synth.Rate = -1;
            synth.Speak(text);
        }
        stream.Position = 0;
        var reader = new WaveFileReader(stream);
        ISampleProvider sample = reader.ToSampleProvider();
        if (sample.WaveFormat.Channels > 1)
            sample = sample.ToMono();
        if (sample.WaveFormat.SampleRate != sampleRate)
            sample = new WdlResamplingSampleProvider(sample, sampleRate);
        return sample;
    }

    private static ISampleProvider Hum(double frequency, double seconds, double gain, int sampleRate) =>
        new SignalGenerator(sampleRate, 1) { Gain = gain, Frequency = frequency, Type = SignalGeneratorType.Sin }
            .Take(TimeSpan.FromSeconds(seconds));

    /// <summary>Mono pulsed sine — the kerb-slat rhythm.</summary>
    private sealed class BurstProvider : ISampleProvider
    {
        private readonly float _gain;
        private readonly double _frequency;
        private readonly int _sampleRate;
        private readonly int _burstSamples;
        private readonly int _gapSamples;
        private readonly int _totalSamples;
        private int _position;

        public WaveFormat WaveFormat { get; }

        public BurstProvider(int sampleRate, double frequency, int burstMs, int gapMs, int burstCount, float gain)
        {
            _sampleRate = sampleRate;
            _frequency = frequency;
            _gain = gain;
            _burstSamples = sampleRate * burstMs / 1000;
            _gapSamples = sampleRate * gapMs / 1000;
            _totalSamples = burstCount * (_burstSamples + _gapSamples);
            WaveFormat = WaveFormat.CreateIeeeFloatWaveFormat(sampleRate, 1);
        }

        public int Read(float[] buffer, int offset, int count)
        {
            int written = 0;
            while (written < count && _position < _totalSamples)
            {
                int cyclePos = _position % (_burstSamples + _gapSamples);
                if (cyclePos < _burstSamples)
                {
                    // short attack/release inside each burst to avoid clicks
                    double envelope = Math.Min(1.0, Math.Min(cyclePos, _burstSamples - cyclePos) / (_sampleRate * 0.005));
                    buffer[offset + written] = (float)(_gain * envelope *
                        Math.Sin(2 * Math.PI * _frequency * _position / _sampleRate));
                }
                else
                {
                    buffer[offset + written] = 0f;
                }
                _position++;
                written++;
            }
            return written;
        }
    }
}
