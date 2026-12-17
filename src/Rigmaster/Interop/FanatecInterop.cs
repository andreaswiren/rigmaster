using System.Runtime.InteropServices;

namespace Rigmaster.Interop;

/// <summary>
/// P/Invoke surface of RigmasterFanatec.dll (the native bridge over the
/// Fanatec SDK static library).
/// </summary>
internal static class FanatecInterop
{
    private const string Dll = "RigmasterFanatec.dll";

    public const int FsErrorSuccess = 0;
    public const int FsbErrorNoWheelFound = -1000;
    public const int FsbErrorNotConnected = -1001;

    // FS_TM_PARAM values from FanatecSdkPublicTuningMenu.h
    public enum TmParam
    {
        Sen = 0x01,
        Ff = 0x02,
        Sho = 0x03,
        Ffs = 0x05,
        Dri = 0x07,
        For = 0x08,
        Spr = 0x09,
        Dpr = 0x0A,
        Ndp = 0x0B,
        Nfr = 0x0C,
        Fei = 0x0F,
        Mps = 0x10,
        Int = 0x12,
        Nin = 0x13,
        Ful = 0x14,
        Bil = 0x15,
        Rot = 0x16,
    }

    // Keep layout in sync with FsbDeviceInfo in FanatecBridge.cpp.
    [StructLayout(LayoutKind.Sequential, Pack = 1, CharSet = CharSet.Unicode)]
    public struct NativeDeviceInfo
    {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 512)]
        public string Name;
        public ushort ProductId;
        public int DeviceType;
        public int WheelType;
        public int BaseType;
        public int SteeringWheelType;
        public int PedalsType;
        public ushort FirmwareMajor;
        public ushort FirmwareMinor;
        public ushort FirmwarePatch;
        public ushort FirmwareRevision;
        public ushort TorqueLevel;
        public int BoostKitConnected;
        public int FullForceSupported;
        public float MaxTorqueNm;
    }

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern int Fsb_Connect();

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern void Fsb_Disconnect();

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern int Fsb_IsConnected();

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern int Fsb_GetDeviceInfo(out NativeDeviceInfo info);

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern int Fsb_IsAutoSetupAvailable();

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern int Fsb_IsAutoSetupActive();

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern int Fsb_TuningGet([Out] byte[] raw64);

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern int Fsb_TuningSet([In] byte[] raw64);

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern int Fsb_TuningSetParam(int tmParam, int value);

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern int Fsb_TuningSetDefaults();

    [DllImport(Dll, CallingConvention = CallingConvention.Cdecl)]
    public static extern float Fsb_GetMaxTorque();
}
