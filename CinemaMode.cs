using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows.Forms;
using Microsoft.Win32;

namespace CinemaMode
{
    public class ManagedAppConfig
    {
        public string Name { get; set; }
        public List<string> ProcessNames { get; set; }
        public string LaunchPath { get; set; }
        public string LaunchArgs { get; set; }
        public bool ForceKillAfterGraceful { get; set; }
        public bool Enabled { get; set; }

        public ManagedAppConfig()
        {
            ProcessNames = new List<string>();
            LaunchPath = "";
            LaunchArgs = "";
            ForceKillAfterGraceful = true;
            Enabled = true;
        }
    }

    public class AppConfig
    {
        public string CinemaPlanGuid { get; set; }
        public string UltimatePerformancePlanGuid { get; set; }
        public bool TurnOffDisplayInCinemaMode { get; set; }
        public int TurnOffDisplayDelayMs { get; set; }
        public bool SleepStreamDockInCinemaMode { get; set; }
        public bool TurnOffPeripheralsRgbInCinemaMode { get; set; }
        public bool CloseOtherUserWindows { get; set; }
        public bool RestoreAppsOnExitCinemaMode { get; set; }
        public bool EnableGlobalHotkey { get; set; }
        public int HotkeyVk { get; set; }
        public bool HotkeyCtrl { get; set; }
        public bool HotkeyAlt { get; set; }
        public bool HotkeyShift { get; set; }
        public bool HotkeyWin { get; set; }
        public bool HotkeyDoubleTap { get; set; }
        public int HotkeyDoubleTapMs { get; set; }
        public bool AutoEnterCinemaOnIdle { get; set; }
        public int AutoEnterIdleMinutes { get; set; }
        public bool RequireNoOpenAppsAndLowCpu { get; set; }
        public int MaxCpuPercentForAutoIdle { get; set; }
        public bool AutoWakeOnActivity { get; set; }
        public int AutoWakeActiveSeconds { get; set; }
        public bool ManageMediaServerInCinemaMode { get; set; }
        public int MediaServerCloseDelayMinutes { get; set; }
        public string MediaServerExePath { get; set; }
        public bool ShowNotifications { get; set; }
        public List<string> ProtectedProcessPrefixes { get; set; }
        public List<ManagedAppConfig> ManagedApps { get; set; }

        public AppConfig()
        {
            CinemaPlanGuid = "ec73e9cf-5f02-4e47-bd9a-a5bc9087bef6";
            UltimatePerformancePlanGuid = "84082455-8aaa-456c-9a34-c2ace02cdd52";
            TurnOffDisplayInCinemaMode = true;
            TurnOffDisplayDelayMs = 2000;
            SleepStreamDockInCinemaMode = true;
            TurnOffPeripheralsRgbInCinemaMode = true;
            CloseOtherUserWindows = true;
            RestoreAppsOnExitCinemaMode = true;
            EnableGlobalHotkey = true;
            HotkeyVk = 0x13; // VK_PAUSE (Pause / Break)
            HotkeyCtrl = false;
            HotkeyAlt = false;
            HotkeyShift = false;
            HotkeyWin = false;
            HotkeyDoubleTap = true;
            HotkeyDoubleTapMs = 450;
            AutoEnterCinemaOnIdle = true;
            AutoEnterIdleMinutes = 5;
            RequireNoOpenAppsAndLowCpu = true;
            MaxCpuPercentForAutoIdle = 20;
            AutoWakeOnActivity = true;
            AutoWakeActiveSeconds = 10;
            ManageMediaServerInCinemaMode = true;
            MediaServerCloseDelayMinutes = 5;
            MediaServerExePath = @"C:\Program Files\Plex\Plex Media Server\Plex Media Server.exe";
            ShowNotifications = true;
            ProtectedProcessPrefixes = new List<string>();
            ManagedApps = new List<ManagedAppConfig>();
        }
    }

    public class SavedAppEntry
    {
        public string DisplayName { get; set; }
        public string ProcessName { get; set; }
        public string LaunchPath { get; set; }
        public string LaunchArgs { get; set; }
    }

    public class SavedSenseiState
    {
        public bool Saved { get; set; }
        public bool WasDynamic { get; set; }
        public byte LogoR { get; set; }
        public byte LogoG { get; set; }
        public byte LogoB { get; set; }
        public byte WheelR { get; set; }
        public byte WheelG { get; set; }
        public byte WheelB { get; set; }
    }

    public class SessionState
    {
        public string SavedAt { get; set; }
        public string PreviousPlanGuid { get; set; }
        public List<SavedAppEntry> ClosedApps { get; set; }
        public SavedSenseiState SenseiRgb { get; set; }
        public bool CorsairBlackedOut { get; set; }

        public SessionState()
        {
            ClosedApps = new List<SavedAppEntry>();
        }
    }

    internal static class NativeMethods
    {
        public const int HWND_BROADCAST = 0xFFFF;
        public const int WM_SYSCOMMAND = 0x0112;
        public const int SC_MONITORPOWER = 0xF170;
        public const int MONITOR_OFF = 2;
        public const int WM_HOTKEY = 0x0312;
        public const uint MOD_ALT = 0x0001;
        public const uint MOD_CONTROL = 0x0002;
        public const uint MOD_NOREPEAT = 0x4000;

        [DllImport("powrprof.dll", SetLastError = true)]
        public static extern uint PowerGetActiveScheme(IntPtr UserRootPowerKey, out IntPtr ActivePolicyGuid);

        [DllImport("powrprof.dll", SetLastError = true)]
        public static extern uint PowerSetActiveScheme(IntPtr UserRootPowerKey, ref Guid SchemeGuid);

        [DllImport("kernel32.dll", SetLastError = true)]
        public static extern IntPtr LocalFree(IntPtr hMem);

        [DllImport("kernel32.dll")]
        public static extern ulong GetTickCount64();

        [DllImport("user32.dll", CharSet = CharSet.Auto)]
        public static extern IntPtr SendMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);

