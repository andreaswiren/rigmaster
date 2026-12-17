///////////////////////////////////////////////////////////////////////////////
// FanatecBridge.cpp
//
// Flat C export surface over the Fanatec SDK C++ interfaces so the Rigmaster
// .NET app can P/Invoke it. Holds a single wheel-base connection at a time.
///////////////////////////////////////////////////////////////////////////////
#define __WINDOWS__
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include "FanatecSdkPublicWindows.h"

#define FSB_API extern "C" __declspec(dllexport)

#define FSB_ERROR_NO_WHEEL_FOUND   -1000
#define FSB_ERROR_NOT_CONNECTED    -1001

static IFSDevice* g_pDevice = nullptr;
static IFSCmdWheelTuningMenu* g_pTuningMenu = nullptr;
static IFSCmdWheel* g_pWheel = nullptr;

// Flattened device info marshalled to C#. Keep layout in sync with
// FanatecInterop.NativeDeviceInfo (Pack = 1).
#pragma pack(push, 1)
struct FsbDeviceInfo
{
    wchar_t Name[512];
    unsigned short ProductId;
    int DeviceType;
    int WheelType;
    int BaseType;
    int SteeringWheelType;
    int PedalsType;
    unsigned short FirmwareMajor;
    unsigned short FirmwareMinor;
    unsigned short FirmwarePatch;
    unsigned short FirmwareRevision;
    unsigned short TorqueLevel;       // WheelBaseTorqueLevel from FS_WHEEL_EXT_INFO
    int BoostKitConnected;
    int FullForceSupported;
    float MaxTorqueNm;                // from IFSCmdWheel::GetMaxTorque()
};
#pragma pack(pop)

static void ReleaseAll()
{
    if (g_pTuningMenu) { g_pTuningMenu->Destroy(); g_pTuningMenu = nullptr; }
    if (g_pWheel)      { g_pWheel->Destroy();      g_pWheel = nullptr; }
    if (g_pDevice)     { g_pDevice->Release();     g_pDevice = nullptr; }
}

// Finds the first connected wheel base and opens the tuning-menu and wheel
// interfaces. Returns FS_ERROR_SUCCESS or a negative error code.
FSB_API int Fsb_Connect()
{
    ReleaseAll();

    for (int i = 0; i < 16; i++)
    {
        int rc = 0;
        IFSDevice* pDevice = FSDeviceEnumerator::EnumerateInstance(i, &rc);
        if (pDevice == nullptr)
            continue;

        FS_DEVICE_INFO info = {};
        if (pDevice->GetDeviceInfo(&info) && info.Type == FS_DEVICE_WHEEL)
        {
            g_pDevice = pDevice;
            break;
        }
        pDevice->Release();
    }

    if (g_pDevice == nullptr)
        return FSB_ERROR_NO_WHEEL_FOUND;

    int rc = g_pDevice->QueryInterface(FS_INTERFACETYPE_TUNING_MENU, (void**)&g_pTuningMenu);
    if (rc != FS_ERROR_SUCCESS)
        g_pTuningMenu = nullptr;

    rc = g_pDevice->QueryInterface(FS_INTERFACETYPE_WHEEL, (void**)&g_pWheel);
    if (rc != FS_ERROR_SUCCESS)
        g_pWheel = nullptr;

    return FS_ERROR_SUCCESS;
}

FSB_API void Fsb_Disconnect()
{
    ReleaseAll();
}

FSB_API int Fsb_IsConnected()
{
    return g_pDevice != nullptr ? 1 : 0;
}

