using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;

namespace GeminiProxyHelper
{
    public static class GeminiProbeRunner
    {
        private static readonly HashSet<string> GeminiNames = new HashSet<string>(StringComparer.OrdinalIgnoreCase)
        {
            "Gemini", "GeminiConnector", "GeminiAppLauncher", "GeminiCrashpadHandler"
        };

        public static GeminiProbe Run(int targetPort)
        {
            GeminiProbe probe = new GeminiProbe();
            HashSet<int> geminiPids = new HashSet<int>();
            HashSet<int> connectorPids = new HashSet<int>();
            int selfPid = Process.GetCurrentProcess().Id;

            Process[] all = Process.GetProcesses();
            foreach (Process p in all)
            {
                try
                {
                    if (p.Id == selfPid) continue;
                    string name = p.ProcessName;
                    if (!GeminiNames.Contains(name)) continue;
                    geminiPids.Add(p.Id);
                    if (string.Equals(name, "GeminiConnector", StringComparison.OrdinalIgnoreCase))
                        connectorPids.Add(p.Id);
                }
                catch { }
                finally { p.Dispose(); }
            }

            probe.Running = geminiPids.Count > 0;
            probe.ProcessCount = geminiPids.Count;
            probe.ConnectorCount = connectorPids.Count;
            if (!probe.Running) return probe;

            try
            {
                ProcessStartInfo psi = new ProcessStartInfo("netstat.exe", "-ano -p tcp");
                psi.UseShellExecute = false;
                psi.CreateNoWindow = true;
                psi.RedirectStandardOutput = true;
                psi.RedirectStandardError = true;

                string output;
                using (Process np = Process.Start(psi))
                {
                    output = np.StandardOutput.ReadToEnd();
                    np.WaitForExit(5000);
                }

                string[] separators = new string[] { "\r\n", "\n", "\r" };
                foreach (string line in output.Split(separators, StringSplitOptions.RemoveEmptyEntries))
                {
                    string[] parts = line.Split(new char[] { ' ' }, StringSplitOptions.RemoveEmptyEntries);
                    if (parts.Length < 5) continue;
                    if (!string.Equals(parts[0], "TCP", StringComparison.OrdinalIgnoreCase)) continue;

                    int pid;
                    if (!int.TryParse(parts[4], NumberStyles.Integer, CultureInfo.InvariantCulture, out pid)) continue;
                    if (!geminiPids.Contains(pid)) continue;

                    string remoteHost;
                    int remotePort;
                    if (!TryParseEndpoint(parts[2], out remoteHost, out remotePort)) continue;
                    string state = parts[3].ToUpperInvariant();

                    if (connectorPids.Contains(pid) && state == "ESTABLISHED" && remotePort == targetPort && IsLoopback(remoteHost))
                        probe.ConnectorEstablished++;

                    bool wildcard = remoteHost == "0.0.0.0" || remoteHost == "::" || remoteHost == "*";
                    if (!IsLoopback(remoteHost) && !wildcard)
                        probe.PublicEstablished++;
                }
                probe.NetstatOk = true;
            }
            catch (Exception ex)
            {
                Log.Write("GeminiProbe netstat failed: " + ex.Message);
                probe.NetstatOk = false;
            }
            return probe;
        }

        private static bool TryParseEndpoint(string endpoint, out string host, out int port)
        {
            host = "";
            port = 0;
            if (string.IsNullOrEmpty(endpoint)) return false;
            string s = endpoint.Trim();
            int colon = s.LastIndexOf(':');
            if (colon <= 0) return false;
            string h = s.Substring(0, colon);
            if (h.StartsWith("[") && h.EndsWith("]")) h = h.Substring(1, h.Length - 2);
            int p;
            if (!int.TryParse(s.Substring(colon + 1), NumberStyles.Integer, CultureInfo.InvariantCulture, out p)) return false;
            host = h;
            port = p;
            return true;
        }

        private static bool IsLoopback(string host)
        {
            if (string.IsNullOrEmpty(host)) return false;
            if (host == "localhost") return true;
            if (host == "::1") return true;
            if (host.StartsWith("127.")) return true;
            return false;
        }
    }
}