        [DllImport("user32.dll", SetLastError = true)]
        public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);

        [DllImport("user32.dll", SetLastError = true)]
        public static extern bool RegisterHotKey(IntPtr hWnd, int id, uint fsModifiers, uint vk);

        [DllImport("user32.dll", SetLastError = true)]
        public static extern bool UnregisterHotKey(IntPtr hWnd, int id);

        [DllImport("user32.dll", CharSet = CharSet.Auto)]
        public static extern bool DestroyIcon(IntPtr handle);

        [DllImport("user32.dll")]
        public static extern bool SetForegroundWindow(IntPtr hWnd);

        public static Guid GetActivePowerScheme()
        {
            IntPtr ptr = IntPtr.Zero;
            try
            {
                if (PowerGetActiveScheme(IntPtr.Zero, out ptr) == 0 && ptr != IntPtr.Zero)
                {
                    return (Guid)Marshal.PtrToStructure(ptr, typeof(Guid));
                }
            }
            catch { }
            finally
            {
                if (ptr != IntPtr.Zero)
                {
                    LocalFree(ptr);
                }
            }
            return Guid.Empty;
        }

        public static bool SetActivePowerScheme(Guid guid)
        {
            if (guid == Guid.Empty) return false;
            try
            {
                return PowerSetActiveScheme(IntPtr.Zero, ref guid) == 0;
            }
            catch
            {
                return false;
            }
        }

        public static void TurnOffMonitors()
        {
            try
            {
                PostMessage((IntPtr)HWND_BROADCAST, WM_SYSCOMMAND, (IntPtr)SC_MONITORPOWER, (IntPtr)MONITOR_OFF);
            }
            catch { }
        }
    }

    internal class SystemActivityMonitor
    {
        [StructLayout(LayoutKind.Sequential)]
        private struct LASTINPUTINFO
        {
            public uint cbSize;
            public uint dwTime;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct FILETIME
        {
            public uint dwLowDateTime;
            public uint dwHighDateTime;
            public ulong ToUInt64() { return ((ulong)dwHighDateTime << 32) | dwLowDateTime; }
        }

        private delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

        [DllImport("user32.dll")]
        private static extern bool GetLastInputInfo(ref LASTINPUTINFO plii);

        [DllImport("shell32.dll")]
        private static extern int SHQueryUserNotificationState(out int pquns);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool GetSystemTimes(out FILETIME idleTime, out FILETIME kernelTime, out FILETIME userTime);

        [DllImport("user32.dll")]
        private static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);

        [DllImport("user32.dll")]
        private static extern bool IsWindowVisible(IntPtr hWnd);

        [DllImport("user32.dll")]
        private static extern bool IsIconic(IntPtr hWnd);

        [DllImport("user32.dll", CharSet = CharSet.Auto)]
        private static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);

        [DllImport("user32.dll")]
        private static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);

        [DllImport("dwmapi.dll")]
        private static extern int DwmGetWindowAttribute(IntPtr hwnd, int dwAttribute, out int pvAttribute, int cbAttribute);

        private ulong _prevIdle;
        private ulong _prevKernel;
        private ulong _prevUser;
        private bool _hasCpuSample;

        public static uint GetLastInputTick()
        {
            var lii = new LASTINPUTINFO { cbSize = (uint)Marshal.SizeOf(typeof(LASTINPUTINFO)) };
            return GetLastInputInfo(ref lii) ? lii.dwTime : (uint)Environment.TickCount;
        }

        public static uint GetIdleMs()
        {
            var lii = new LASTINPUTINFO { cbSize = (uint)Marshal.SizeOf(typeof(LASTINPUTINFO)) };
            if (!GetLastInputInfo(ref lii)) return 0;
            return unchecked((uint)Environment.TickCount - lii.dwTime);
        }

        public static bool IsFullscreenOrBusy()
        {
            try
            {
                int state;
                if (SHQueryUserNotificationState(out state) == 0)
                {
                    // 2 = QUNS_BUSY, 3 = QUNS_RUNNING_D3D_FULL_SCREEN, 4 = QUNS_PRESENTATION_MODE
                    if (state == 2 || state == 3 || state == 4) return true;
                }
            }
            catch { }
            return false;
        }

        public double SampleCpuPercent()
        {
            FILETIME idle, kernel, user;
            if (!GetSystemTimes(out idle, out kernel, out user)) return 0;

            ulong i = idle.ToUInt64();
            ulong k = kernel.ToUInt64();
            ulong u = user.ToUInt64();

            if (!_hasCpuSample)
            {
                _prevIdle = i; _prevKernel = k; _prevUser = u;
                _hasCpuSample = true;
                return 0;
            }

            ulong dIdle = i - _prevIdle;
            ulong dKernel = k - _prevKernel;
            ulong dUser = u - _prevUser;
            _prevIdle = i; _prevKernel = k; _prevUser = u;

            ulong total = dKernel + dUser;
            if (total == 0) return 0;
            double busy = (double)(total - dIdle) * 100.0 / (double)total;
            return Math.Max(0.0, Math.Min(100.0, busy));
        }

        [DllImport("user32.dll", CharSet = CharSet.Auto)]
        private static extern int GetClassName(IntPtr hWnd, StringBuilder lpClassName, int nMaxCount);

        public static bool SendGracefulCloseToProcess(int pid, string preferredClassName)
        {
            const uint WM_CLOSE = 0x0010;
            bool posted = false;
            EnumWindows((hWnd, lParam) =>
            {
                uint wPid;
                GetWindowThreadProcessId(hWnd, out wPid);
                if (wPid == (uint)pid)
                {
                    var cls = new StringBuilder(128);
                    GetClassName(hWnd, cls, cls.Capacity);
                    string cName = cls.ToString();
                    if (string.IsNullOrEmpty(preferredClassName) ||
                        string.Equals(cName, preferredClassName, StringComparison.OrdinalIgnoreCase))
                    {
                        if (NativeMethods.PostMessage(hWnd, WM_CLOSE, IntPtr.Zero, IntPtr.Zero))
                        {
                            posted = true;
                        }
                    }
                }
                return true;
            }, IntPtr.Zero);
            return posted;
        }

        public static bool HasActiveUserWindows(out string blockingApp)
        {
            string found = null;
            var ignoredProcs = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
            {
                "CinemaMode", "TextInputHost", "SearchHost", "ShellExperienceHost",
                "StartMenuExperienceHost", "NVIDIA Overlay", "Twinkle Tray",
                "PowerToys.QuickAccess", "Microsoft.CmdPal.UI", "qbittorrent",
                "ApplicationFrameHost", "LockApp", "SystemSettings"
            };

            var trayStartupProcs = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
            {
                "Discord", "Spotify", "steam", "VSD Craft", "Universal Control"
            };

            EnumWindows((hWnd, lParam) =>
            {
                if (!IsWindowVisible(hWnd)) return true;

                int cloaked = 0;
                try { DwmGetWindowAttribute(hWnd, 14, out cloaked, sizeof(int)); } catch { }
                if (cloaked != 0) return true;

                var sb = new StringBuilder(256);
                GetWindowText(hWnd, sb, sb.Capacity);
                string title = sb.ToString().Trim();
                if (string.IsNullOrEmpty(title)) return true;

                uint pid;
                GetWindowThreadProcessId(hWnd, out pid);
                string procName = "";
                try
                {
                    using (var pr = Process.GetProcessById((int)pid))
                    {
                        procName = pr.ProcessName;
                    }
                }
                catch { return true; }

                if (string.IsNullOrEmpty(procName)) return true;
                if (ignoredProcs.Contains(procName)) return true;
                if (trayStartupProcs.Contains(procName) && IsIconic(hWnd)) return true;
                if (string.Equals(procName, "explorer", StringComparison.OrdinalIgnoreCase) &&
                    (string.Equals(title, "Program Manager", StringComparison.OrdinalIgnoreCase) ||
                     string.Equals(title, "Windows Input Experience", StringComparison.OrdinalIgnoreCase)))
                {
                    return true;
                }

                // Real open user window (browser, game, Premiere, editor, folder, etc.)
                found = procName;
                return false;
            }, IntPtr.Zero);

            blockingApp = found;
            return found != null;
        }
    }

    internal static class StreamDockController
    {
        private const uint DIGCF_PRESENT = 0x00000002;
        private const uint DIGCF_DEVICEINTERFACE = 0x00000010;
        private const uint GENERIC_READ = 0x80000000;
        private const uint GENERIC_WRITE = 0x40000000;
        private const uint FILE_SHARE_READ = 0x00000001;
        private const uint FILE_SHARE_WRITE = 0x00000002;
        private const uint OPEN_EXISTING = 3;
        private static readonly IntPtr INVALID_HANDLE_VALUE = new IntPtr(-1);

        [StructLayout(LayoutKind.Sequential)]
        private struct SP_DEVICE_INTERFACE_DATA
        {
            public int cbSize;
            public Guid InterfaceClassGuid;
            public int Flags;
            public IntPtr Reserved;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct HIDP_CAPS
        {
            public ushort Usage;
            public ushort UsagePage;
            public ushort InputReportByteLength;
            public ushort OutputReportByteLength;
            public ushort FeatureReportByteLength;
            [MarshalAs(UnmanagedType.ByValArray, SizeConst = 17)]
            public ushort[] Reserved;
            public ushort NumberLinkCollectionNodes;
            public ushort NumberInputButtonCaps;
            public ushort NumberInputValueCaps;
            public ushort NumberInputDataIndices;
            public ushort NumberOutputButtonCaps;
            public ushort NumberOutputValueCaps;
            public ushort NumberOutputDataIndices;
            public ushort NumberFeatureButtonCaps;
            public ushort NumberFeatureValueCaps;
            public ushort NumberFeatureDataIndices;
        }

        [DllImport("hid.dll", SetLastError = true)]
        private static extern void HidD_GetHidGuid(out Guid hidGuid);

        [DllImport("hid.dll", SetLastError = true)]
        private static extern bool HidD_GetPreparsedData(IntPtr hidDeviceObject, out IntPtr preparsedData);

        [DllImport("hid.dll", SetLastError = true)]
        private static extern bool HidD_FreePreparsedData(IntPtr preparsedData);

        [DllImport("hid.dll", SetLastError = true)]
        private static extern int HidP_GetCaps(IntPtr preparsedData, out HIDP_CAPS capabilities);

        [DllImport("setupapi.dll", SetLastError = true, CharSet = CharSet.Auto)]
        private static extern IntPtr SetupDiGetClassDevs(ref Guid classGuid, string enumerator, IntPtr hwndParent, uint flags);

        [DllImport("setupapi.dll", SetLastError = true)]
        private static extern bool SetupDiEnumDeviceInterfaces(IntPtr deviceInfoSet, IntPtr deviceInfoData, ref Guid interfaceClassGuid, uint memberIndex, ref SP_DEVICE_INTERFACE_DATA deviceInterfaceData);

        [DllImport("setupapi.dll", SetLastError = true, CharSet = CharSet.Auto)]
        private static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr deviceInfoSet, ref SP_DEVICE_INTERFACE_DATA deviceInterfaceData, IntPtr deviceInterfaceDetailData, uint deviceInterfaceDetailDataSize, out uint requiredSize, IntPtr deviceInfoData);

        [DllImport("setupapi.dll", SetLastError = true)]
        private static extern bool SetupDiDestroyDeviceInfoList(IntPtr deviceInfoSet);

        [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Auto)]
        private static extern IntPtr CreateFile(string lpFileName, uint dwDesiredAccess, uint dwShareMode, IntPtr lpSecurityAttributes, uint dwCreationDisposition, uint dwFlagsAndAttributes, IntPtr hTemplateFile);

        [DllImport("hid.dll", SetLastError = true)]
        private static extern bool HidD_SetFeature(IntPtr hidDeviceObject, byte[] lpReportBuffer, uint reportBufferLength);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool WriteFile(IntPtr hFile, byte[] lpBuffer, uint nNumberOfBytesToWrite, out uint lpNumberOfBytesWritten, IntPtr lpOverlapped);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool ReadFile(IntPtr hFile, byte[] lpBuffer, uint nNumberOfBytesToRead, out uint lpNumberOfBytesRead, IntPtr lpOverlapped);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool CloseHandle(IntPtr hObject);

        private static bool FindDevicePath(out string foundPath, out int outputReportLen, Action<string> log)
        {
            foundPath = null;
            outputReportLen = 1025;

            Guid hidGuid;
            HidD_GetHidGuid(out hidGuid);

            IntPtr devInfo = SetupDiGetClassDevs(ref hidGuid, null, IntPtr.Zero, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
            if (devInfo == INVALID_HANDLE_VALUE) return false;

            try
            {
                uint index = 0;
                while (true)
                {
                    var ifData = new SP_DEVICE_INTERFACE_DATA();
                    ifData.cbSize = Marshal.SizeOf(typeof(SP_DEVICE_INTERFACE_DATA));
                    if (!SetupDiEnumDeviceInterfaces(devInfo, IntPtr.Zero, ref hidGuid, index, ref ifData))
                        break;
                    index++;

                    uint reqSize = 0;
                    SetupDiGetDeviceInterfaceDetail(devInfo, ref ifData, IntPtr.Zero, 0, out reqSize, IntPtr.Zero);
                    if (reqSize == 0) continue;

                    IntPtr detailBuf = Marshal.AllocHGlobal((int)reqSize);
                    try
                    {
                        Marshal.WriteInt32(detailBuf, IntPtr.Size == 8 ? 8 : 6);
                        uint dummy;
                        if (!SetupDiGetDeviceInterfaceDetail(devInfo, ref ifData, detailBuf, reqSize, out dummy, IntPtr.Zero))
                            continue;

                        string path = Marshal.PtrToStringAuto(IntPtr.Add(detailBuf, 4));
                        if (string.IsNullOrEmpty(path)) continue;

                        if (path.IndexOf("vid_5548", StringComparison.OrdinalIgnoreCase) < 0 ||
                            path.IndexOf("pid_1001", StringComparison.OrdinalIgnoreCase) < 0)
                            continue;

                        // Open briefly with access 0 (metadata query) to inspect UsagePage/OutputReportByteLength
                        IntPtr h = CreateFile(path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
                        if (h == INVALID_HANDLE_VALUE) continue;

                        try
                        {
                            IntPtr preparsed;
                            if (HidD_GetPreparsedData(h, out preparsed))
                            {
                                try
                                {
                                    HIDP_CAPS caps;
                                    if (HidP_GetCaps(preparsed, out caps) >= 0)
                                    {
                                        if (caps.UsagePage == 0xFFA0 && caps.Usage == 0x0001 && caps.OutputReportByteLength > 0)
                                        {
                                            foundPath = path;
                                            outputReportLen = caps.OutputReportByteLength;
                                            if (log != null)
                                            {
                                                log(string.Format("StreamDock HID detectado: UsagePage=0x{0:X4}, Usage={1}, OutLen={2}",
                                                    caps.UsagePage, caps.Usage, caps.OutputReportByteLength));
                                            }
                                            return true;
                                        }
                                    }
                                }
                                finally
                                {
                                    HidD_FreePreparsedData(preparsed);
                                }
                            }
                        }
                        finally
                        {
                            CloseHandle(h);
                        }
                    }
                    finally
                    {
                        Marshal.FreeHGlobal(detailBuf);
                    }
                }
            }
            catch (Exception ex)
            {
                if (log != null) log("Error buscando StreamDock HID: " + ex.Message);
            }
            finally
            {
                SetupDiDestroyDeviceInfoList(devInfo);
            }

            return false;
        }

        private static bool SendPacket(IntPtr handle, int reportLen, byte[] payload, Action<string> log, string label)
        {
            byte[] buf = new byte[reportLen];
            // Report ID = 0x00 at buf[0]; payload starts at buf[1]
            int copyLen = Math.Min(payload.Length, reportLen - 1);
            Buffer.BlockCopy(payload, 0, buf, 1, copyLen);

            uint written;
            bool ok = WriteFile(handle, buf, (uint)buf.Length, out written, IntPtr.Zero);
            if (!ok && log != null)
            {
                log(string.Format("StreamDock WriteFile falló ({0}): Win32={1}", label, Marshal.GetLastWin32Error()));
            }
            return ok;
        }

        private static byte[] BuildCrtCommand(params byte[] body)
        {
            byte[] res = new byte[5 + body.Length];
            res[0] = 0x43; // C
            res[1] = 0x52; // R
            res[2] = 0x54; // T
            res[3] = 0x00;
            res[4] = 0x00;
            Buffer.BlockCopy(body, 0, res, 5, body.Length);
            return res;
        }

        public static string Probe(Action<string> log)
        {
            string path;
            int outLen;
            if (FindDevicePath(out path, out outLen, log))
            {
                return string.Format("OK: {0} (OutLen={1})", path, outLen);
            }
            return "NOT_FOUND";
        }

        public static void PutToSleep(Action<string> log)
        {
            string path;
            int outLen;
            if (!FindDevicePath(out path, out outLen, log))
            {
                if (log != null) log("StreamDock N3 no encontrado para apagar pantalla.");
                return;
            }

            // Retry a few times in case VSD Craft just exited and Windows is still releasing the handle
            IntPtr h = INVALID_HANDLE_VALUE;
            for (int attempt = 0; attempt < 6; attempt++)
            {
                h = CreateFile(path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                    IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
                if (h != INVALID_HANDLE_VALUE) break;
                Thread.Sleep(250);
            }

            if (h == INVALID_HANDLE_VALUE)
            {
                if (log != null) log("No se pudo abrir handle HID del StreamDock (Win32=" + Marshal.GetLastWin32Error() + ").");
                return;
            }

            try
            {
                // 1. Clear all icons (CRT\0\0CLE\0\0\0\xFF)
                SendPacket(h, outLen, BuildCrtCommand(0x43, 0x4C, 0x45, 0x00, 0x00, 0x00, 0xFF), log, "CLE");
                Thread.Sleep(40);
                // 2. Refresh/commit (CRT\0\0STP)
                SendPacket(h, outLen, BuildCrtCommand(0x53, 0x54, 0x50), log, "STP");
                Thread.Sleep(40);
                // 3. Backlight 0% (CRT\0\0LIG\0\0\x00)
                SendPacket(h, outLen, BuildCrtCommand(0x4C, 0x49, 0x47, 0x00, 0x00, 0x00), log, "LIG 0");
                Thread.Sleep(40);
                // 4. Sleep commands (CRT\0\0HAN and CRT\0\0sleep)
                SendPacket(h, outLen, BuildCrtCommand(0x48, 0x41, 0x4E), log, "HAN");
                Thread.Sleep(40);
                SendPacket(h, outLen, BuildCrtCommand(0x73, 0x6C, 0x65, 0x65, 0x70), log, "sleep");

                if (log != null) log("Pantalla del StreamDock N3 puesta en negro/reposo.");
            }
            finally
            {
                CloseHandle(h);
            }
        }

        public static void WakeUp(Action<string> log)
        {
            string path;
            int outLen;
            if (!FindDevicePath(out path, out outLen, log)) return;

            IntPtr h = CreateFile(path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
            if (h == INVALID_HANDLE_VALUE) return;

            try
            {
                // 1. Wake screen (CRT\0\0DIS and CRT\0\0wake)
                SendPacket(h, outLen, BuildCrtCommand(0x44, 0x49, 0x53), log, "DIS");
                Thread.Sleep(40);
                SendPacket(h, outLen, BuildCrtCommand(0x77, 0x61, 0x6B, 0x65), log, "wake");
                Thread.Sleep(40);
                // 2. Restore backlight (CRT\0\0LIG\0\0\x50 -> 80%, VSD Craft will apply saved level on startup)
                SendPacket(h, outLen, BuildCrtCommand(0x4C, 0x49, 0x47, 0x00, 0x00, 0x50), log, "LIG 80");

                if (log != null) log("Pantalla del StreamDock N3 despertada antes de abrir VSD Craft.");
            }
            finally
            {
                CloseHandle(h);
            }
        }

        private static bool FindHidByVidPidUsage(string vidHex, string pidHex, ushort usagePage, ushort usage,
            out string foundPath, out ushort outLen, out ushort featLen)
        {
            foundPath = null;
            outLen = 0;
            featLen = 0;

            Guid hidGuid;
            HidD_GetHidGuid(out hidGuid);
            IntPtr devInfo = SetupDiGetClassDevs(ref hidGuid, null, IntPtr.Zero, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
            if (devInfo == INVALID_HANDLE_VALUE) return false;

            try
            {
                uint index = 0;
                while (true)
                {
                    var ifData = new SP_DEVICE_INTERFACE_DATA();
                    ifData.cbSize = Marshal.SizeOf(typeof(SP_DEVICE_INTERFACE_DATA));
                    if (!SetupDiEnumDeviceInterfaces(devInfo, IntPtr.Zero, ref hidGuid, index, ref ifData))
                        break;
                    index++;

                    uint reqSize = 0;
                    SetupDiGetDeviceInterfaceDetail(devInfo, ref ifData, IntPtr.Zero, 0, out reqSize, IntPtr.Zero);
                    if (reqSize == 0) continue;

                    IntPtr detailBuf = Marshal.AllocHGlobal((int)reqSize);
                    try
                    {
                        Marshal.WriteInt32(detailBuf, IntPtr.Size == 8 ? 8 : 6);
                        uint dummy;
                        if (!SetupDiGetDeviceInterfaceDetail(devInfo, ref ifData, detailBuf, reqSize, out dummy, IntPtr.Zero))
                            continue;

                        string path = Marshal.PtrToStringAuto(IntPtr.Add(detailBuf, 4));
                        if (string.IsNullOrEmpty(path)) continue;
                        if (path.IndexOf("vid_" + vidHex, StringComparison.OrdinalIgnoreCase) < 0 ||
                            path.IndexOf("pid_" + pidHex, StringComparison.OrdinalIgnoreCase) < 0)
                            continue;

                        IntPtr h = CreateFile(path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
                        if (h == INVALID_HANDLE_VALUE) continue;
                        try
                        {
                            IntPtr preparsed;
                            if (HidD_GetPreparsedData(h, out preparsed))
                            {
                                try
                                {
                                    HIDP_CAPS caps;
                                    if (HidP_GetCaps(preparsed, out caps) >= 0 &&
                                        caps.UsagePage == usagePage && caps.Usage == usage)
                                    {
                                        foundPath = path;
                                        outLen = caps.OutputReportByteLength;
                                        featLen = caps.FeatureReportByteLength;
                                        return true;
                                    }
                                }
                                finally
                                {
                                    HidD_FreePreparsedData(preparsed);
                                }
                            }
                        }
                        finally
                        {
                            CloseHandle(h);
                        }
                    }
                    finally
                    {
                        Marshal.FreeHGlobal(detailBuf);
                    }
                }
            }
            catch { }
            finally
            {
                SetupDiDestroyDeviceInfoList(devInfo);
            }
            return false;
        }

        // --- Corsair K70 RGB MK.2 (VID 1B1C, PID 1B49, UP 0xFFC2, U 0x0004, Out 65) ---
        public static bool SetCorsairBlackout(Action<string> log)
        {
            string path;
            ushort outLen, featLen;
            if (!FindHidByVidPidUsage("1b1c", "1b49", 0xFFC2, 0x0004, out path, out outLen, out featLen))
            {
                if (log != null) log("Teclado Corsair K70 MK.2 no encontrado.");
                return false;
            }
            if (outLen < 65) outLen = 65;

            IntPtr h = CreateFile(path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
            if (h == INVALID_HANDLE_VALUE)
            {
                if (log != null) log("No se pudo abrir Corsair HID (Win32=" + Marshal.GetLastWin32Error() + ").");
                return false;
            }

            try
            {
                uint w;
                // 1. SpecialFunctionControl -> SOFTWARE (0x07, 0x04, 0x02) [Required on K70 MK.2!]
                byte[] sfPkt = new byte[outLen];
                sfPkt[0] = 0x00; sfPkt[1] = 0x07; sfPkt[2] = 0x04; sfPkt[3] = 0x02;
                WriteFile(h, sfPkt, (uint)sfPkt.Length, out w, IntPtr.Zero);
                Thread.Sleep(25);

                // 2. LightingControl -> SOFTWARE (0x07, 0x05, 0x02, 0x00, 0x03)
                byte[] modePkt = new byte[outLen];
                modePkt[0] = 0x00; modePkt[1] = 0x07; modePkt[2] = 0x05; modePkt[3] = 0x02; modePkt[5] = 0x03;
                WriteFile(h, modePkt, (uint)modePkt.Length, out w, IntPtr.Zero);
                Thread.Sleep(25);

                // 3. SetupK55AndK95LightingControl (0x07, 0x05, 0x08, 0x00, 0x01) + 4x key map packets (0x07, 0x40)
                byte[] setupPkt = new byte[outLen];
                setupPkt[0] = 0x00; setupPkt[1] = 0x07; setupPkt[2] = 0x05; setupPkt[3] = 0x08; setupPkt[5] = 0x01;
                WriteFile(h, setupPkt, (uint)setupPkt.Length, out w, IntPtr.Zero);
                Thread.Sleep(15);

                byte[] skipped = new byte[] { 0x31, 0x3F, 0x41, 0x42, 0x51, 0x53, 0x55, 0x6F, 0x7E, 0x7F, 0x80, 0x81 };
                byte identifier = 0;
                for (int i = 0; i < 4; i++)
                {
                    byte[] mapPkt = new byte[outLen];
                    mapPkt[0] = 0x00; mapPkt[1] = 0x07; mapPkt[2] = 0x40; mapPkt[3] = 0x1E;
                    for (int j = 0; j < 30; j++)
                    {
                        for (int k = 0; k < skipped.Length; k++)
                        {
                            if (identifier == skipped[k]) identifier++;
                        }
                        mapPkt[5 + 2 * j] = identifier++;
                        mapPkt[5 + 2 * j + 1] = 0xC0;
                    }
                    WriteFile(h, mapPkt, (uint)mapPkt.Length, out w, IntPtr.Zero);
                    Thread.Sleep(10);
                }

                // 4. Stream all-zero RGB channels (R=1, G=2, B=3) matching OpenRGB/ckb-next SetLEDsKeyboardFull
                for (byte ch = 1; ch <= 3; ch++)
                {
                    byte[] p1 = new byte[outLen];
                    p1[1] = 0x7F; p1[2] = 0x01; p1[3] = 60;
                    WriteFile(h, p1, (uint)p1.Length, out w, IntPtr.Zero);

                    byte[] p2 = new byte[outLen];
                    p2[1] = 0x7F; p2[2] = 0x02; p2[3] = 60;
                    WriteFile(h, p2, (uint)p2.Length, out w, IntPtr.Zero);

                    byte[] p3 = new byte[outLen];
                    p3[1] = 0x7F; p3[2] = 0x03; p3[3] = 48;
                    WriteFile(h, p3, (uint)p3.Length, out w, IntPtr.Zero);

                    byte[] submit = new byte[outLen];
                    submit[1] = 0x07;
                    submit[2] = 0x28;
                    submit[3] = ch;
                    submit[4] = 0x03;
                    submit[5] = (byte)(ch == 3 ? 0x02 : 0x01);
                    WriteFile(h, submit, (uint)submit.Length, out w, IntPtr.Zero);
                    Thread.Sleep(10);
                }

                if (log != null) log("Iluminación del teclado Corsair K70 MK.2 apagada (modo software negro).");
                return true;
            }
            finally
            {
                CloseHandle(h);
            }
        }

        public static bool RestoreCorsairHardwareMode(Action<string> log)
        {
            string path;
            ushort outLen, featLen;
            if (!FindHidByVidPidUsage("1b1c", "1b49", 0xFFC2, 0x0004, out path, out outLen, out featLen))
                return false;
            if (outLen < 65) outLen = 65;

            IntPtr h = CreateFile(path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
            if (h == INVALID_HANDLE_VALUE) return false;

            try
            {
                uint w;
                // OpenRGB SwitchMode(false): SpecialFunctionControl -> HARDWARE (0x07, 0x04, 0x01)
                byte[] sfPkt = new byte[outLen];
                sfPkt[0] = 0x00; sfPkt[1] = 0x07; sfPkt[2] = 0x04; sfPkt[3] = 0x01;
                bool ok1 = WriteFile(h, sfPkt, (uint)sfPkt.Length, out w, IntPtr.Zero);
                Thread.Sleep(20);

                // Also restore LightingControl -> HARDWARE (0x07, 0x05, 0x01)
                byte[] modePkt = new byte[outLen];
                modePkt[0] = 0x00; modePkt[1] = 0x07; modePkt[2] = 0x05; modePkt[3] = 0x01;
                bool ok2 = WriteFile(h, modePkt, (uint)modePkt.Length, out w, IntPtr.Zero);

                if (log != null) log("Iluminación del teclado Corsair K70 MK.2 restaurada a modo hardware (sf=" + ok1 + ", lc=" + ok2 + ").");
                return ok1 || ok2;
            }
            finally
            {
                CloseHandle(h);
            }
        }

        // --- SteelSeries Sensei 310 (VID 1038, PID 1722, UP 0xFFC0, U 0x0001, Out 65, Feat 263) ---
        private static bool ReadSenseiColors(IntPtr h, out byte lr, out byte lg, out byte lb, out byte wr, out byte wg, out byte wb)
        {
            lr = lg = lb = wr = wg = wb = 0;
            byte[] outBuf = new byte[65];
            outBuf[0] = 0x00;
            outBuf[1] = 0x92;
            uint w;
            if (!WriteFile(h, outBuf, 65, out w, IntPtr.Zero)) return false;
            Thread.Sleep(50);
            byte[] inBuf = new byte[65];
            uint r;
            if (!ReadFile(h, inBuf, 65, out r, IntPtr.Zero) || r < 13) return false;
            lr = inBuf[7]; lg = inBuf[8]; lb = inBuf[9];
            wr = inBuf[10]; wg = inBuf[11]; wb = inBuf[12];
            return true;
        }

        private static bool SendSenseiStaticColor(IntPtr h, ushort featLen, byte ledId, byte r, byte g, byte b, Action<string> log)
        {
            int len = featLen >= 263 ? featLen : 263;
            byte[] buf = new byte[len];
            buf[0] = 0x00;     // Report ID
            buf[1] = 0x5B;     // Configure LEDs command
            buf[2] = 0x00;
            buf[3] = ledId;    // 0 = Logo, 1 = Wheel
            buf[4] = 0x88;     // Duration 5000ms (LE)
            buf[5] = 0x13;
            buf[20] = 0x01;    // Static / do not repeat
            buf[28] = 0x01;    // 1 color point
            buf[29] = r; buf[30] = g; buf[31] = b;
            buf[32] = r; buf[33] = g; buf[34] = b;
            buf[35] = 0x00;

            bool ok = HidD_SetFeature(h, buf, (uint)buf.Length);
            if (!ok)
            {
                // Fallback to 65-byte Output Report (OpenRGB style)
                byte[] outBuf = new byte[65];
                Buffer.BlockCopy(buf, 0, outBuf, 0, 65);
                uint written;
                ok = WriteFile(h, outBuf, 65, out written, IntPtr.Zero);
                if (!ok && log != null)
                {
                    log("Sensei 310 SetColor falló (led=" + ledId + ", Win32=" + Marshal.GetLastWin32Error() + ").");
                }
            }
            return ok;
        }

        private static bool SendSenseiRainbow(IntPtr h, ushort featLen, byte ledId)
        {
            int len = featLen >= 263 ? featLen : 263;
            byte[] buf = new byte[len];
            buf[0] = 0x00;
            buf[1] = 0x5B;
            buf[2] = 0x00;
            buf[3] = ledId;
            buf[4] = 0x10;     // 10000ms (0x2710 LE)
            buf[5] = 0x27;
            buf[20] = 0x00;    // Repeat cycle
            buf[28] = 0x03;    // 3 color stops (R -> G -> B)
            // Fallback color
            buf[29] = 0xFF; buf[30] = 0x00; buf[31] = 0x00;
            // Stop 0: Red @ 0
            buf[32] = 0xFF; buf[33] = 0x00; buf[34] = 0x00; buf[35] = 0x00;
            // Stop 1: Green @ +85
            buf[36] = 0x00; buf[37] = 0xFF; buf[38] = 0x00; buf[39] = 0x55;
            // Stop 2: Blue @ +85
            buf[40] = 0x00; buf[41] = 0x00; buf[42] = 0xFF; buf[43] = 0x55;
            return HidD_SetFeature(h, buf, (uint)buf.Length);
        }

        public static SavedSenseiState TurnOffSenseiAndCapture(SavedSenseiState existingState, Action<string> log)
        {
            string path;
            ushort outLen, featLen;
            if (!FindHidByVidPidUsage("1038", "1722", 0xFFC0, 0x0001, out path, out outLen, out featLen))
            {
                if (log != null) log("Mouse SteelSeries Sensei 310 no encontrado.");
                return existingState;
            }

            IntPtr h = CreateFile(path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
            if (h == INVALID_HANDLE_VALUE)
            {
                if (log != null) log("No se pudo abrir Sensei 310 HID (Win32=" + Marshal.GetLastWin32Error() + ").");
                return existingState;
            }

            try
            {
                SavedSenseiState state = existingState;
                if (state == null || !state.Saved)
                {
                    byte lr1, lg1, lb1, wr1, wg1, wb1;
                    if (ReadSenseiColors(h, out lr1, out lg1, out lb1, out wr1, out wg1, out wb1))
                    {
                        Thread.Sleep(350);
                        byte lr2, lg2, lb2, wr2, wg2, wb2;
                        bool dyn = false;
                        if (ReadSenseiColors(h, out lr2, out lg2, out lb2, out wr2, out wg2, out wb2))
                        {
                            dyn = (lr1 != lr2 || lg1 != lg2 || lb1 != lb2 || wr1 != wr2 || wg1 != wg2 || wb1 != wb2);
                        }
                        state = new SavedSenseiState
                        {
                            Saved = true,
                            WasDynamic = dyn,
                            LogoR = lr1, LogoG = lg1, LogoB = lb1,
                            WheelR = wr1, WheelG = wg1, WheelB = wb1
                        };
                        if (log != null)
                        {
                            log(string.Format("Estado previo Sensei 310 guardado: Logo=#{0:X2}{1:X2}{2:X2} Wheel=#{3:X2}{4:X2}{5:X2} Dinamico={6}",
                                lr1, lg1, lb1, wr1, wg1, wb1, dyn));
                        }
                    }
                }

                // Turn off both zones (RAM only, never sends 0x59 save)
                bool ok0 = SendSenseiStaticColor(h, featLen, 0x00, 0, 0, 0, log);
                Thread.Sleep(25);
                bool ok1 = SendSenseiStaticColor(h, featLen, 0x01, 0, 0, 0, log);
                if (log != null) log("LEDs del Sensei 310 apagados (logo=" + ok0 + ", rueda=" + ok1 + ").");
                return state;
            }
            finally
            {
                CloseHandle(h);
            }
        }

        public static void RestoreSensei(SavedSenseiState state, Action<string> log)
        {
            if (state == null || !state.Saved) return;
            string path;
            ushort outLen, featLen;
            if (!FindHidByVidPidUsage("1038", "1722", 0xFFC0, 0x0001, out path, out outLen, out featLen))
                return;

            IntPtr h = CreateFile(path, GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE,
                IntPtr.Zero, OPEN_EXISTING, 0, IntPtr.Zero);
            if (h == INVALID_HANDLE_VALUE) return;

            try
            {
                if (state.WasDynamic)
                {
                    SendSenseiRainbow(h, featLen, 0x00);
                    Thread.Sleep(25);
                    SendSenseiRainbow(h, featLen, 0x01);
                    if (log != null) log("LEDs del Sensei 310 restaurados a ciclo RGB.");
                }
                else
                {
                    SendSenseiStaticColor(h, featLen, 0x00, state.LogoR, state.LogoG, state.LogoB, log);
                    Thread.Sleep(25);
                    SendSenseiStaticColor(h, featLen, 0x01, state.WheelR, state.WheelG, state.WheelB, log);
                    if (log != null)
                    {
                        log(string.Format("LEDs del Sensei 310 restaurados: Logo=#{0:X2}{1:X2}{2:X2} Wheel=#{3:X2}{4:X2}{5:X2}",
                            state.LogoR, state.LogoG, state.LogoB, state.WheelR, state.WheelG, state.WheelB));
                    }
                }
            }
            finally
            {
                CloseHandle(h);
            }
        }

        public static string ProbeAll()
        {
            var sb = new StringBuilder();
            string p; ushort o, f; int dl;
            sb.AppendLine("StreamDock: " + (FindDevicePath(out p, out dl, null) ? "OK Out=" + dl : "NOT_FOUND"));
            sb.AppendLine("CorsairK70: " + (FindHidByVidPidUsage("1b1c", "1b49", 0xFFC2, 0x0004, out p, out o, out f) ? "OK Out=" + o : "NOT_FOUND"));
            sb.AppendLine("Sensei310:  " + (FindHidByVidPidUsage("1038", "1722", 0xFFC0, 0x0001, out p, out o, out f) ? "OK Out=" + o + " Feat=" + f : "NOT_FOUND"));
            return sb.ToString().Trim();
        }
    }

    internal class DarkColorTable : ProfessionalColorTable
    {
        public override Color MenuBorder { get { return Color.FromArgb(62, 62, 66); } }
        public override Color MenuItemBorder { get { return Color.FromArgb(75, 75, 80); } }
        public override Color MenuItemSelected { get { return Color.FromArgb(52, 52, 58); } }
        public override Color MenuStripGradientBegin { get { return Color.FromArgb(32, 32, 36); } }
        public override Color MenuStripGradientEnd { get { return Color.FromArgb(32, 32, 36); } }
        public override Color ToolStripDropDownBackground { get { return Color.FromArgb(30, 30, 34); } }
        public override Color ImageMarginGradientBegin { get { return Color.FromArgb(30, 30, 34); } }
        public override Color ImageMarginGradientMiddle { get { return Color.FromArgb(30, 30, 34); } }
        public override Color ImageMarginGradientEnd { get { return Color.FromArgb(30, 30, 34); } }
        public override Color SeparatorDark { get { return Color.FromArgb(58, 58, 62); } }
        public override Color SeparatorLight { get { return Color.FromArgb(58, 58, 62); } }
        public override Color CheckBackground { get { return Color.FromArgb(55, 55, 62); } }
        public override Color CheckSelectedBackground { get { return Color.FromArgb(68, 68, 76); } }
    }

    internal class DarkMenuRenderer : ToolStripProfessionalRenderer
    {
        public DarkMenuRenderer() : base(new DarkColorTable())
        {
            RoundedEdges = false;
        }

        protected override void OnRenderItemText(ToolStripItemTextRenderEventArgs e)
        {
            if (!e.Item.Enabled)
            {
                e.TextColor = Color.FromArgb(145, 145, 155);
            }
            else
            {
                e.TextColor = Color.FromArgb(242, 242, 245);
            }
            base.OnRenderItemText(e);
        }

        protected override void OnRenderItemCheck(ToolStripItemImageRenderEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            Rectangle r = e.ImageRectangle;
            using (Pen pen = new Pen(Color.FromArgb(229, 160, 13), 2f))
            {
                g.DrawLines(pen, new Point[]
                {
                    new Point(r.Left + 3, r.Top + r.Height / 2),
                    new Point(r.Left + r.Width / 2 - 1, r.Bottom - 4),
                    new Point(r.Right - 3, r.Top + 4)
                });
            }
        }
    }

    internal class ModeCardControl : Control
    {
        public string Title { get; set; }
        public string Subtitle { get; set; }
        public string IconShape { get; set; } // "play" or "bolt"
        public Color AccentColor { get; set; }
        public Color ActiveFillColor { get; set; }
        public bool IsActive { get; set; }
        private bool _isHovered;

        public ModeCardControl()
        {
            SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer |
                     ControlStyles.ResizeRedraw | ControlStyles.UserPaint, true);
            Cursor = Cursors.Hand;
            Size = new Size(142, 74);
        }

        protected override void OnMouseEnter(EventArgs e)
        {
            _isHovered = true;
            Invalidate();
            base.OnMouseEnter(e);
        }

        protected override void OnMouseLeave(EventArgs e)
        {
            _isHovered = false;
            Invalidate();
            base.OnMouseLeave(e);
        }

        private static GraphicsPath CreateRoundedRect(Rectangle rect, int radius)
        {
            var path = new GraphicsPath();
            int d = radius * 2;
            path.AddArc(rect.X, rect.Y, d, d, 180, 90);
            path.AddArc(rect.Right - d, rect.Y, d, d, 270, 90);
            path.AddArc(rect.Right - d, rect.Bottom - d, d, d, 0, 90);
            path.AddArc(rect.X, rect.Bottom - d, d, d, 90, 90);
            path.CloseFigure();
            return path;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.ClearTypeGridFit;

            g.Clear(Color.FromArgb(30, 30, 34));

            Rectangle cardRect = new Rectangle(1, 1, Width - 3, Height - 3);
            Color fillColor = IsActive
                ? ActiveFillColor
                : (_isHovered ? Color.FromArgb(48, 48, 56) : Color.FromArgb(38, 38, 44));
            Color borderColor = IsActive
                ? AccentColor
                : (_isHovered ? Color.FromArgb(105, 105, 118) : Color.FromArgb(62, 62, 70));
            float borderWidth = IsActive ? 2.0f : 1.0f;

            using (GraphicsPath path = CreateRoundedRect(cardRect, 9))
            using (SolidBrush fillBrush = new SolidBrush(fillColor))
            using (Pen borderPen = new Pen(borderColor, borderWidth))
            {
                g.FillPath(fillBrush, path);
                g.DrawPath(borderPen, path);
            }

            // Icon circle centered near top
            int iconSize = 24;
            int iconX = (Width - iconSize) / 2;
            int iconY = 9;
            Color iconBg = IsActive ? AccentColor : Color.FromArgb(58, 58, 66);
            Color iconFg = IsActive ? Color.FromArgb(20, 20, 24) : Color.FromArgb(215, 215, 222);

            using (SolidBrush b = new SolidBrush(iconBg))
            {
                g.FillEllipse(b, iconX, iconY, iconSize, iconSize);
            }

            using (SolidBrush fg = new SolidBrush(iconFg))
            {
                if (IconShape == "play")
                {
                    Point[] tri = new Point[]
                    {
                        new Point(iconX + 9, iconY + 6),
                        new Point(iconX + 18, iconY + 12),
                        new Point(iconX + 9, iconY + 18)
                    };
                    g.FillPolygon(fg, tri);
                }
                else
                {
                    Point[] bolt = new Point[]
                    {
                        new Point(iconX + 13, iconY + 4),
                        new Point(iconX + 7, iconY + 13),
                        new Point(iconX + 12, iconY + 13),
                        new Point(iconX + 10, iconY + 20),
                        new Point(iconX + 17, iconY + 11),
                        new Point(iconX + 12, iconY + 11)
                    };
                    g.FillPolygon(fg, bolt);
                }
            }

            // Title + Subtitle centered
            using (Font titleFont = new Font("Segoe UI", 9.5f, FontStyle.Bold))
            using (Font subFont = new Font("Segoe UI", 7.8f, FontStyle.Regular))
            using (SolidBrush titleBrush = new SolidBrush(IsActive ? Color.White : Color.FromArgb(232, 232, 238)))
            using (SolidBrush subBrush = new SolidBrush(IsActive ? Color.FromArgb(215, 215, 225) : Color.FromArgb(148, 148, 160)))
            using (StringFormat sf = new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Near })
            {
                g.DrawString(Title ?? "", titleFont, titleBrush, new RectangleF(4, 37, Width - 8, 18), sf);
                g.DrawString(Subtitle ?? "", subFont, subBrush, new RectangleF(4, 54, Width - 8, 15), sf);
            }
        }
    }

    internal static class KeyNameHelper
    {
        public static bool IsModifierVk(int vk)
        {
            return vk == 0x10 || vk == 0x11 || vk == 0x12 ||
                   vk == 0xA0 || vk == 0xA1 || vk == 0xA2 || vk == 0xA3 ||
                   vk == 0xA4 || vk == 0xA5 || vk == 0x5B || vk == 0x5C;
        }

        public static string GetKeyName(int vk)
        {
            switch (vk)
            {
                case 0x13: return "Pause / Break";
                case 0x91: return "Scroll Lock";
                case 0x2C: return "Impr Pant";
                case 0x2D: return "Insert";
                case 0x2E: return "Supr";
                case 0x24: return "Inicio";
                case 0x23: return "Fin";
                case 0x21: return "Re Pág";
                case 0x22: return "Av Pág";
                case 0x20: return "Espacio";
                case 0x08: return "Retroceso";
                case 0x0D: return "Enter";
                case 0x14: return "Bloq Mayús";
                case 0x90: return "Bloq Num";
                case 0x03: return "Break";
                default:
                    try
                    {
                        Keys k = (Keys)vk;
                        string name = k.ToString();
                        if (name.Length == 2 && name[0] == 'D' && char.IsDigit(name[1]))
                            return name[1].ToString();
                        return name;
                    }
                    catch
                    {
                        return string.Format("0x{0:X2}", vk);
                    }
            }
        }

        public static string FormatKeybind(bool enabled, int vk, bool ctrl, bool alt, bool shift, bool win, bool doubleTap)
        {
            if (!enabled || vk <= 0) return "Desactivado";
            var parts = new List<string>();
            if (ctrl) parts.Add("Ctrl");
            if (alt) parts.Add("Alt");
            if (shift) parts.Add("Shift");
            if (win) parts.Add("Win");
            parts.Add(GetKeyName(vk));
            string combo = string.Join(" + ", parts);
            return doubleTap ? ("2× " + combo) : combo;
        }
    }

    internal class GlobalKeybindHook : IDisposable
    {
        private const int WH_KEYBOARD_LL = 13;
        private const int WM_KEYDOWN = 0x0100;
        private const int WM_KEYUP = 0x0101;
        private const int WM_SYSKEYDOWN = 0x0104;
        private const int WM_SYSKEYUP = 0x0105;

        [StructLayout(LayoutKind.Sequential)]
        private struct KBDLLHOOKSTRUCT
        {
            public uint vkCode;
            public uint scanCode;
            public uint flags;
            public uint time;
            public IntPtr dwExtraInfo;
        }

        private delegate IntPtr LowLevelKeyboardProc(int nCode, IntPtr wParam, IntPtr lParam);

        [DllImport("user32.dll", SetLastError = true)]
        private static extern IntPtr SetWindowsHookEx(int idHook, LowLevelKeyboardProc lpfn, IntPtr hMod, uint dwThreadId);

        [DllImport("user32.dll", SetLastError = true)]
        private static extern bool UnhookWindowsHookEx(IntPtr hhk);

        [DllImport("user32.dll", SetLastError = true)]
        private static extern IntPtr CallNextHookEx(IntPtr hhk, int nCode, IntPtr wParam, IntPtr lParam);

        [DllImport("kernel32.dll", CharSet = CharSet.Auto, SetLastError = true)]
        private static extern IntPtr GetModuleHandle(string lpModuleName);

        [DllImport("user32.dll")]
        private static extern short GetAsyncKeyState(int vKey);

        private readonly LowLevelKeyboardProc _proc;
        private readonly Action _onTrigger;
        private readonly SynchronizationContext _uiContext;
        private IntPtr _hookId = IntPtr.Zero;

        private bool _enabled;
        private int _vk;
        private bool _ctrl;
        private bool _alt;
        private bool _shift;
        private bool _win;
        private bool _doubleTap;
        private int _doubleTapMs;

        private bool _targetKeyDown;
        private long _lastTapTick;
        private long _lastTriggerTick;

        // Capture mode for Settings dialog
        private Action<int, bool, bool, bool, bool> _captureCallback;

        public GlobalKeybindHook(Action onTrigger)
        {
            _onTrigger = onTrigger;
            _uiContext = SynchronizationContext.Current;
            _proc = HookCallback;
            using (Process curProcess = Process.GetCurrentProcess())
            using (ProcessModule curModule = curProcess.MainModule)
            {
                _hookId = SetWindowsHookEx(WH_KEYBOARD_LL, _proc, GetModuleHandle(curModule.ModuleName), 0);
            }
        }

        public void Configure(AppConfig cfg)
        {
            _enabled = cfg.EnableGlobalHotkey;
            _vk = cfg.HotkeyVk;
            _ctrl = cfg.HotkeyCtrl;
            _alt = cfg.HotkeyAlt;
            _shift = cfg.HotkeyShift;
            _win = cfg.HotkeyWin;
            _doubleTap = cfg.HotkeyDoubleTap;
            _doubleTapMs = Math.Max(150, Math.Min(1500, cfg.HotkeyDoubleTapMs <= 0 ? 450 : cfg.HotkeyDoubleTapMs));
            _targetKeyDown = false;
            _lastTapTick = 0;
        }

        public void StartCapture(Action<int, bool, bool, bool, bool> onCaptured)
        {
            _captureCallback = onCaptured;
            _lastTapTick = 0;
        }

        public void StopCapture()
        {
            _captureCallback = null;
            _lastTapTick = 0;
        }

        private static bool IsDown(int vk)
        {
            return (GetAsyncKeyState(vk) & 0x8000) != 0;
        }

        private IntPtr HookCallback(int nCode, IntPtr wParam, IntPtr lParam)
        {
            if (nCode >= 0)
            {
                int msg = wParam.ToInt32();
                bool isKeyDown = (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN);
                bool isKeyUp = (msg == WM_KEYUP || msg == WM_SYSKEYUP);

                if (isKeyDown || isKeyUp)
                {
                    var kb = (KBDLLHOOKSTRUCT)Marshal.PtrToStructure(lParam, typeof(KBDLLHOOKSTRUCT));
                    int vk = (int)kb.vkCode;

                    // Capture mode active (inside Settings dialog)
                    var capture = _captureCallback;
                    if (capture != null)
                    {
                        if (isKeyDown && !KeyNameHelper.IsModifierVk(vk))
                        {
                            bool c = IsDown(0x11);
                            bool a = IsDown(0x12);
                            bool s = IsDown(0x10);
                            bool w = IsDown(0x5B) || IsDown(0x5C);
                            _captureCallback = null;
                            if (_uiContext != null)
                                _uiContext.Post(_ => capture(vk, c, a, s, w), null);
                            else
                                capture(vk, c, a, s, w);
                            return (IntPtr)1; // swallow key during capture so it doesn't click dialog buttons
                        }
                        return CallNextHookEx(_hookId, nCode, wParam, lParam);
                    }

                    // Normal hotkey detection
                    if (_enabled && _vk > 0 && vk == _vk)
                    {
                        if (isKeyUp)
                        {
                            _targetKeyDown = false;
                        }
                        else if (isKeyDown)
                        {
                            bool isPauseKey = (vk == 0x13);
                            bool isFreshPress = isPauseKey || !_targetKeyDown;
                            _targetKeyDown = true;

                            if (isFreshPress)
                            {
                                bool c = IsDown(0x11);
                                bool a = IsDown(0x12);
                                bool s = IsDown(0x10);
                                bool w = IsDown(0x5B) || IsDown(0x5C);

                                if (c == _ctrl && a == _alt && s == _shift && w == _win)
                                {
                                    long now = Environment.TickCount;
                                    // Cooldown 700ms after a trigger to prevent triple-tap bounce
                                    if (unchecked(now - _lastTriggerTick) > 700)
                                    {
                                        if (_doubleTap)
                                        {
                                            long delta = unchecked(now - _lastTapTick);
                                            if (_lastTapTick != 0 && delta >= 35 && delta <= _doubleTapMs)
                                            {
                                                _lastTapTick = 0;
                                                _lastTriggerTick = now;
                                                FireTrigger();
                                            }
                                            else
                                            {
                                                _lastTapTick = now;
                                            }
                                        }
                                        else
                                        {
                                            _lastTriggerTick = now;
                                            FireTrigger();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            return CallNextHookEx(_hookId, nCode, wParam, lParam);
        }

        private void FireTrigger()
        {
            if (_onTrigger == null) return;
            if (_uiContext != null)
                _uiContext.Post(_ => _onTrigger(), null);
            else
                _onTrigger();
        }

        public void Dispose()
        {
            _captureCallback = null;
            if (_hookId != IntPtr.Zero)
            {
                UnhookWindowsHookEx(_hookId);
                _hookId = IntPtr.Zero;
            }
        }
    }

    internal class KeybindSettingsForm : Form
    {
        private readonly GlobalKeybindHook _hook;
        private readonly CheckBox _chkEnabled;
        private readonly Button _btnCapture;
        private readonly RadioButton _rbDouble;
        private readonly RadioButton _rbSingle;
        private readonly NumericUpDown _numDelay;
        private readonly Label _lblPreview;
        private readonly Label _lblHint;

        public bool HotkeyEnabled { get; private set; }
        public int HotkeyVk { get; private set; }
        public bool HotkeyCtrl { get; private set; }
        public bool HotkeyAlt { get; private set; }
        public bool HotkeyShift { get; private set; }
        public bool HotkeyWin { get; private set; }
        public bool HotkeyDoubleTap { get; private set; }
        public int HotkeyDoubleTapMs { get; private set; }

        private bool _capturing;

        public KeybindSettingsForm(AppConfig cfg, GlobalKeybindHook hook)
        {
            _hook = hook;

            HotkeyEnabled = cfg.EnableGlobalHotkey;
            HotkeyVk = cfg.HotkeyVk > 0 ? cfg.HotkeyVk : 0x13;
            HotkeyCtrl = cfg.HotkeyCtrl;
            HotkeyAlt = cfg.HotkeyAlt;
            HotkeyShift = cfg.HotkeyShift;
            HotkeyWin = cfg.HotkeyWin;
            HotkeyDoubleTap = cfg.HotkeyDoubleTap;
            HotkeyDoubleTapMs = Math.Max(150, Math.Min(1500, cfg.HotkeyDoubleTapMs <= 0 ? 450 : cfg.HotkeyDoubleTapMs));

            Text = "Atajo de teclado — Cinema Mode";
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            TopMost = true;
            ClientSize = new Size(370, 295);
            BackColor = Color.FromArgb(26, 26, 30);
            ForeColor = Color.FromArgb(240, 240, 245);
            Font = new Font("Segoe UI", 9.5f);

            _chkEnabled = new CheckBox
            {
                Text = "Activar atajo de teclado global",
                Checked = HotkeyEnabled,
                AutoSize = true,
                Location = new Point(18, 16),
                ForeColor = Color.White,
                Font = new Font("Segoe UI", 9.5f, FontStyle.Bold)
            };
            _chkEnabled.CheckedChanged += (s, e) => { HotkeyEnabled = _chkEnabled.Checked; UpdateUi(); };

            var lblKey = new Label
            {
                Text = "Tecla o combinación:",
                AutoSize = true,
                Location = new Point(18, 50),
                ForeColor = Color.FromArgb(185, 185, 198)
            };

            _btnCapture = new Button
            {
                Location = new Point(18, 72),
                Size = new Size(334, 40),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(40, 40, 48),
                ForeColor = Color.White,
                Font = new Font("Segoe UI", 10.5f, FontStyle.Bold),
                Cursor = Cursors.Hand
            };
            _btnCapture.FlatAppearance.BorderColor = Color.FromArgb(80, 80, 92);
            _btnCapture.FlatAppearance.BorderSize = 1;
            _btnCapture.Click += (s, e) => ToggleCapture();

            _lblHint = new Label
            {
                Text = "Haz clic en el recuadro y presiona cualquier tecla (Esc cancela).",
                AutoSize = true,
                Location = new Point(18, 117),
                ForeColor = Color.FromArgb(140, 140, 155),
                Font = new Font("Segoe UI", 8.2f)
            };

            _rbDouble = new RadioButton
            {
                Text = "Doble pulsación (ideal para 1 tecla como Pause / Break)",
                Checked = HotkeyDoubleTap,
                AutoSize = true,
                Location = new Point(18, 144),
                ForeColor = Color.FromArgb(232, 232, 238)
            };
            _rbDouble.CheckedChanged += (s, e) => { HotkeyDoubleTap = _rbDouble.Checked; UpdateUi(); };

            _rbSingle = new RadioButton
            {
                Text = "Pulsación simple (ideal para Ctrl/Alt + tecla)",
                Checked = !HotkeyDoubleTap,
                AutoSize = true,
                Location = new Point(18, 169),
                ForeColor = Color.FromArgb(232, 232, 238)
            };

            var lblDelay = new Label
            {
                Text = "Tiempo máx. entre pulsaciones (ms):",
                AutoSize = true,
                Location = new Point(36, 198),
                ForeColor = Color.FromArgb(180, 180, 192),
                Font = new Font("Segoe UI", 8.8f)
            };

            _numDelay = new NumericUpDown
            {
                Location = new Point(255, 195),
                Size = new Size(78, 24),
                Minimum = 150,
                Maximum = 1200,
                Increment = 50,
                Value = HotkeyDoubleTapMs,
                BackColor = Color.FromArgb(40, 40, 48),
                ForeColor = Color.White,
                BorderStyle = BorderStyle.FixedSingle
            };
            _numDelay.ValueChanged += (s, e) => HotkeyDoubleTapMs = (int)_numDelay.Value;

            _lblPreview = new Label
            {
                Location = new Point(18, 226),
                Size = new Size(334, 22),
                ForeColor = Color.FromArgb(245, 158, 11),
                Font = new Font("Segoe UI", 9.0f, FontStyle.Bold)
            };

            var btnReset = new Button
            {
                Text = "2× Pause",
                Location = new Point(18, 254),
                Size = new Size(92, 30),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(45, 45, 52),
                ForeColor = Color.FromArgb(220, 220, 228),
                Cursor = Cursors.Hand
            };
            btnReset.FlatAppearance.BorderColor = Color.FromArgb(72, 72, 82);
            btnReset.Click += (s, e) =>
            {
                CancelCapture();
                HotkeyEnabled = true;
                HotkeyVk = 0x13;
                HotkeyCtrl = HotkeyAlt = HotkeyShift = HotkeyWin = false;
                HotkeyDoubleTap = true;
                HotkeyDoubleTapMs = 450;
                _chkEnabled.Checked = true;
                _rbDouble.Checked = true;
                _numDelay.Value = 450;
                UpdateUi();
            };

            var btnCancel = new Button
            {
                Text = "Cancelar",
                Location = new Point(176, 254),
                Size = new Size(84, 30),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(45, 45, 52),
                ForeColor = Color.FromArgb(220, 220, 228),
                DialogResult = DialogResult.Cancel,
                Cursor = Cursors.Hand
            };
            btnCancel.FlatAppearance.BorderColor = Color.FromArgb(72, 72, 82);

            var btnSave = new Button
            {
                Text = "Guardar",
                Location = new Point(268, 254),
                Size = new Size(84, 30),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(245, 158, 11),
                ForeColor = Color.FromArgb(20, 20, 24),
                Font = new Font("Segoe UI", 9.5f, FontStyle.Bold),
                DialogResult = DialogResult.OK,
                Cursor = Cursors.Hand
            };
            btnSave.FlatAppearance.BorderSize = 0;

            Controls.AddRange(new Control[]
            {
                _chkEnabled, lblKey, _btnCapture, _lblHint,
                _rbDouble, _rbSingle, lblDelay, _numDelay,
                _lblPreview, btnReset, btnCancel, btnSave
            });

            FormClosing += (s, e) => CancelCapture();
            UpdateUi();
        }

        private void ToggleCapture()
        {
            if (_capturing)
            {
                CancelCapture();
                return;
            }
            _capturing = true;
            _btnCapture.Text = "Pulsa la tecla o combinación...";
            _btnCapture.BackColor = Color.FromArgb(62, 42, 12);
            _btnCapture.FlatAppearance.BorderColor = Color.FromArgb(245, 158, 11);
            _btnCapture.FlatAppearance.BorderSize = 2;

            _hook.StartCapture((vk, c, a, s, w) =>
            {
                _capturing = false;
                if (vk != (int)Keys.Escape)
                {
                    HotkeyVk = vk;
                    HotkeyCtrl = c;
                    HotkeyAlt = a;
                    HotkeyShift = s;
                    HotkeyWin = w;
                    // Smart suggestion: if user pressed modifiers, suggest single press; if single key, suggest double-tap
                    if (c || a || s || w)
                    {
                        HotkeyDoubleTap = false;
                        _rbSingle.Checked = true;
                    }
                    else
                    {
                        HotkeyDoubleTap = true;
                        _rbDouble.Checked = true;
                    }
                }
                UpdateUi();
            });
        }

        private void CancelCapture()
        {
            if (_capturing)
            {
                _capturing = false;
                _hook.StopCapture();
                UpdateUi();
            }
        }

        private void UpdateUi()
        {
            if (!_capturing)
            {
                string keyCombo = KeyNameHelper.FormatKeybind(true, HotkeyVk, HotkeyCtrl, HotkeyAlt, HotkeyShift, HotkeyWin, false);
                _btnCapture.Text = keyCombo;
                _btnCapture.BackColor = Color.FromArgb(40, 40, 48);
                _btnCapture.FlatAppearance.BorderColor = Color.FromArgb(80, 80, 92);
                _btnCapture.FlatAppearance.BorderSize = 1;
            }

            _btnCapture.Enabled = HotkeyEnabled;
            _rbDouble.Enabled = HotkeyEnabled;
            _rbSingle.Enabled = HotkeyEnabled;
            _numDelay.Enabled = HotkeyEnabled && HotkeyDoubleTap;

            string summary = KeyNameHelper.FormatKeybind(
                HotkeyEnabled, HotkeyVk, HotkeyCtrl, HotkeyAlt, HotkeyShift, HotkeyWin, HotkeyDoubleTap);
            _lblPreview.Text = "Atajo actual: " + summary;
        }
    }

    internal class AutomationSettingsForm : Form
    {
        private readonly CheckBox _chkAutoEnter;
        private readonly NumericUpDown _numIdleMin;
        private readonly CheckBox _chkStrictIdle;
        private readonly NumericUpDown _numMaxCpu;
        private readonly CheckBox _chkAutoWake;
        private readonly NumericUpDown _numWakeSec;
        private readonly CheckBox _chkMediaOnDemand;
        private readonly NumericUpDown _numMediaCloseMin;

        public bool AutoEnterCinemaOnIdle { get; private set; }
        public int AutoEnterIdleMinutes { get; private set; }
        public bool RequireNoOpenAppsAndLowCpu { get; private set; }
        public int MaxCpuPercentForAutoIdle { get; private set; }
        public bool AutoWakeOnActivity { get; private set; }
        public int AutoWakeActiveSeconds { get; private set; }
        public bool ManageMediaServerInCinemaMode { get; private set; }
        public int MediaServerCloseDelayMinutes { get; private set; }

        public AutomationSettingsForm(AppConfig cfg)
        {
            AutoEnterCinemaOnIdle = cfg.AutoEnterCinemaOnIdle;
            AutoEnterIdleMinutes = Math.Max(1, Math.Min(120, cfg.AutoEnterIdleMinutes <= 0 ? 5 : cfg.AutoEnterIdleMinutes));
            RequireNoOpenAppsAndLowCpu = cfg.RequireNoOpenAppsAndLowCpu;
            MaxCpuPercentForAutoIdle = Math.Max(5, Math.Min(90, cfg.MaxCpuPercentForAutoIdle <= 0 ? 20 : cfg.MaxCpuPercentForAutoIdle));
            AutoWakeOnActivity = cfg.AutoWakeOnActivity;
            AutoWakeActiveSeconds = Math.Max(3, Math.Min(120, cfg.AutoWakeActiveSeconds <= 0 ? 10 : cfg.AutoWakeActiveSeconds));
            ManageMediaServerInCinemaMode = cfg.ManageMediaServerInCinemaMode;
            MediaServerCloseDelayMinutes = Math.Max(1, Math.Min(120, cfg.MediaServerCloseDelayMinutes <= 0 ? 5 : cfg.MediaServerCloseDelayMinutes));

            Text = "Automatización — Cinema Mode";
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false;
            MinimizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            TopMost = true;
            ClientSize = new Size(424, 362);
            BackColor = Color.FromArgb(26, 26, 30);
            ForeColor = Color.FromArgb(240, 240, 245);
            Font = new Font("Segoe UI", 9.3f);

            _chkAutoEnter = new CheckBox
            {
                Text = "Entrar a Cinema Mode automáticamente por inactividad",
                Checked = AutoEnterCinemaOnIdle,
                AutoSize = true,
                Location = new Point(18, 16),
                ForeColor = Color.White,
                Font = new Font("Segoe UI", 9.3f, FontStyle.Bold)
            };
            _chkAutoEnter.CheckedChanged += (s, e) => { AutoEnterCinemaOnIdle = _chkAutoEnter.Checked; UpdateEnabled(); };

            var lblMin = new Label
            {
                Text = "Minutos sin teclado/mouse (incluye al encender):",
                AutoSize = true,
                Location = new Point(36, 46),
                ForeColor = Color.FromArgb(185, 185, 198)
            };

            _numIdleMin = new NumericUpDown
            {
                Location = new Point(322, 43),
                Size = new Size(68, 24),
                Minimum = 1,
                Maximum = 120,
                Value = AutoEnterIdleMinutes,
                BackColor = Color.FromArgb(40, 40, 48),
                ForeColor = Color.White,
                BorderStyle = BorderStyle.FixedSingle
            };
            _numIdleMin.ValueChanged += (s, e) => AutoEnterIdleMinutes = (int)_numIdleMin.Value;

            _chkStrictIdle = new CheckBox
            {
                Text = "Solo si no hay ventanas/juegos abiertos ni pantalla completa",
                Checked = RequireNoOpenAppsAndLowCpu,
                AutoSize = true,
                Location = new Point(36, 74),
                ForeColor = Color.FromArgb(220, 220, 230)
            };
            _chkStrictIdle.CheckedChanged += (s, e) => { RequireNoOpenAppsAndLowCpu = _chkStrictIdle.Checked; UpdateEnabled(); };

            var lblCpu = new Label
            {
                Text = "No activar si el uso de CPU supera (%):",
                AutoSize = true,
                Location = new Point(54, 102),
                ForeColor = Color.FromArgb(170, 170, 185),
                Font = new Font("Segoe UI", 8.8f)
            };

            _numMaxCpu = new NumericUpDown
            {
                Location = new Point(322, 99),
                Size = new Size(68, 24),
                Minimum = 5,
                Maximum = 90,
                Increment = 5,
                Value = MaxCpuPercentForAutoIdle,
                BackColor = Color.FromArgb(40, 40, 48),
                ForeColor = Color.White,
                BorderStyle = BorderStyle.FixedSingle
            };
            _numMaxCpu.ValueChanged += (s, e) => MaxCpuPercentForAutoIdle = (int)_numMaxCpu.Value;

            var sep1 = new Panel { BackColor = Color.FromArgb(52, 52, 60), Location = new Point(18, 134), Size = new Size(374, 1) };

            _chkAutoWake = new CheckBox
            {
                Text = "Volver a Ultimate automáticamente al usar el PC",
                Checked = AutoWakeOnActivity,
                AutoSize = true,
                Location = new Point(18, 146),
                ForeColor = Color.White,
                Font = new Font("Segoe UI", 9.3f, FontStyle.Bold)
            };
            _chkAutoWake.CheckedChanged += (s, e) => { AutoWakeOnActivity = _chkAutoWake.Checked; UpdateEnabled(); };

            var lblWake = new Label
            {
                Text = "Segundos de uso seguido (ignora roces accidentales):",
                AutoSize = true,
                Location = new Point(36, 175),
                ForeColor = Color.FromArgb(185, 185, 198)
            };

            _numWakeSec = new NumericUpDown
            {
                Location = new Point(322, 172),
                Size = new Size(68, 24),
                Minimum = 3,
                Maximum = 120,
                Value = AutoWakeActiveSeconds,
                BackColor = Color.FromArgb(40, 40, 48),
                ForeColor = Color.White,
                BorderStyle = BorderStyle.FixedSingle
            };
            _numWakeSec.ValueChanged += (s, e) => AutoWakeActiveSeconds = (int)_numWakeSec.Value;

            var sep2 = new Panel { BackColor = Color.FromArgb(52, 52, 60), Location = new Point(18, 208), Size = new Size(374, 1) };

            _chkMediaOnDemand = new CheckBox
            {
                Text = "Cerrar servidor multimedia en Ultimate si no se usa",
                Checked = ManageMediaServerInCinemaMode,
                AutoSize = true,
                Location = new Point(18, 220),
                ForeColor = Color.White,
                Font = new Font("Segoe UI", 9.3f, FontStyle.Bold)
            };
            _chkMediaOnDemand.CheckedChanged += (s, e) => { ManageMediaServerInCinemaMode = _chkMediaOnDemand.Checked; UpdateEnabled(); };

            var lblMediaMin = new Label
            {
                Text = "Minutos de uso en Ultimate antes de cerrarlo:",
                AutoSize = true,
                Location = new Point(36, 249),
                ForeColor = Color.FromArgb(185, 185, 198)
            };

            _numMediaCloseMin = new NumericUpDown
            {
                Location = new Point(322, 246),
                Size = new Size(68, 24),
                Minimum = 1,
                Maximum = 120,
                Value = MediaServerCloseDelayMinutes,
                BackColor = Color.FromArgb(40, 40, 48),
                ForeColor = Color.White,
                BorderStyle = BorderStyle.FixedSingle
            };
            _numMediaCloseMin.ValueChanged += (s, e) => MediaServerCloseDelayMinutes = (int)_numMediaCloseMin.Value;

            var lblMediaNote = new Label
            {
                Text = "Solo se cierra si no hay reproducciones, escaneos ni actualizaciones.\nSe abre automáticamente al entrar en Cinema Mode.",
                AutoSize = true,
                Location = new Point(36, 276),
                ForeColor = Color.FromArgb(148, 148, 162),
                Font = new Font("Segoe UI", 8.2f)
            };

            var btnCancel = new Button
            {
                Text = "Cancelar",
                Location = new Point(228, 318),
                Size = new Size(84, 30),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(45, 45, 52),
                ForeColor = Color.FromArgb(220, 220, 228),
                DialogResult = DialogResult.Cancel,
                Cursor = Cursors.Hand
            };
            btnCancel.FlatAppearance.BorderColor = Color.FromArgb(72, 72, 82);

            var btnSave = new Button
            {
                Text = "Guardar",
                Location = new Point(320, 318),
                Size = new Size(84, 30),
                FlatStyle = FlatStyle.Flat,
                BackColor = Color.FromArgb(245, 158, 11),
                ForeColor = Color.FromArgb(20, 20, 24),
                Font = new Font("Segoe UI", 9.5f, FontStyle.Bold),
                DialogResult = DialogResult.OK,
                Cursor = Cursors.Hand
            };
            btnSave.FlatAppearance.BorderSize = 0;

            Controls.AddRange(new Control[]
            {
                _chkAutoEnter, lblMin, _numIdleMin, _chkStrictIdle, lblCpu, _numMaxCpu,
                sep1, _chkAutoWake, lblWake, _numWakeSec,
                sep2, _chkMediaOnDemand, lblMediaMin, _numMediaCloseMin, lblMediaNote,
                btnCancel, btnSave
            });

            UpdateEnabled();
        }

        private void UpdateEnabled()
        {
            _numIdleMin.Enabled = AutoEnterCinemaOnIdle;
            _chkStrictIdle.Enabled = AutoEnterCinemaOnIdle;
            _numMaxCpu.Enabled = AutoEnterCinemaOnIdle && RequireNoOpenAppsAndLowCpu;
            _numWakeSec.Enabled = AutoWakeOnActivity;
            _numMediaCloseMin.Enabled = ManageMediaServerInCinemaMode;
        }
    }

    public class TrayAppContext : ApplicationContext
    {
        private const string StartupRegPath = @"Software\Microsoft\Windows\CurrentVersion\Run";
        private const string StartupAppName = "CinemaMode";
        private const string PipeCommandFile = "pending_command.txt";

        private readonly string _baseDir;
        private readonly string _configPath;
        private readonly string _sessionPath;
        private readonly string _logPath;
        private readonly JavaScriptSerializer _json;

        private AppConfig _config;
        private SessionState _session;
        private NotifyIcon _trayIcon;
        private ContextMenuStrip _menu;
        private System.Windows.Forms.Timer _syncTimer;
        private GlobalKeybindHook _keybindHook;
        private KeybindSettingsForm _keybindDialog;
        private AutomationSettingsForm _autoDialog;
        private SystemActivityMonitor _activityMonitor;

        private uint _lastObservedInputTick;
        private long _activeStreakStartTick;
        private int _activeInputEvents;
        private long _lastModeChangeTick;
        private long _busyResetTick;
        private bool _userActiveInUltimate;
        private long _mediaServerIdleStartTick;
        private long _lastMediaApiCheckTick;
        private bool _mediaCheckInFlight;

        private Icon _iconPlex;
        private Icon _iconUltimate;
        private Icon _iconOther;

        private Guid _lastActiveScheme = Guid.Empty;
        private bool _isBusy = false;

        // Menu items
        private ModeCardControl _cardPlex;
        private ModeCardControl _cardUltimate;
        private ToolStripMenuItem _miStatus;
        private ToolStripMenuItem _miScreenOffNow;
        private ToolStripMenuItem _miOptScreenOff;
        private ToolStripMenuItem _miOptRgbOff;
        private ToolStripMenuItem _miOptCloseOther;
        private ToolStripMenuItem _miOptAutoStart;
        private ToolStripMenuItem _miAutomation;
        private ToolStripMenuItem _miKeybind;
        private ToolStripMenuItem _miOpenConfig;
        private ToolStripMenuItem _miExit;

        public TrayAppContext(string initialCommand)
        {
            _baseDir = AppDomain.CurrentDomain.BaseDirectory;
            _configPath = Path.Combine(_baseDir, "config.json");
            _sessionPath = Path.Combine(_baseDir, "session_state.json");
            _logPath = Path.Combine(_baseDir, "cinema_mode.log");
            _json = new JavaScriptSerializer { MaxJsonLength = 4 * 1024 * 1024 };

            LoadConfig();
            LoadSession();
            EnsureCleanUltimateOnFreshBoot();
            BuildIcons();
            BuildMenu();
            BuildTrayIcon();

            SystemEvents.SessionEnding += OnSessionEnding;

            if (SynchronizationContext.Current == null)
            {
                SynchronizationContext.SetSynchronizationContext(new WindowsFormsSynchronizationContext());
            }
            _keybindHook = new GlobalKeybindHook(() => TogglePlexAndUltimate());
            _keybindHook.Configure(_config);

            _activityMonitor = new SystemActivityMonitor();
            _activityMonitor.SampleCpuPercent();
            _lastObservedInputTick = SystemActivityMonitor.GetLastInputTick();
            _lastModeChangeTick = Environment.TickCount;
            _busyResetTick = Environment.TickCount;

            _syncTimer = new System.Windows.Forms.Timer { Interval = 2000 };
            _syncTimer.Tick += (s, e) =>
            {
                CheckPendingCommand();
                EvaluateAutomation();
                RefreshUiState();
            };
            _syncTimer.Start();

            RefreshUiState();

            if (!string.IsNullOrEmpty(initialCommand))
            {
                ExecuteCommand(initialCommand);
            }
        }

        private void Log(string msg)
        {
            try
            {
                string line = string.Format("[{0:yyyy-MM-dd HH:mm:ss}] {1}{2}", DateTime.Now, msg, Environment.NewLine);
                File.AppendAllText(_logPath, line, Encoding.UTF8);
            }
            catch { }
        }

        private void LoadConfig()
        {
            try
            {
                if (File.Exists(_configPath))
                {
                    string raw = File.ReadAllText(_configPath, Encoding.UTF8);
                    _config = _json.Deserialize<AppConfig>(raw);
                }
            }
            catch (Exception ex)
            {
                Log("Error leyendo config.json: " + ex.Message);
            }

            if (_config == null)
            {
                _config = new AppConfig();
            }
            if (_config.ProtectedProcessPrefixes == null)
            {
                _config.ProtectedProcessPrefixes = new List<string>();
            }
            if (_config.ManagedApps == null)
            {
                _config.ManagedApps = new List<ManagedAppConfig>();
            }
        }

        private void SaveConfig()
        {
            try
            {
                string raw = FormatJson(_json.Serialize(_config));
                File.WriteAllText(_configPath, raw, Encoding.UTF8);
            }
            catch (Exception ex)
            {
                Log("Error guardando config.json: " + ex.Message);
            }
        }

        private void LoadSession()
        {
            try
            {
                if (File.Exists(_sessionPath))
                {
                    string raw = File.ReadAllText(_sessionPath, Encoding.UTF8);
                    _session = _json.Deserialize<SessionState>(raw);
                }
            }
            catch (Exception ex)
            {
                Log("Error leyendo session_state.json: " + ex.Message);
            }
            if (_session == null)
            {
                _session = new SessionState();
            }
            if (_session.ClosedApps == null)
            {
                _session.ClosedApps = new List<SavedAppEntry>();
            }
        }

        private void SaveSession()
        {
            try
            {
                string raw = FormatJson(_json.Serialize(_session));
                File.WriteAllText(_sessionPath, raw, Encoding.UTF8);
            }
            catch (Exception ex)
            {
                Log("Error guardando session_state.json: " + ex.Message);
            }
        }

        private void ClearSession()
        {
            _session = new SessionState();
            try
            {
                if (File.Exists(_sessionPath)) File.Delete(_sessionPath);
            }
            catch { }
        }

        private void BuildIcons()
        {
            // Modo Plex: llamativo (fondo dorado/ámbar brillante relleno + triángulo oscuro de alto contraste)
            _iconPlex = CreatePlexAlertIcon();
            // Ultimate Performance: discreto en gris oscuro/medio para pasar desapercibido sin perderse
            _iconUltimate = CreateBadgeIcon(Color.FromArgb(40, 42, 46), Color.FromArgb(156, 163, 175), "bolt");
            // Otro plan: neutro gris suave
            _iconOther = CreateBadgeIcon(Color.FromArgb(34, 36, 40), Color.FromArgb(115, 122, 134), "dot");
        }

        private Icon CreatePlexAlertIcon()
        {
            using (Bitmap bmp = new Bitmap(32, 32))
            using (Graphics g = Graphics.FromImage(bmp))
            {
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.Clear(Color.Transparent);

                // Solid bright Plex amber/gold circle so it stands out immediately in the taskbar
                using (SolidBrush bgBrush = new SolidBrush(Color.FromArgb(245, 158, 11)))
                using (Pen ringPen = new Pen(Color.FromArgb(255, 214, 102), 1.8f))
                {
                    g.FillEllipse(bgBrush, 1, 1, 30, 30);
                    g.DrawEllipse(ringPen, 2, 2, 28, 28);
                }

                // Crisp dark play triangle inside
                using (SolidBrush fgBrush = new SolidBrush(Color.FromArgb(22, 22, 26)))
                {
                    Point[] tri = new Point[]
                    {
                        new Point(12, 8),
                        new Point(24, 16),
                        new Point(12, 24)
                    };
                    g.FillPolygon(fgBrush, tri);
                }

                IntPtr hIcon = bmp.GetHicon();
                try
                {
                    using (Icon temp = Icon.FromHandle(hIcon))
                    {
                        return (Icon)temp.Clone();
                    }
                }
                finally
                {
                    NativeMethods.DestroyIcon(hIcon);
                }
            }
        }

        private Icon CreateBadgeIcon(Color bg, Color fg, string shape)
        {
            using (Bitmap bmp = new Bitmap(32, 32))
            using (Graphics g = Graphics.FromImage(bmp))
            {
                g.SmoothingMode = SmoothingMode.AntiAlias;
                g.Clear(Color.Transparent);

                // Rounded background circle
                using (SolidBrush bgBrush = new SolidBrush(bg))
                using (Pen borderPen = new Pen(fg, 2.2f))
                {
                    g.FillEllipse(bgBrush, 2, 2, 28, 28);
                    g.DrawEllipse(borderPen, 2, 2, 28, 28);
                }

                using (SolidBrush fgBrush = new SolidBrush(fg))
                {
                    if (shape == "play")
                    {
                        Point[] tri = new Point[]
                        {
                            new Point(12, 9),
                            new Point(23, 16),
                            new Point(12, 23)
                        };
                        g.FillPolygon(fgBrush, tri);
                    }
                    else if (shape == "bolt")
                    {
                        Point[] bolt = new Point[]
                        {
                            new Point(18, 6),
                            new Point(10, 17),
                            new Point(16, 17),
                            new Point(14, 26),
                            new Point(22, 14),
                            new Point(16, 14)
                        };
                        g.FillPolygon(fgBrush, bolt);
                    }
                    else
                    {
                        g.FillEllipse(fgBrush, 10, 10, 12, 12);
                    }
                }

                IntPtr hIcon = bmp.GetHicon();
                try
                {
                    using (Icon temp = Icon.FromHandle(hIcon))
                    {
                        return (Icon)temp.Clone();
                    }
                }
                finally
                {
                    NativeMethods.DestroyIcon(hIcon);
                }
            }
        }

        private void BuildMenu()
        {
            _menu = new ContextMenuStrip
            {
                Renderer = new DarkMenuRenderer(),
                ShowImageMargin = true,
                Font = new Font("Segoe UI", 9.0f, FontStyle.Regular)
            };

            // Two large side-by-side mode cards at the top
            var cardsPanel = new Panel
            {
                BackColor = Color.FromArgb(30, 30, 34),
                Size = new Size(302, 86),
                Margin = Padding.Empty,
                Padding = Padding.Empty
            };

            _cardPlex = new ModeCardControl
            {
                Title = "Cinema Mode",
                Subtitle = "Ahorro y cine",
                IconShape = "play",
                AccentColor = Color.FromArgb(245, 158, 11),
                ActiveFillColor = Color.FromArgb(62, 42, 12),
                Location = new Point(6, 6),
                Size = new Size(141, 74)
            };
            _cardPlex.Click += (s, e) =>
            {
                _menu.Close();
                ActivatePlexMode();
            };

            _cardUltimate = new ModeCardControl
            {
                Title = "Ultimate",
                Subtitle = "Uso normal",
                IconShape = "bolt",
                AccentColor = Color.FromArgb(156, 163, 175),
                ActiveFillColor = Color.FromArgb(52, 54, 62),
                Location = new Point(155, 6),
                Size = new Size(141, 74)
            };
            _cardUltimate.Click += (s, e) =>
            {
                _menu.Close();
                ActivateNormalMode(_config.UltimatePerformancePlanGuid, "Ultimate Performance");
            };

            cardsPanel.Controls.Add(_cardPlex);
            cardsPanel.Controls.Add(_cardUltimate);

            var cardsHost = new ToolStripControlHost(cardsPanel)
            {
                Margin = Padding.Empty,
                Padding = Padding.Empty,
                AutoSize = false,
                Size = cardsPanel.Size
            };

            _miStatus = new ToolStripMenuItem("Estado: cargando...") { Enabled = false };
            _miStatus.Font = new Font("Segoe UI", 8.5f, FontStyle.Regular);

            _miScreenOffNow = new ToolStripMenuItem("Apagar pantalla ahora", null, (s, e) =>
            {
                Task.Delay(600).ContinueWith(_ => NativeMethods.TurnOffMonitors());
            });

            _miOptScreenOff = new ToolStripMenuItem("Apagar pantalla al activar Cinema Mode")
            {
                CheckOnClick = true,
                Checked = _config.TurnOffDisplayInCinemaMode
            };
            _miOptScreenOff.Click += (s, e) =>
            {
                _config.TurnOffDisplayInCinemaMode = _miOptScreenOff.Checked;
                SaveConfig();
            };

            _miOptRgbOff = new ToolStripMenuItem("Apagar luces RGB (teclado / mouse)")
            {
                CheckOnClick = true,
                Checked = _config.TurnOffPeripheralsRgbInCinemaMode
            };
            _miOptRgbOff.Click += (s, e) =>
            {
                _config.TurnOffPeripheralsRgbInCinemaMode = _miOptRgbOff.Checked;
                SaveConfig();
            };

            _miOptCloseOther = new ToolStripMenuItem("Cerrar también navegadores/ventanas abiertas")
            {
                CheckOnClick = true,
                Checked = _config.CloseOtherUserWindows
            };
            _miOptCloseOther.Click += (s, e) =>
            {
                _config.CloseOtherUserWindows = _miOptCloseOther.Checked;
                SaveConfig();
            };

            _miOptAutoStart = new ToolStripMenuItem("Iniciar con Windows")
            {
                CheckOnClick = true,
                Checked = IsAutoStartEnabled()
            };
            _miOptAutoStart.Click += (s, e) => SetAutoStart(_miOptAutoStart.Checked);

            _miAutomation = new ToolStripMenuItem("Automatización...", null, (s, e) => OpenAutomationSettings());
            _miKeybind = new ToolStripMenuItem("Atajo de teclado...", null, (s, e) => OpenKeybindSettings());

            _miOpenConfig = new ToolStripMenuItem("Editar lista de apps (config.json)", null, (s, e) =>
            {
                try
                {
                    Process.Start("notepad.exe", "\"" + _configPath + "\"");
                }
                catch { }
            });

            var miReloadConfig = new ToolStripMenuItem("Recargar configuración", null, (s, e) =>
            {
                LoadConfig();
                if (_keybindHook != null) _keybindHook.Configure(_config);
                RefreshUiState();
                ShowBalloon("Cinema Mode", "Configuración recargada.");
            });

            _miExit = new ToolStripMenuItem("Salir", null, (s, e) => ExitApp());

            _menu.Items.Add(cardsHost);
            _menu.Items.Add(_miStatus);
            _menu.Items.Add(new ToolStripSeparator());
            _menu.Items.Add(_miScreenOffNow);
            _menu.Items.Add(new ToolStripSeparator());
            _menu.Items.Add(_miOptScreenOff);
            _menu.Items.Add(_miOptRgbOff);
            _menu.Items.Add(_miOptCloseOther);
            _menu.Items.Add(_miOptAutoStart);
            _menu.Items.Add(_miAutomation);
            _menu.Items.Add(_miKeybind);
            _menu.Items.Add(_miOpenConfig);
            _menu.Items.Add(miReloadConfig);
            _menu.Items.Add(new ToolStripSeparator());
            _menu.Items.Add(_miExit);

            _menu.Opening += (s, e) => RefreshUiState();
        }

        private void BuildTrayIcon()
        {
            _trayIcon = new NotifyIcon
            {
                Icon = _iconOther,
                Visible = true,
                ContextMenuStrip = _menu,
                Text = "Cinema Mode — Cargando..."
            };

            _trayIcon.MouseUp += (s, e) =>
            {
                if (e.Button == MouseButtons.Left)
                {
                    ShowContextMenuAtCursor();
                }
                else if (e.Button == MouseButtons.Middle)
                {
                    TogglePlexAndUltimate();
                }
            };
        }

        private void ShowContextMenuAtCursor()
        {
            try
            {
                RefreshUiState();
                // Standard WinForms trick to show NotifyIcon context menu cleanly on left click
                var mi = typeof(NotifyIcon).GetMethod("ShowContextMenu",
                    System.Reflection.BindingFlags.Instance | System.Reflection.BindingFlags.NonPublic);
                if (mi != null)
                {
                    mi.Invoke(_trayIcon, null);
                }
            }
            catch
            {
                _menu.Show(Cursor.Position);
            }
        }

        private Guid ParseGuid(string s)
        {
            Guid g;
            return Guid.TryParse(s, out g) ? g : Guid.Empty;
        }

        private bool IsProcessRunning(string prefix)
        {
            try
            {
                return Process.GetProcesses().Any(p =>
                    p.ProcessName.StartsWith(prefix, StringComparison.OrdinalIgnoreCase));
            }
            catch
            {
                return false;
            }
        }

        private void RefreshUiState()
        {
            Guid active = NativeMethods.GetActivePowerScheme();
            Guid cinemaGuid = ParseGuid(_config.CinemaPlanGuid);
            Guid ultimateGuid = ParseGuid(_config.UltimatePerformancePlanGuid);

            bool isCinema = active == cinemaGuid;
            bool isUltimate = active == ultimateGuid;

            if (_cardPlex != null)
            {
                _cardPlex.IsActive = isCinema;
                _cardPlex.Subtitle = isCinema ? "ACTIVO" : "Ahorro y cine";
                _cardPlex.Invalidate();
            }
            if (_cardUltimate != null)
            {
                _cardUltimate.IsActive = isUltimate;
                _cardUltimate.Subtitle = isUltimate ? "ACTIVO" : "Uso normal";
                _cardUltimate.Invalidate();
            }

            _miOptScreenOff.Checked = _config.TurnOffDisplayInCinemaMode;
            _miOptRgbOff.Checked = _config.TurnOffPeripheralsRgbInCinemaMode;
            _miOptCloseOther.Checked = _config.CloseOtherUserWindows;
            _miOptAutoStart.Checked = IsAutoStartEnabled();
            if (_miAutomation != null)
            {
                string autoSummary = _config.AutoEnterCinemaOnIdle
                    ? string.Format("Auto {0}m", Math.Max(1, _config.AutoEnterIdleMinutes))
                    : "Manual";
                if (_config.AutoWakeOnActivity)
                {
                    autoSummary += string.Format(" / Wake {0}s", Math.Max(3, _config.AutoWakeActiveSeconds));
                }
                _miAutomation.Text = "Automatización (" + autoSummary + ")...";
            }
            if (_miKeybind != null)
            {
                string kb = KeyNameHelper.FormatKeybind(
                    _config.EnableGlobalHotkey, _config.HotkeyVk,
                    _config.HotkeyCtrl, _config.HotkeyAlt, _config.HotkeyShift, _config.HotkeyWin,
                    _config.HotkeyDoubleTap);
                _miKeybind.Text = "Atajo de teclado (" + kb + ")...";
            }

            bool mediaUp = IsProcessRunning("Plex Media Server");
            bool dlUp = IsProcessRunning("qbittorrent");

            string modeName = isCinema ? "Cinema Mode" : (isUltimate ? "Ultimate Performance" : "Otro plan");
            string pausedInfo = (_session != null && _session.ClosedApps.Count > 0)
                ? string.Format(" | Pausadas: {0}", _session.ClosedApps.Count)
                : "";

            _miStatus.Text = string.Format("{0} | Media: {1} | Descargas: {2}{3}",
                modeName,
                mediaUp ? "ON" : "OFF",
                dlUp ? "ON" : "OFF",
                pausedInfo);

            if (active != _lastActiveScheme || _trayIcon.Icon == null)
            {
                _lastActiveScheme = active;
                _trayIcon.Icon = isCinema ? _iconPlex : (isUltimate ? _iconUltimate : _iconOther);
            }

            string tip = string.Format("{0}\nMedia: {1} | Descargas: {2}",
                modeName,
                mediaUp ? "Activo" : "Inactivo",
                dlUp ? "Activas" : "No");
            if (tip.Length > 63) tip = tip.Substring(0, 63);
            _trayIcon.Text = tip;
        }

        private void TogglePlexAndUltimate()
        {
            Guid active = NativeMethods.GetActivePowerScheme();
            Guid cinemaGuid = ParseGuid(_config.CinemaPlanGuid);
            if (active == cinemaGuid)
            {
                ActivateNormalMode(_config.UltimatePerformancePlanGuid, "Ultimate Performance");
            }
            else
            {
                ActivatePlexMode();
            }
        }

        private async void ActivatePlexMode()
        {
            if (_isBusy) return;
            _isBusy = true;
            try
            {
                LoadConfig();
                Guid cinemaGuid = ParseGuid(_config.CinemaPlanGuid);
                Guid currentGuid = NativeMethods.GetActivePowerScheme();

                Log("Activando Cinema Mode...");
                bool switched = NativeMethods.SetActivePowerScheme(cinemaGuid);
                if (!switched)
                {
                    // Fallback via powercfg
                    RunPowerCfg("/setactive " + _config.CinemaPlanGuid);
                }

                if (_session == null) _session = new SessionState();
                SavedSenseiState existingSensei = _session.SenseiRgb;
                SavedSenseiState capturedSensei = existingSensei;
                bool corsairOff = _session.CorsairBlackedOut;

                List<SavedAppEntry> closedNow = await Task.Run(() =>
                {
                    var list = CloseNonVitalApps();
                    if (_config.ManageMediaServerInCinemaMode)
                    {
                        EnsureMediaServerStarted();
                    }
                    if (_config.SleepStreamDockInCinemaMode)
                    {
                        Thread.Sleep(400);
                        StreamDockController.PutToSleep(Log);
                    }
                    if (_config.TurnOffPeripheralsRgbInCinemaMode)
                    {
                        if (StreamDockController.SetCorsairBlackout(Log))
                        {
                            corsairOff = true;
                        }
                        capturedSensei = StreamDockController.TurnOffSenseiAndCapture(existingSensei, Log);
                    }
                    return list;
                });

                if (closedNow.Count > 0 || corsairOff || (capturedSensei != null && capturedSensei.Saved))
                {
                    if (string.IsNullOrEmpty(_session.PreviousPlanGuid) && currentGuid != cinemaGuid)
                    {
                        _session.PreviousPlanGuid = currentGuid.ToString();
                    }
                    _session.SavedAt = DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss");
                    _session.CorsairBlackedOut = corsairOff;
                    _session.SenseiRgb = capturedSensei;

                    foreach (var entry in closedNow)
                    {
                        bool exists = _session.ClosedApps.Any(x =>
                            string.Equals(x.DisplayName, entry.DisplayName, StringComparison.OrdinalIgnoreCase));
                        if (!exists)
                        {
                            _session.ClosedApps.Add(entry);
                        }
                    }
                    SaveSession();
                }

                RefreshUiState();

                string summary = closedNow.Count > 0
                    ? string.Format("Cinema Mode activado. Apps pausadas ({0}): {1}.",
                        closedNow.Count,
                        string.Join(", ", closedNow.Select(a => a.DisplayName).Take(5)))
                    : "Cinema Mode activado (bajo consumo).";

                ShowBalloon("Cinema Mode", summary);

                _lastModeChangeTick = Environment.TickCount;
                _lastObservedInputTick = SystemActivityMonitor.GetLastInputTick();
                _activeStreakStartTick = 0;
                _activeInputEvents = 0;
                _userActiveInUltimate = false;
                _mediaServerIdleStartTick = 0;

                if (_config.TurnOffDisplayInCinemaMode)
                {
                    int delay = Math.Max(500, _config.TurnOffDisplayDelayMs);
                    await Task.Delay(delay);
                    // Only turn off if still in Cinema Mode
                    if (NativeMethods.GetActivePowerScheme() == cinemaGuid)
                    {
                        NativeMethods.TurnOffMonitors();
                    }
                }
            }
            catch (Exception ex)
            {
                Log("Error en ActivatePlexMode: " + ex.Message);
            }
            finally
            {
                _isBusy = false;
                RefreshUiState();
            }
        }

        private async void ActivateNormalMode(string targetPlanGuidStr, string label)
        {
            if (_isBusy) return;
            _isBusy = true;
            try
            {
                LoadConfig();
                Guid targetGuid = ParseGuid(targetPlanGuidStr);
                Log("Cambiando a " + label + "...");

                bool switched = NativeMethods.SetActivePowerScheme(targetGuid);
                if (!switched)
                {
                    RunPowerCfg("/setactive " + targetPlanGuidStr);
                }

                int restoredCount = 0;
                var appsToRestore = (_config.RestoreAppsOnExitCinemaMode && _session != null && _session.ClosedApps != null)
                    ? _session.ClosedApps.ToList()
                    : new List<SavedAppEntry>();
                var senseiToRestore = (_session != null) ? _session.SenseiRgb : null;
                bool restoreCorsair = (_session != null && _session.CorsairBlackedOut) || _config.TurnOffPeripheralsRgbInCinemaMode;

                ClearSession();

                restoredCount = await Task.Run(() =>
                {
                    if (_config.SleepStreamDockInCinemaMode)
                    {
                        StreamDockController.WakeUp(Log);
                        Thread.Sleep(150);
                    }
                    if (_config.TurnOffPeripheralsRgbInCinemaMode)
                    {
                        if (restoreCorsair)
                        {
                            StreamDockController.RestoreCorsairHardwareMode(Log);
                        }
                        if (senseiToRestore != null && senseiToRestore.Saved)
                        {
                            StreamDockController.RestoreSensei(senseiToRestore, Log);
                        }
                    }
                    return appsToRestore.Count > 0 ? RestoreClosedApps(appsToRestore) : 0;
                });

                _lastModeChangeTick = Environment.TickCount;
                _lastObservedInputTick = SystemActivityMonitor.GetLastInputTick();
                _activeStreakStartTick = 0;
                _activeInputEvents = 0;
                _busyResetTick = Environment.TickCount;
                _userActiveInUltimate = true;
                _mediaServerIdleStartTick = Environment.TickCount;

                RefreshUiState();

                string msg = restoredCount > 0
                    ? string.Format("{0} activado. Se restauraron {1} aplicaciones.", label, restoredCount)
                    : string.Format("{0} activado.", label);
                ShowBalloon(label, msg);
            }
            catch (Exception ex)
            {
                Log("Error en ActivateNormalMode: " + ex.Message);
            }
            finally
            {
                _isBusy = false;
                RefreshUiState();
            }
        }

        private bool IsProtectedProcess(string processName, string exePath)
        {
            if (string.IsNullOrEmpty(processName)) return true;

            // Always hard-protect core apps
            string[] hardProtected = new[]
            {
                "Plex", "qbittorrent", "CinemaMode", "PlexModeTray", "explorer", "dwm", "csrss", "winlogon",
                "svchost", "System", "Idle", "Registry", "smss", "services", "lsass", "sihost",
                "taskhostw", "ctfmon", "fontdrvhost", "SearchHost", "StartMenuExperienceHost",
                "ShellExperienceHost", "RuntimeBroker", "TextInputHost", "SecurityHealth",
                "conhost", "dllhost", "ApplicationFrameHost", "WmiPrvSE", "audiodg"
            };

            foreach (string hp in hardProtected)
            {
                if (processName.StartsWith(hp, StringComparison.OrdinalIgnoreCase))
                    return true;
            }

            if (_config.ProtectedProcessPrefixes != null)
            {
                foreach (string pref in _config.ProtectedProcessPrefixes)
                {
                    if (!string.IsNullOrWhiteSpace(pref) &&
                        processName.StartsWith(pref.Trim(), StringComparison.OrdinalIgnoreCase))
                    {
                        return true;
                    }
                }
            }

            if (!string.IsNullOrEmpty(exePath))
            {
                string winDir = Environment.GetFolderPath(Environment.SpecialFolder.Windows);
                if (exePath.StartsWith(winDir, StringComparison.OrdinalIgnoreCase))
                {
                    return true;
                }
            }

            return false;
        }

        private string SafeGetProcessPath(Process p)
        {
            try
            {
                return p.MainModule != null ? p.MainModule.FileName : null;
            }
            catch
            {
                return null;
            }
        }

        private List<SavedAppEntry> CloseNonVitalApps()
        {
            var closed = new List<SavedAppEntry>();
            var handledProcessNames = new HashSet<string>(StringComparer.OrdinalIgnoreCase);

            // 1. Close configured managed apps (Discord, VSD Craft, Steam, Spotify, PowerToys, etc.)
            foreach (var app in _config.ManagedApps)
            {
                if (!app.Enabled || app.ProcessNames == null || app.ProcessNames.Count == 0) continue;

                var matching = new List<Process>();
                string discoveredPath = null;

                foreach (string pName in app.ProcessNames)
                {
                    handledProcessNames.Add(pName);
                    try
                    {
                        var procs = Process.GetProcessesByName(pName);
                        foreach (var pr in procs)
                        {
                            string path = SafeGetProcessPath(pr);
                            if (IsProtectedProcess(pr.ProcessName, path)) continue;
                            matching.Add(pr);
                            if (discoveredPath == null && !string.IsNullOrEmpty(path))
                            {
                                discoveredPath = path;
                            }
                        }
                    }
                    catch { }
                }

                if (matching.Count == 0) continue;

                string launchPath = !string.IsNullOrWhiteSpace(app.LaunchPath)
                    ? Environment.ExpandEnvironmentVariables(app.LaunchPath)
                    : discoveredPath;

                Log("Cerrando app gestionada: " + app.Name + " (" + matching.Count + " procesos)");

                // Graceful close first
                foreach (var pr in matching)
                {
                    try { pr.CloseMainWindow(); } catch { }
                }

                Thread.Sleep(900);

                // Force kill remaining if allowed
                if (app.ForceKillAfterGraceful)
                {
                    foreach (var pr in matching)
                    {
                        try
                        {
                            if (!pr.HasExited)
                            {
                                pr.Kill();
                            }
                        }
                        catch { }
                    }
                }

                if (!string.IsNullOrEmpty(launchPath) &&
                    File.Exists(launchPath) &&
                    launchPath.IndexOf(@"\WindowsApps\", StringComparison.OrdinalIgnoreCase) < 0)
                {
                    closed.Add(new SavedAppEntry
                    {
                        DisplayName = app.Name,
                        ProcessName = app.ProcessNames[0],
                        LaunchPath = launchPath,
                        LaunchArgs = app.LaunchArgs ?? ""
                    });
                }
            }

            // 2. Optionally close other visible user desktop windows (gracefully!)
            if (_config.CloseOtherUserWindows)
            {
                var browserNames = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
                {
                    "chrome", "msedge", "brave", "opera", "vivaldi"
                };

                var groups = new Dictionary<string, List<Process>>(StringComparer.OrdinalIgnoreCase);
                foreach (var pr in Process.GetProcesses())
                {
                    try
                    {
                        if (pr.MainWindowHandle == IntPtr.Zero || string.IsNullOrWhiteSpace(pr.MainWindowTitle))
                            continue;
                        if (handledProcessNames.Contains(pr.ProcessName))
                            continue;

                        string path = SafeGetProcessPath(pr);
                        if (string.IsNullOrEmpty(path)) continue;
                        if (path.IndexOf(@"\WindowsApps\", StringComparison.OrdinalIgnoreCase) >= 0) continue;
                        if (IsProtectedProcess(pr.ProcessName, path)) continue;

                        if (!groups.ContainsKey(pr.ProcessName))
                        {
                            groups[pr.ProcessName] = new List<Process>();
                        }
                        groups[pr.ProcessName].Add(pr);
                    }
                    catch { }
                }

                foreach (var kvp in groups)
                {
                    string procName = kvp.Key;
                    var procs = kvp.Value;
                    string exePath = SafeGetProcessPath(procs[0]);
                    if (string.IsNullOrEmpty(exePath) || !File.Exists(exePath)) continue;

                    Log("Cerrando ventana de usuario suavemente: " + procName);
                    foreach (var pr in procs)
                    {
                        try { pr.CloseMainWindow(); } catch { }
                    }

                    // Wait up to 3 seconds for graceful exit (never force-kill arbitrary user apps to avoid losing unsaved work!)
                    bool exited = false;
                    for (int i = 0; i < 12; i++)
                    {
                        Thread.Sleep(250);
                        if (procs.All(p => { try { return p.HasExited; } catch { return true; } }))
                        {
                            exited = true;
                            break;
                        }
                    }

                    if (exited)
                    {
                        string args = browserNames.Contains(procName) ? "--restore-last-session" : "";
                        closed.Add(new SavedAppEntry
                        {
                            DisplayName = procName,
                            ProcessName = procName,
                            LaunchPath = exePath,
                            LaunchArgs = args
                        });
                    }
                    else
                    {
                        Log("Se omitió cierre forzado de " + procName + " (puede tener cambios sin guardar).");
                    }
                }
            }

            return closed;
        }

        private int RestoreClosedApps(List<SavedAppEntry> apps)
        {
            int count = 0;
            foreach (var app in apps)
            {
                try
                {
                    if (string.IsNullOrWhiteSpace(app.LaunchPath) || !File.Exists(app.LaunchPath))
                        continue;

                    if (!string.IsNullOrWhiteSpace(app.ProcessName) &&
                        Process.GetProcessesByName(app.ProcessName).Length > 0)
                    {
                        continue;
                    }

                    Log("Restaurando app: " + app.DisplayName + " -> " + app.LaunchPath + " " + app.LaunchArgs);
                    var psi = new ProcessStartInfo
                    {
                        FileName = app.LaunchPath,
                        Arguments = app.LaunchArgs ?? "",
                        WorkingDirectory = Path.GetDirectoryName(app.LaunchPath),
                        UseShellExecute = true
                    };
                    Process.Start(psi);
                    count++;
                    Thread.Sleep(350);
                }
                catch (Exception ex)
                {
                    Log("Error restaurando " + app.DisplayName + ": " + ex.Message);
                }
            }
            return count;
        }

        private void RunPowerCfg(string args)
        {
            try
            {
                var psi = new ProcessStartInfo
                {
                    FileName = "powercfg.exe",
                    Arguments = args,
                    CreateNoWindow = true,
                    UseShellExecute = false,
                    WindowStyle = ProcessWindowStyle.Hidden
                };
                using (var p = Process.Start(psi))
                {
                    if (p != null) p.WaitForExit(3000);
                }
            }
            catch { }
        }

        private void ShowBalloon(string title, string text)
        {
            if (!_config.ShowNotifications || _trayIcon == null) return;
            try
            {
                _trayIcon.BalloonTipTitle = title;
                _trayIcon.BalloonTipText = text;
                _trayIcon.BalloonTipIcon = ToolTipIcon.Info;
                _trayIcon.ShowBalloonTip(3500);
            }
            catch { }
        }

        private bool IsAutoStartEnabled()
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(StartupRegPath, false))
                {
                    if (key == null) return false;
                    object val = key.GetValue(StartupAppName);
                    return val != null && !string.IsNullOrWhiteSpace(val.ToString());
                }
            }
            catch
            {
                return false;
            }
        }

        private void SetAutoStart(bool enable)
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(StartupRegPath, true))
                {
                    if (key == null) return;
                    if (enable)
                    {
                        string exePath = Application.ExecutablePath;
                        key.SetValue(StartupAppName, "\"" + exePath + "\"");
                    }
                    else
                    {
                        key.DeleteValue(StartupAppName, false);
                    }
                }
            }
            catch (Exception ex)
            {
                Log("Error configurando inicio automático: " + ex.Message);
            }
        }

        private void CheckPendingCommand()
        {
            string cmdFile = Path.Combine(_baseDir, PipeCommandFile);
            if (!File.Exists(cmdFile)) return;
            try
            {
                string cmd = File.ReadAllText(cmdFile, Encoding.UTF8).Trim();
                File.Delete(cmdFile);
                if (!string.IsNullOrEmpty(cmd))
                {
                    ExecuteCommand(cmd);
                }
            }
            catch { }
        }

        private void ExecuteCommand(string cmd)
        {
            switch (cmd.ToLowerInvariant())
            {
                case "--cinema":
                case "--plex":
                    ActivatePlexMode();
                    break;
                case "--normal":
                case "--ultimate":
                    ActivateNormalMode(_config.UltimatePerformancePlanGuid, "Ultimate Performance");
                    break;
                case "--toggle":
                    TogglePlexAndUltimate();
                    break;
            }
        }

        private void EnsureMediaServerStarted()
        {
            try
            {
                if (IsProcessRunning("Plex Media Server")) return;
                string exe = _config.MediaServerExePath;
                if (string.IsNullOrWhiteSpace(exe))
                    exe = @"C:\Program Files\Plex\Plex Media Server\Plex Media Server.exe";
                if (!File.Exists(exe)) return;

                Log("Iniciando servidor multimedia para Cinema Mode...");
                var psi = new ProcessStartInfo
                {
                    FileName = exe,
                    WorkingDirectory = Path.GetDirectoryName(exe),
                    UseShellExecute = true
                };
                Process.Start(psi);
            }
            catch (Exception ex)
            {
                Log("Error iniciando servidor multimedia: " + ex.Message);
            }
        }

        private string GetMediaServerLocalToken()
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(@"Software\Plex, Inc.\Plex Media Server", false))
                {
                    if (key == null) return null;
                    object val = key.GetValue("PlexOnlineToken");
                    return val != null ? val.ToString() : null;
                }
            }
            catch
            {
                return null;
            }
        }

        private int QueryMediaContainerSize(string endpoint, string token)
        {
            try
            {
                string url = string.Format("http://127.0.0.1:32400{0}?X-Plex-Token={1}", endpoint, Uri.EscapeDataString(token));
                var req = (System.Net.HttpWebRequest)System.Net.WebRequest.Create(url);
                req.Timeout = 3000;
                req.ReadWriteTimeout = 3000;
                req.Method = "GET";
                using (var resp = (System.Net.HttpWebResponse)req.GetResponse())
                using (var sr = new StreamReader(resp.GetResponseStream(), Encoding.UTF8))
                {
                    string xml = sr.ReadToEnd();
                    var m = System.Text.RegularExpressions.Regex.Match(xml, @"size\s*=\s*""(\d+)""");
                    if (m.Success)
                    {
                        int sz;
                        if (int.TryParse(m.Groups[1].Value, out sz)) return sz;
                    }
                }
            }
            catch { }
            return -1; // fail-safe: unknown -> treat as busy
        }

        private bool IsMediaServerSafeToClose(out string busyReason)
        {
            busyReason = null;

            // 1. Check for active updaters, installers, scanners, or transcoders
            try
            {
                foreach (var p in Process.GetProcesses())
                {
                    string n = p.ProcessName;
                    if (n.StartsWith("PlexMediaServer", StringComparison.OrdinalIgnoreCase) ||
                        string.Equals(n, "Plex Media Scanner", StringComparison.OrdinalIgnoreCase) ||
                        string.Equals(n, "PlexTranscoder", StringComparison.OrdinalIgnoreCase) ||
                        string.Equals(n, "Plex Commercial Skipper", StringComparison.OrdinalIgnoreCase) ||
                        string.Equals(n, "PlexRelay", StringComparison.OrdinalIgnoreCase))
                    {
                        busyReason = "proceso activo (" + n + ")";
                        return false;
                    }
                }
            }
            catch
            {
                busyReason = "error verificando procesos";
                return false;
            }

            // 2. Query local API for active playback sessions AND active background activities/updates
            string token = GetMediaServerLocalToken();
            if (string.IsNullOrEmpty(token))
            {
                busyReason = "sin token local";
                return false;
            }

            int sessions = QueryMediaContainerSize("/status/sessions", token);
            if (sessions != 0)
            {
                busyReason = sessions > 0 ? (sessions + " reproducción(es) activa(s)") : "API de sesiones no disponible";
                return false;
            }

            int activities = QueryMediaContainerSize("/activities", token);
            if (activities != 0)
            {
                busyReason = activities > 0 ? (activities + " tarea(s)/actualización en curso") : "API de actividades no disponible";
                return false;
            }

            return true;
        }

        private void StopMediaServerGracefully()
        {
            try
            {
                var pmsProcs = Process.GetProcessesByName("Plex Media Server");
                if (pmsProcs.Length == 0) return;

                string reason;
                if (!IsMediaServerSafeToClose(out reason))
                {
                    Log("Servidor multimedia omitido (no se cierra): " + reason);
                    return;
                }

                Log("Cerrando servidor multimedia de forma segura (sin reproducción ni tareas activas)...");
                foreach (var p in pmsProcs)
                {
                    try
                    {
                        // Graceful WM_CLOSE to tray window only — NEVER force-kill so DB/updates never corrupt!
                        bool sent = SystemActivityMonitor.SendGracefulCloseToProcess(p.Id, "PlexMediaServer_TrayIconClass");
                        if (!sent)
                        {
                            SystemActivityMonitor.SendGracefulCloseToProcess(p.Id, null);
                        }
                    }
                    catch { }
                }
            }
            catch (Exception ex)
            {
                Log("Error cerrando servidor multimedia: " + ex.Message);
            }
        }

        private void CheckAutoCloseMediaServerInUltimate(long now, bool userIsActiveNow)
        {
            if (!_config.ManageMediaServerInCinemaMode) return;

            if (!IsProcessRunning("Plex Media Server"))
            {
                _mediaServerIdleStartTick = 0;
                return;
            }

            if (userIsActiveNow)
            {
                _userActiveInUltimate = true;
            }

            // Only close media server if user has actually started using the PC in Ultimate
            // (so booting the PC without touching it keeps media server open until Auto-Cinema Mode kicks in!)
            if (!_userActiveInUltimate)
            {
                _mediaServerIdleStartTick = 0;
                return;
            }

            if (_mediaServerIdleStartTick == 0)
            {
                _mediaServerIdleStartTick = now;
                return;
            }

            // Periodically check (every 30s) if media server is busy; if busy, reset timer
            if (!_mediaCheckInFlight && unchecked(now - _lastMediaApiCheckTick) >= 30000)
            {
                _lastMediaApiCheckTick = now;
                _mediaCheckInFlight = true;
                long delayMs = (long)Math.Max(1, _config.MediaServerCloseDelayMinutes) * 60000L;
                long elapsed = unchecked(now - _mediaServerIdleStartTick);

                Task.Run(() =>
                {
                    try
                    {
                        string reason;
                        bool safe = IsMediaServerSafeToClose(out reason);
                        if (!safe)
                        {
                            // Reset countdown while streaming, scanning, or updating!
                            _mediaServerIdleStartTick = Environment.TickCount;
                        }
                        else if (elapsed >= delayMs)
                        {
                            StopMediaServerGracefully();
                            _mediaServerIdleStartTick = 0;
                        }
                    }
                    finally
                    {
                        _mediaCheckInFlight = false;
                    }
                });
            }
        }

        private void EvaluateAutomation()
        {
            if (_isBusy) return;
            // Don't auto-switch while user has settings dialog open
            if ((_keybindDialog != null && !_keybindDialog.IsDisposed) ||
                (_autoDialog != null && !_autoDialog.IsDisposed))
                return;

            double cpu = _activityMonitor.SampleCpuPercent();
            long now = Environment.TickCount;

            // Brief cooldown after any mode switch
            if (unchecked(now - _lastModeChangeTick) < 6000)
                return;

            Guid active = NativeMethods.GetActivePowerScheme();
            Guid cinemaGuid = ParseGuid(_config.CinemaPlanGuid);
            bool inCinema = (active == cinemaGuid);

            if (!inCinema)
            {
                // Reset wake streak when not in Cinema Mode
                _activeStreakStartTick = 0;
                _activeInputEvents = 0;

                uint currentInputTick = SystemActivityMonitor.GetLastInputTick();
                uint idleMs = SystemActivityMonitor.GetIdleMs();
                bool recentInput = (currentInputTick != _lastObservedInputTick) || (idleMs < 5000);
                _lastObservedInputTick = currentInputTick;

                string blockingApp;
                bool hasOpenWindows = SystemActivityMonitor.HasActiveUserWindows(out blockingApp);
                bool fullscreenBusy = SystemActivityMonitor.IsFullscreenOrBusy();
                int maxCpu = Math.Max(5, _config.MaxCpuPercentForAutoIdle);
                bool isBusyNow = fullscreenBusy || cpu > maxCpu || hasOpenWindows;

                // Evaluate safe auto-close of media server when user is actively using PC in Ultimate
                CheckAutoCloseMediaServerInUltimate(now, recentInput || isBusyNow);

                if (!_config.AutoEnterCinemaOnIdle) return;

                int idleMin = Math.Max(1, _config.AutoEnterIdleMinutes);

                if (_config.RequireNoOpenAppsAndLowCpu && isBusyNow)
                {
                    // Remember last time system was busy (so idle window counts strictly AFTER closing apps / finishing export)
                    _busyResetTick = now;
                    return;
                }

                long msSinceBusy = unchecked(now - _busyResetTick);
                long requiredMs = (long)idleMin * 60000L;

                if (idleMs >= (uint)requiredMs && msSinceBusy >= requiredMs)
                {
                    Log(string.Format("Inactividad completa detectada ({0} min, CPU={1:F1}%, sin ventanas). Activando Cinema Mode...", idleMin, cpu));
                    ActivatePlexMode();
                }
            }
            else
            {
                if (!_config.AutoWakeOnActivity) return;

                uint currentInputTick = SystemActivityMonitor.GetLastInputTick();
                uint idleMs = SystemActivityMonitor.GetIdleMs();

                if (idleMs > 4500)
                {
                    _activeStreakStartTick = 0;
                    _activeInputEvents = 0;
                    _lastObservedInputTick = currentInputTick;
                    return;
                }

                if (currentInputTick != _lastObservedInputTick)
                {
                    _lastObservedInputTick = currentInputTick;
                    if (_activeStreakStartTick == 0)
                    {
                        _activeStreakStartTick = now;
                        _activeInputEvents = 1;
                    }
                    else
                    {
                        _activeInputEvents++;
                    }
                }

                int wakeSec = Math.Max(3, _config.AutoWakeActiveSeconds);
                if (_activeStreakStartTick != 0 &&
                    _activeInputEvents >= 3 &&
                    unchecked(now - _activeStreakStartTick) >= wakeSec * 1000L)
                {
                    Log(string.Format("Actividad sostenida detectada ({0}s, {1} eventos). Volviendo a Ultimate Performance...", wakeSec, _activeInputEvents));
                    _activeStreakStartTick = 0;
                    _activeInputEvents = 0;
                    ActivateNormalMode(_config.UltimatePerformancePlanGuid, "Ultimate Performance");
                }
            }
        }

        private void OpenAutomationSettings()
        {
            if (_autoDialog != null && !_autoDialog.IsDisposed)
            {
                _autoDialog.BringToFront();
                _autoDialog.Activate();
                return;
            }

            using (var dlg = new AutomationSettingsForm(_config))
            {
                _autoDialog = dlg;
                if (dlg.ShowDialog() == DialogResult.OK)
                {
                    _config.AutoEnterCinemaOnIdle = dlg.AutoEnterCinemaOnIdle;
                    _config.AutoEnterIdleMinutes = dlg.AutoEnterIdleMinutes;
                    _config.RequireNoOpenAppsAndLowCpu = dlg.RequireNoOpenAppsAndLowCpu;
                    _config.MaxCpuPercentForAutoIdle = dlg.MaxCpuPercentForAutoIdle;
                    _config.AutoWakeOnActivity = dlg.AutoWakeOnActivity;
                    _config.AutoWakeActiveSeconds = dlg.AutoWakeActiveSeconds;
                    _config.ManageMediaServerInCinemaMode = dlg.ManageMediaServerInCinemaMode;
                    _config.MediaServerCloseDelayMinutes = dlg.MediaServerCloseDelayMinutes;
                    SaveConfig();

                    RefreshUiState();
                    ShowBalloon("Automatización guardada", "Configuración de automatización actualizada.");
                }
                _autoDialog = null;
            }
        }

        private void OpenKeybindSettings()
        {
            if (_keybindDialog != null && !_keybindDialog.IsDisposed)
            {
                _keybindDialog.BringToFront();
                _keybindDialog.Activate();
                return;
            }

            using (var dlg = new KeybindSettingsForm(_config, _keybindHook))
            {
                _keybindDialog = dlg;
                if (dlg.ShowDialog() == DialogResult.OK)
                {
                    _config.EnableGlobalHotkey = dlg.HotkeyEnabled;
                    _config.HotkeyVk = dlg.HotkeyVk;
                    _config.HotkeyCtrl = dlg.HotkeyCtrl;
                    _config.HotkeyAlt = dlg.HotkeyAlt;
                    _config.HotkeyShift = dlg.HotkeyShift;
                    _config.HotkeyWin = dlg.HotkeyWin;
                    _config.HotkeyDoubleTap = dlg.HotkeyDoubleTap;
                    _config.HotkeyDoubleTapMs = dlg.HotkeyDoubleTapMs;
                    SaveConfig();
                    _keybindHook.Configure(_config);
                    RefreshUiState();

                    string kb = KeyNameHelper.FormatKeybind(
                        _config.EnableGlobalHotkey, _config.HotkeyVk,
                        _config.HotkeyCtrl, _config.HotkeyAlt, _config.HotkeyShift, _config.HotkeyWin,
                        _config.HotkeyDoubleTap);
                    Log("Atajo de teclado actualizado: " + kb);
                    ShowBalloon("Atajo guardado", "Atajo actual: " + kb);
                }
                _keybindDialog = null;
            }
        }

        private void EnsureCleanUltimateOnFreshBoot()
        {
            try
            {
                // Only act on fresh Windows boot (first 3 minutes of uptime)
                ulong uptimeMs = NativeMethods.GetTickCount64();
                if (uptimeMs >= 180000UL) return;

                Guid active = NativeMethods.GetActivePowerScheme();
                Guid cinemaGuid = ParseGuid(_config.CinemaPlanGuid);
                Guid ultimateGuid = ParseGuid(_config.UltimatePerformancePlanGuid);

                if (active == cinemaGuid && ultimateGuid != Guid.Empty)
                {
                    Log("Inicio de Windows detectado en Cinema Mode: restaurando plan a Ultimate Performance.");
                    if (!NativeMethods.SetActivePowerScheme(ultimateGuid))
                    {
                        RunPowerCfg("/setactive " + _config.UltimatePerformancePlanGuid);
                    }
                    ClearSession();
                }
                else if (_session != null && ((_session.ClosedApps != null && _session.ClosedApps.Count > 0) || _session.CorsairBlackedOut || (_session.SenseiRgb != null && _session.SenseiRgb.Saved)))
                {
                    // Stale session file left over from before shutdown
                    Log("Limpiando sesión anterior tras inicio de Windows.");
                    ClearSession();
                }
            }
            catch (Exception ex)
            {
                Log("Error en verificación de inicio limpio: " + ex.Message);
            }
        }

        private void OnSessionEnding(object sender, SessionEndingEventArgs e)
        {
            try
            {
                Guid active = NativeMethods.GetActivePowerScheme();
                Guid cinemaGuid = ParseGuid(_config.CinemaPlanGuid);
                Guid ultimateGuid = ParseGuid(_config.UltimatePerformancePlanGuid);

                if (active == cinemaGuid && ultimateGuid != Guid.Empty)
                {
                    Log("Apagado/cierre de sesión en Cinema Mode: restaurando Ultimate Performance para el próximo inicio.");
                    if (!NativeMethods.SetActivePowerScheme(ultimateGuid))
                    {
                        RunPowerCfg("/setactive " + _config.UltimatePerformancePlanGuid);
                    }
                    ClearSession();
                }
            }
            catch { }
        }

        private void ExitApp()
        {
            try { SystemEvents.SessionEnding -= OnSessionEnding; } catch { }
            _syncTimer.Stop();
            if (_keybindHook != null) _keybindHook.Dispose();
            if (_trayIcon != null)
            {
                _trayIcon.Visible = false;
                _trayIcon.Dispose();
            }
            if (_iconPlex != null) _iconPlex.Dispose();
            if (_iconUltimate != null) _iconUltimate.Dispose();
            if (_iconOther != null) _iconOther.Dispose();
            ExitThread();
        }

        private static string FormatJson(string json)
        {
            var sb = new StringBuilder();
            bool inString = false;
            int indent = 0;
            for (int i = 0; i < json.Length; i++)
            {
                char ch = json[i];
                if (ch == '"' && (i == 0 || json[i - 1] != '\\'))
                {
                    inString = !inString;
                    sb.Append(ch);
                }
                else if (!inString)
                {
                    if (ch == '{' || ch == '[')
                    {
                        sb.Append(ch);
                        sb.AppendLine();
                        indent++;
                        sb.Append(new string(' ', indent * 2));
                    }
                    else if (ch == '}' || ch == ']')
                    {
                        sb.AppendLine();
                        indent = Math.Max(0, indent - 1);
                        sb.Append(new string(' ', indent * 2));
                        sb.Append(ch);
                    }
                    else if (ch == ',')
                    {
                        sb.Append(ch);
                        sb.AppendLine();
                        sb.Append(new string(' ', indent * 2));
                    }
                    else if (ch == ':')
                    {
                        sb.Append(": ");
                    }
                    else if (!char.IsWhiteSpace(ch))
                    {
                        sb.Append(ch);
                    }
                }
                else
                {
                    sb.Append(ch);
                }
            }
            return sb.ToString();
        }
    }

    internal static class Program
    {
        [STAThread]
        private static void Main(string[] args)
        {
            string cmd = (args != null && args.Length > 0) ? args[0] : "";
            if (string.Equals(cmd, "--probe-dock", StringComparison.OrdinalIgnoreCase))
            {
                string result = StreamDockController.ProbeAll();
                File.WriteAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "probe_result.txt"), result, Encoding.UTF8);
                return;
            }
            bool createdNew;
            using (var mutex = new Mutex(true, "Local\\CinemaMode_SingleInstance_v1", out createdNew))
            {
                if (!createdNew)
                {
                    // Forward CLI command to running instance if provided
                    if (!string.IsNullOrEmpty(cmd))
                    {
                        try
                        {
                            string cmdFile = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "pending_command.txt");
                            File.WriteAllText(cmdFile, cmd, Encoding.UTF8);
                        }
                        catch { }
                    }
                    return;
                }

                Application.EnableVisualStyles();
                Application.SetCompatibleTextRenderingDefault(false);
                Application.Run(new TrayAppContext(cmd));
            }
        }
    }
}
