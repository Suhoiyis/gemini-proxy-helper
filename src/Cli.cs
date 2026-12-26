using System;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

namespace GeminiProxyHelper
{
    public class CliOptions
    {
        public string Command;
        public int? Port;
        public string Host;
        public string OutFile;
        public string Lang;
        public bool BadArg;
    }

    public static class Cli
    {
        private const int STD_OUTPUT_HANDLE = -11;
        private const uint FILE_TYPE_DISK = 1;
        private const uint FILE_TYPE_CHAR = 2;
        private const uint FILE_TYPE_PIPE = 3;

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool AttachConsole(int dwProcessId);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool FreeConsole();

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern IntPtr GetStdHandle(int nStdHandle);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern uint GetFileType(IntPtr hFile);

        [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern bool WriteConsoleW(
            IntPtr hConsoleOutput,
            string lpBuffer,
            uint nNumberOfCharsToWrite,
            out uint lpNumberOfCharsWritten,
            IntPtr lpReserved);

        [DllImport("kernel32.dll", SetLastError = true)]
        private static extern bool WriteFile(
            IntPtr hFile,
            byte[] lpBuffer,
            uint nNumberOfBytesToWrite,
            out uint lpNumberOfBytesWritten,
            IntPtr lpOverlapped);

        public static bool ResolveZh(string language)
        {
            if (string.Equals(language, "zh", StringComparison.OrdinalIgnoreCase)) return true;
            if (string.Equals(language, "en", StringComparison.OrdinalIgnoreCase)) return false;
            return CultureInfo.CurrentUICulture.Name.StartsWith("zh", StringComparison.OrdinalIgnoreCase);
        }

        public static CliOptions ParseArgs(string[] args)
        {
            CliOptions opts = new CliOptions();
            if (args == null)
            {
                opts.BadArg = true;
                return opts;
            }

            for (int i = 0; i < args.Length; i++)
            {
                string raw = args[i] ?? "";
                string a = raw.ToLowerInvariant();
                if (a == "--status" || a == "--apply" || a == "--sync-port" || a == "--rollback" || a == "--launch" || a == "--help" || a == "-h")
                {
                    if (opts.Command != null)
                    {
                        opts.BadArg = true;
                    }
                    else if (a == "--status") opts.Command = "status";
                    else if (a == "--apply") opts.Command = "apply";
                    else if (a == "--sync-port") opts.Command = "sync";
                    else if (a == "--rollback") opts.Command = "rollback";
                    else if (a == "--launch") opts.Command = "launch";
                    else opts.Command = "help";
                }
                else if (a == "--port")
                {
                    if (i + 1 >= args.Length) { opts.BadArg = true; break; }
                    int p;
                    if (int.TryParse(args[++i], NumberStyles.Integer, CultureInfo.InvariantCulture, out p) && p >= 1 && p <= 65535)
                        opts.Port = p;
                    else
                        opts.BadArg = true;
                }
                else if (a == "--host")
                {
                    if (i + 1 >= args.Length) { opts.BadArg = true; break; }
                    string h = args[++i];
                    if (ProxyCore.IsValidHost(h)) opts.Host = h.Trim();
                    else opts.BadArg = true;
                }
                else if (a == "--out")
                {
                    if (i + 1 >= args.Length) { opts.BadArg = true; break; }
                    string f = args[++i];
                    if (!string.IsNullOrWhiteSpace(f)) opts.OutFile = f;
                    else opts.BadArg = true;
                }
                else if (a == "--lang")
                {
                    if (i + 1 >= args.Length) { opts.BadArg = true; break; }
                    string l = (args[++i] ?? "").Trim().ToLowerInvariant();
                    if (l == "zh" || l == "en" || l == "auto") opts.Lang = l;
                    else opts.BadArg = true;
                }
                else
                {
                    opts.BadArg = true;
                }
            }
            return opts;
        }

        public static int Run(string[] args)
        {
            CliOptions opts = ParseArgs(args);
            Settings settings = Settings.Load();
            L.Zh = ResolveZh(string.IsNullOrEmpty(opts.Lang) ? settings.Language : opts.Lang);

            if (opts.BadArg || opts.Command == null)
            {
                WriteOutput(L.T("CliUsage"), opts.OutFile);
                return 2;
            }

            if (opts.Command == "help")
            {
                bool ok = WriteOutput(L.T("CliUsage"), opts.OutFile);
                return ok ? 0 : 1;
            }

            if (settings.Port < 1 || settings.Port > 65535) settings.Port = 7897;
            PortDetection det = ProxyCore.DetectPort(settings);

            if (opts.Command == "status")
            {
                string host = string.IsNullOrWhiteSpace(opts.Host) ? det.Host : opts.Host;
                int port = opts.Port.HasValue ? opts.Port.Value : det.Port;
                string source = opts.Port.HasValue ? "manual" : det.Source;
                StatusReport r = StatusCollector.Collect(host, port);
                StringBuilder sb = new StringBuilder();
                sb.AppendLine("Gemini Proxy Helper v0.1.0");
                sb.AppendLine(L.F("SrcFormat", L.SourceLabel(source), host, port));
                foreach (CheckItem item in r.Items)
                    sb.AppendLine(Tag(item.Level) + " " + item.Name + ": " + item.Detail);
                if (r.TunOn) sb.AppendLine(L.T("CliOverallTun"));
                else if (r.Ready && r.UdpWarning) sb.AppendLine(L.T("CliOverallReadyUdpWarn"));
                else sb.AppendLine(L.T(r.Ready ? "CliOverallReady" : "CliOverallNotReady"));
                bool wrote = WriteOutput(sb.ToString(), opts.OutFile);
                return (wrote && r.Ready) ? 0 : 1;
            }

            if (opts.Command == "apply" || opts.Command == "sync")
            {
                string host = string.IsNullOrWhiteSpace(opts.Host) ? det.Host : opts.Host;
                int port = opts.Port.HasValue ? opts.Port.Value : det.Port;
                StringBuilder sb = new StringBuilder();
                if (!ProxyCore.IsListening(host, port)) sb.AppendLine(L.F("CliPortNotListening", port));
                OpResult res = Ops.Apply(settings, host, port, true);
                sb.AppendLine(res.Message);
                bool wrote = WriteOutput(sb.ToString(), opts.OutFile);
                return (wrote && res.Ok) ? 0 : 1;
            }

            if (opts.Command == "rollback")
            {
                OpResult res = Ops.Rollback();
                bool wrote = WriteOutput(res.Message, opts.OutFile);
                return (wrote && res.Ok) ? 0 : 1;
            }

            if (opts.Command == "launch")
            {
                string host = string.IsNullOrWhiteSpace(opts.Host) ? det.Host : opts.Host;
                int port = opts.Port.HasValue ? opts.Port.Value : det.Port;
                bool listening = ProxyCore.IsListening(host, port);
                bool tunOn = ProxyCore.ReadTunState() == "on";
                bool injectProxy = listening && !tunOn;
                StringBuilder sb = new StringBuilder();
                if (tunOn)
                {
                    sb.AppendLine(L.T("CliLaunchDirectTun"));
                }
                else if (!listening)
                {
                    sb.AppendLine(L.F("CliLaunchDirectNoProxy", port));
                }
                else
                {
                    try
                    {
                        ConfigOps.ApplyArgo();
                        ConfigOps.RemoveEnv();
                    }
                    catch (Exception ex)
                    {
                        sb.AppendLine(L.F("MsgApplyFailed", ex.Message));
                        bool errWrote = WriteOutput(sb.ToString(), opts.OutFile);
                        return errWrote ? 1 : 1;
                    }
                }
                OpResult res = Ops.LaunchGemini(host, port, injectProxy);
                sb.AppendLine(res.Message);
                bool wrote = WriteOutput(sb.ToString(), opts.OutFile);
                return (wrote && res.Ok) ? 0 : 1;
            }

            return 2;
        }

        private static string Tag(CheckLevel level)
        {
            if (level == CheckLevel.Ok) return "[ OK ]";
            if (level == CheckLevel.Fail) return "[FAIL]";
            if (level == CheckLevel.Warn) return "[WARN]";
            return "[INFO]";
        }

        private static void WriteToConsoleOrHandle(string text)
        {
            string line = text ?? "";
            if (!line.EndsWith(Environment.NewLine, StringComparison.Ordinal))
                line = line + Environment.NewLine;

            bool attached = false;
            try
            {
                IntPtr invalid = new IntPtr(-1);
                IntPtr hOut = GetStdHandle(STD_OUTPUT_HANDLE);
                uint ftype = (hOut != IntPtr.Zero && hOut != invalid) ? GetFileType(hOut) : 0;

                if (ftype == FILE_TYPE_DISK || ftype == FILE_TYPE_PIPE)
                {
                    byte[] utf8 = new UTF8Encoding(false).GetBytes(line);
                    uint written;
                    WriteFile(hOut, utf8, (uint)utf8.Length, out written, IntPtr.Zero);
                    return;
                }

                if (ftype != FILE_TYPE_CHAR)
                {
                    attached = AttachConsole(-1);
                    hOut = GetStdHandle(STD_OUTPUT_HANDLE);
                    ftype = (hOut != IntPtr.Zero && hOut != invalid) ? GetFileType(hOut) : 0;
                }

                if (hOut != IntPtr.Zero && hOut != invalid)
                {
                    if (ftype == FILE_TYPE_CHAR)
                    {
                        uint written;
                        WriteConsoleW(hOut, line, (uint)line.Length, out written, IntPtr.Zero);
                    }
                    else
                    {
                        byte[] utf8 = new UTF8Encoding(false).GetBytes(line);
                        uint written;
                        WriteFile(hOut, utf8, (uint)utf8.Length, out written, IntPtr.Zero);
                    }
                }
            }
            catch { }
            finally
            {
                if (attached)
                {
                    try { FreeConsole(); } catch { }
                }
            }
        }

        private static bool WriteOutput(string text, string outFile)
        {
            bool ok = true;
            string consoleText = text ?? "";
            if (!string.IsNullOrEmpty(outFile))
            {
                try
                {
                    string dir = Path.GetDirectoryName(outFile);
                    if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
                    File.WriteAllText(outFile, consoleText, new UTF8Encoding(false));
                }
                catch (Exception ex)
                {
                    ok = false;
                    string err = L.F("CliOutFailed", ex.Message);
                    consoleText = consoleText.Length == 0 ? err : (consoleText.TrimEnd('\r', '\n') + Environment.NewLine + err);
                }
            }
            WriteToConsoleOrHandle(consoleText);
            return ok;
        }
    }
}
