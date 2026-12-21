using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

namespace UploadBootLogo
{
    [StructLayout(LayoutKind.Sequential)]
    internal struct HidDeviceInfo
    {
        public IntPtr path;
        public ushort vendor_id;
        public ushort product_id;
        public IntPtr serial_number;
        public ushort release_number;
        public IntPtr manufacturer_string;
        public IntPtr product_string;
        public ushort usage_page;
        public ushort usage;
        public int interface_number;
        public IntPtr next;
    }

    internal static class Transport
    {
        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern IntPtr transport_hid_enumerate(ushort vendor_id, ushort product_id);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern void transport_hid_free_enumeration(IntPtr devs);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern uint transport_create(IntPtr device_info, out IntPtr out_handle);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern uint transport_destroy(IntPtr handle);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern uint transport_set_reportSize(IntPtr handle, ushort inSize, ushort outSize, ushort featSize);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern uint transport_get_firmware_version(IntPtr handle, byte[] buf, UIntPtr len);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern uint transport_wakeup_screen(IntPtr handle);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern uint transport_set_key_brightness(IntPtr handle, byte brightness);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern uint transport_clear_all_keys(IntPtr handle);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern uint transport_disconnected(IntPtr handle);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern uint transport_set_background_image_stream(IntPtr handle, byte[] jpeg, UIntPtr length, uint timeout_ms);

        [DllImport("transport.dll", CallingConvention = CallingConvention.Cdecl)]
        public static extern uint transport_refresh(IntPtr handle);
    }

    internal static class Program
    {
        private static byte[] EncodeN3BootLogoJpeg(string imagePath)
        {
            using (var src = new Bitmap(imagePath))
            using (var canvas = new Bitmap(320, 240, PixelFormat.Format24bppRgb))
            {
                using (var g = Graphics.FromImage(canvas))
                {
                    g.Clear(Color.Black);
                    g.InterpolationMode = System.Drawing.Drawing2D.InterpolationMode.HighQualityBicubic;
                    g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.HighQuality;
                    g.DrawImage(src, 0, 0, 320, 240);
                }

                // Exact StreamDockN3 format: rotation = -90 (90 deg clockwise -> 240x320), flip = (False, False)
                canvas.RotateFlip(RotateFlipType.Rotate90FlipNone);

                var codec = ImageCodecInfo.GetImageEncoders().First(c => c.MimeType == "image/jpeg");
                using (var ep = new EncoderParameters(1))
                {
                    ep.Param[0] = new EncoderParameter(System.Drawing.Imaging.Encoder.Quality, 92L);
                    using (var ms = new MemoryStream())
                    {
                        canvas.Save(ms, codec, ep);
                        byte[] data = ms.ToArray();
                        if (data.Length > 522240)
                            throw new Exception("JPEG exceeds max boot logo size");
                        Console.WriteLine("Encoded N3 boot logo: " + canvas.Width + "x" + canvas.Height + " JPEG, " + data.Length + " bytes");
                        return data;
                    }
                }
            }
        }

        private static int Main(string[] args)
        {
            bool previewOnly = args.Length >= 1 && string.Equals(args[0], "--preview", StringComparison.OrdinalIgnoreCase);
            if (!previewOnly && (args.Length < 1 || !File.Exists(args[0])))
            {
                Console.WriteLine("Usage: UploadBootLogo.exe <320x240_image_path> | --preview");
                return 2;
            }

            byte[] jpegData = previewOnly ? null : EncodeN3BootLogoJpeg(args[0]);

            IntPtr devs = Transport.transport_hid_enumerate(0x5548, 0x1001);
            if (devs == IntPtr.Zero)
            {
                Console.WriteLine("ERROR: VSD N3 (5548:1001) not found.");
                return 3;
            }

            IntPtr targetPtr = IntPtr.Zero;
            try
            {
                IntPtr cur = devs;
                while (cur != IntPtr.Zero)
                {
                    var info = (HidDeviceInfo)Marshal.PtrToStructure(cur, typeof(HidDeviceInfo));
                    Console.WriteLine(string.Format("Found HID: UP=0x{0:X4} U={1} IF={2}", info.usage_page, info.usage, info.interface_number));
                    if (info.usage_page > 1025 && info.usage == 1)
                    {
                        targetPtr = cur;
                        break;
                    }
                    cur = info.next;
                }

                if (targetPtr == IntPtr.Zero)
                {
                    Console.WriteLine("ERROR: Matching UsagePage > 1025 & Usage == 1 not found.");
                    return 4;
                }

                IntPtr handle = IntPtr.Zero;
                uint r = Transport.transport_create(targetPtr, out handle);
                Console.WriteLine("transport_create: 0x" + r.ToString("X8") + " handle=" + handle);
                if (r != 0 || handle == IntPtr.Zero) return 5;

                try
                {
                    r = Transport.transport_set_reportSize(handle, 513, 1025, 0);
                    Console.WriteLine("transport_set_reportSize: 0x" + r.ToString("X8"));

                    byte[] fwBuf = new byte[128];
                    r = Transport.transport_get_firmware_version(handle, fwBuf, (UIntPtr)fwBuf.Length);
                    string fw = Encoding.ASCII.GetString(fwBuf).TrimEnd('\0', ' ', '\r', '\n');
                    Console.WriteLine("Firmware check: 0x" + r.ToString("X8") + " -> '" + fw + "'");
                    if (r != 0 || string.IsNullOrEmpty(fw))
                    {
                        Console.WriteLine("ABORTING: Firmware verification failed, not writing ROM.");
                        return 6;
                    }

                    r = Transport.transport_wakeup_screen(handle);
                    Console.WriteLine("transport_wakeup_screen: 0x" + r.ToString("X8"));
                    Thread.Sleep(150);

                    r = Transport.transport_set_key_brightness(handle, 100);
                    Console.WriteLine("transport_set_key_brightness: 0x" + r.ToString("X8"));
                    Thread.Sleep(100);

                    if (!previewOnly)
                    {
                        r = Transport.transport_set_background_image_stream(handle, jpegData, (UIntPtr)jpegData.Length, 8000);
                        Console.WriteLine("transport_set_background_image_stream: 0x" + r.ToString("X8"));
                        if (r != 0) return 7;
                        Thread.Sleep(300);
                    }

                    r = Transport.transport_refresh(handle);
                    Console.WriteLine("transport_refresh: 0x" + r.ToString("X8"));
                    Console.WriteLine(previewOnly ? "PREVIEW_SHOWN" : "BOOT_LOGO_UPLOAD_SUCCESS");
                    return 0;
                }
                finally
                {
                    Transport.transport_destroy(handle);
                }
            }
            finally
            {
                Transport.transport_hid_free_enumeration(devs);
            }
        }
    }
}