FSB_API int Fsb_GetDeviceInfo(FsbDeviceInfo* pOut)
{
    if (pOut == nullptr)
        return FS_ERROR_INVALID_PARAMETER;
    if (g_pDevice == nullptr)
        return FSB_ERROR_NOT_CONNECTED;

    FS_DEVICE_INFO info = {};
    if (!g_pDevice->GetDeviceInfo(&info))
        return FS_ERROR_UNKNOWN;

    ZeroMemory(pOut, sizeof(*pOut));
    wcsncpy_s(pOut->Name, info.Name, _TRUNCATE);
    pOut->ProductId = info.ProductId;
    pOut->DeviceType = (int)info.Type;
    pOut->FirmwareMajor = info.FirmwareVersion.Major;
    pOut->FirmwareMinor = info.FirmwareVersion.Minor;
    pOut->FirmwarePatch = info.FirmwareVersion.Patch;
    pOut->FirmwareRevision = info.FirmwareVersion.Revision;

    if (info.Type == FS_DEVICE_WHEEL)
    {
        pOut->WheelType = (int)info.Wheel.WheelType;
        pOut->BaseType = (int)info.Wheel.BaseType;
        pOut->SteeringWheelType = (int)info.Wheel.SteeringWheelType;
        pOut->PedalsType = (int)info.Wheel.WheelBasePedalsType;
        pOut->TorqueLevel = info.Wheel.WheelExtInfo.WheelBaseTorqueLevel;
        pOut->BoostKitConnected = info.Wheel.WheelExtInfo.bWheelBaseBoostKitConnected ? 1 : 0;
        pOut->FullForceSupported = info.Wheel.WheelExtInfo.bFullForceSupported ? 1 : 0;
    }

    pOut->MaxTorqueNm = g_pWheel != nullptr ? g_pWheel->GetMaxTorque() : 0.0f;
    return FS_ERROR_SUCCESS;
}

FSB_API int Fsb_IsAutoSetupAvailable()
{
    if (g_pTuningMenu == nullptr)
        return 0;
    int rc = 0;
    return g_pTuningMenu->IsAutoSetupAvailable(&rc) ? 1 : 0;
}

FSB_API int Fsb_IsAutoSetupActive()
{
    if (g_pTuningMenu == nullptr)
        return 0;
    return g_pTuningMenu->IsAutoSetupActive() ? 1 : 0;
}

// Reads the 64-byte Automatic Setup tuning block.
FSB_API int Fsb_TuningGet(unsigned char raw[64])
{
    if (raw == nullptr)
        return FS_ERROR_INVALID_PARAMETER;
    if (g_pTuningMenu == nullptr)
        return FSB_ERROR_NOT_CONNECTED;

    FS_WHEEL_TUNING_MENU_DATA data = {};
    int rc = g_pTuningMenu->AutoSetupDataGet(&data);
    if (rc == FS_ERROR_SUCCESS)
        memcpy(raw, data.Raw, 64);
    return rc;
}

// Writes the full 64-byte Automatic Setup tuning block.
FSB_API int Fsb_TuningSet(const unsigned char raw[64])
{
    if (raw == nullptr)
        return FS_ERROR_INVALID_PARAMETER;
    if (g_pTuningMenu == nullptr)
        return FSB_ERROR_NOT_CONNECTED;

    FS_WHEEL_TUNING_MENU_DATA data = {};
    memcpy(data.Raw, raw, 64);
    return g_pTuningMenu->AutoSetupDataSet(&data);
}

FSB_API int Fsb_TuningSetParam(int tmParam, int value)
{
    if (g_pTuningMenu == nullptr)
        return FSB_ERROR_NOT_CONNECTED;
    return g_pTuningMenu->AutoSetupDataSet((FS_TM_PARAM)tmParam, value);
}

FSB_API int Fsb_TuningSetDefaults()
{
    if (g_pTuningMenu == nullptr)
        return FSB_ERROR_NOT_CONNECTED;
    return g_pTuningMenu->AutoSetupDefaultSet();
}

FSB_API float Fsb_GetMaxTorque()
{
    return g_pWheel != nullptr ? g_pWheel->GetMaxTorque() : 0.0f;
}

BOOL APIENTRY DllMain(HMODULE, DWORD reason, LPVOID)
{
    if (reason == DLL_PROCESS_DETACH)
        ReleaseAll();
    return TRUE;
}
