using System;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

namespace GeminiProxyHelper
{
    public static class Cli
    {
        [DllImport("kernel32.dll")]
        private static extern bool AttachConsole(int dwProcessId);

        public static bool ResolveZh(string language)
        {
            if (string.Equals(language, "zh", StringComparison.OrdinalIgnoreCase)) return true;
            if (string.Equals(language, "en", StringComparison.OrdinalIgnoreCase)) return false;
            return CultureInfo.CurrentUICulture.Name.StartsWith("zh", StringComparison.OrdinalIgnoreCase);
        }

        public static int Run(string[] args)
        {
            string cmd = null;
            int? portArg = null;
            string hostArg = null;
            string outFile = null;
            string langArg = null;
            bool badArg = false;

            for (int i = 0; i < args.Length; i++)
            {
                string a = args[i].ToLowerInvariant();
                if (a == "--status") cmd = "status";
                else if (a == "--apply") cmd = "apply";
                else if (a == "--sync-port") cmd = "sync";
                else if (a == "--rollback") cmd = "rollback";
                else if (a == "--help" || a == "-h") cmd = "help";
                else if (a == "--port" && i + 1 < args.Length)
                {
                    int p;
                    if (int.TryParse(args[++i], NumberStyles.Integer, CultureInfo.InvariantCulture, out p)) portArg = p;
                    else badArg = true;
                }
                else if (a == "--host" && i + 1 < args.Length) hostArg = args[++i];
                else if (a == "--out" && i + 1 < args.Length) outFile = args[++i];
                else if (a == "--lang" && i + 1 < args.Length) langArg = args[++i];
                else badArg = true;
            }

            Settings settings = Settings.Load();
            L.Zh = ResolveZh(string.IsNullOrEmpty(langArg) ? settings.Language : langArg);

            if (cmd == null || cmd == "help" || badArg)
            {
                WriteOutput(L.T("CliUsage"), outFile);
                return cmd == "help" ? 0 : 2;
            }

            if (settings.Port < 1) settings.Port = 7897;
            PortDetection det = ProxyCore.DetectPort(settings);

            if (cmd == "status")
            {
                string host = string.IsNullOrWhiteSpace(hostArg) ? det.Host : hostArg;
                int port = portArg.HasValue ? portArg.Value : det.Port;
                string source = portArg.HasValue ? "manual" : det.Source;
                StatusReport r = StatusCollector.Collect(host, port);
                StringBuilder sb = new StringBuilder();
                sb.AppendLine("Gemini Proxy Helper v1.0");
                sb.AppendLine(L.F("SrcFormat", L.SourceLabel(source), host, port));
                foreach (CheckItem item in r.Items)
                    sb.AppendLine(Tag(item.Level) + " " + item.Name + ": " + item.Detail);
                if (r.TunOn) sb.AppendLine(L.T("CliOverallTun"));
                else sb.AppendLine(L.T(r.Ready ? "CliOverallReady" : "CliOverallNotReady"));
                WriteOutput(sb.ToString(), outFile);
                return r.Ready ? 0 : 1;
            }

            if (cmd == "apply" || cmd == "sync")
            {
                string host = string.IsNullOrWhiteSpace(hostArg) ? det.Host : hostArg;
                int port = portArg.HasValue ? portArg.Value : det.Port;
                StringBuilder sb = new StringBuilder();
                if (!ProxyCore.IsListening(host, port)) sb.AppendLine(L.F("CliPortNotListening", port));
                OpResult res = Ops.Apply(settings, host, port, true);
                sb.AppendLine(res.Message);
                WriteOutput(sb.ToString(), outFile);
                return res.Ok ? 0 : 1;
            }

            if (cmd == "rollback")
            {
                OpResult res = Ops.Rollback();
                WriteOutput(res.Message + Environment.NewLine, outFile);
                return res.Ok ? 0 : 1;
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

        private static void WriteOutput(string text, string outFile)
        {
            if (!string.IsNullOrEmpty(outFile))
            {
                try { File.WriteAllText(outFile, text, new UTF8Encoding(false)); }
                catch { }
            }
            try
            {
                AttachConsole(-1);
                using (Stream stdout = Console.OpenStandardOutput())
                {
                    byte[] bytes = new UTF8Encoding(false).GetBytes(text + Environment.NewLine);
                    stdout.Write(bytes, 0, bytes.Length);
                    stdout.Flush();
                }
            }
            catch { }
        }
    }
}
