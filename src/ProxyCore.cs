using System;
using System.Globalization;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text;
using System.Threading;
using Microsoft.Win32;

namespace GeminiProxyHelper
{
    public static class ProxyCore
    {
        public const string NoProxyDefault = "localhost,127.0.0.1,::1";
        private const string InternetSettingsKey = @"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

        public static SystemProxyInfo ReadSystemProxy()
        {
            SystemProxyInfo info = new SystemProxyInfo();
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(InternetSettingsKey, false))
                {
                    if (key != null)
                    {
                        object en = key.GetValue("ProxyEnable");
                        object srv = key.GetValue("ProxyServer");
                        info.Raw = srv == null ? "" : Convert.ToString(srv, CultureInfo.InvariantCulture).Trim();
                        int flag = 0;
                        if (en != null)
                        {
                            try { flag = Convert.ToInt32(en, CultureInfo.InvariantCulture); } catch { flag = 0; }
                        }
                        info.Enabled = flag != 0;
                        if (info.Enabled && info.Raw.Length > 0)
                        {
                            string host;
                            int port;
                            if (TryParseProxyServer(info.Raw, out host, out port))
                            {
                                info.HasEndpoint = true;
                                info.Host = host;
                                info.Port = port;
                            }
                        }
                    }
                }
            }
            catch (Exception ex)
            {
                Log.Write("ReadSystemProxy failed: " + ex.Message);
            }
            return info;
        }

        public static bool IsValidHost(string host)
        {
            if (host == null) return false;
            string h = host.Trim();
            if (h.StartsWith("[") && h.EndsWith("]") && h.Length >= 2)
                h = h.Substring(1, h.Length - 2);
            if (h.Length == 0) return false;
            for (int i = 0; i < h.Length; i++)
            {
                char c = h[i];
                if (char.IsWhiteSpace(c) || char.IsControl(c)) return false;
                if (c == '/' || c == '\\' || c == '@' || c == '?' || c == '#' || c == ';') return false;
            }
            if (h.IndexOf(':') >= 0)
            {
                IPAddress ip;
                return IPAddress.TryParse(h, out ip);
            }
            return true;
        }

        private static string NormalizeHost(string host)
        {
            string h = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host.Trim();
            if (h.StartsWith("[") && h.EndsWith("]") && h.Length >= 2)
                h = h.Substring(1, h.Length - 2);
            h = h.Trim().ToLowerInvariant();
            if (h.Length == 0 || h == "localhost") return "127.0.0.1";
            IPAddress ip;
            if (IPAddress.TryParse(h, out ip))
            {
                if (ip.IsIPv4MappedToIPv6) ip = ip.MapToIPv4();
                return ip.ToString();
            }
            return h;
        }

        public static bool HostsEquivalent(string a, string b)
        {
            return string.Equals(NormalizeHost(a), NormalizeHost(b), StringComparison.OrdinalIgnoreCase);
        }

        public static string FormatEndpoint(string host, int port)
        {
            string h = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host.Trim();
            if (h.StartsWith("[") && h.EndsWith("]") && h.Length >= 2)
                h = h.Substring(1, h.Length - 2);
            if (h.IndexOf(':') >= 0) h = "[" + h + "]";
            return h + ":" + port.ToString(CultureInfo.InvariantCulture);
        }

        public static bool TryParseProxyServer(string raw, out string host, out int port)
        {
            host = "";
            port = 0;
            if (raw == null) return false;
            string s = raw.Trim().Trim('"');
            if (s.Length == 0) return false;

            if (s.IndexOf('=') >= 0)
            {
                string http = null, https = null;
                string[] parts = s.Split(';');
                foreach (string part in parts)
                {
                    int eq = part.IndexOf('=');
                    if (eq <= 0) continue;
                    string k = part.Substring(0, eq).Trim().ToLowerInvariant();
                    string v = part.Substring(eq + 1).Trim();
                    if (k == "http") http = v;
                    else if (k == "https") https = v;
                }
                string chosen = http;
                if (string.IsNullOrEmpty(chosen)) chosen = https;
                if (string.IsNullOrEmpty(chosen)) return false;
                return TryParseHostPort(chosen, out host, out port);
            }
            return TryParseHostPort(s, out host, out port);
        }

        private static bool TryParseHostPort(string value, out string host, out int port)
        {
            host = "";
            port = 0;
            if (value == null) return false;
            string s = value.Trim();
            int scheme = s.IndexOf("://", StringComparison.Ordinal);
            if (scheme >= 0)
            {
                string proto = s.Substring(0, scheme).Trim().ToLowerInvariant();
                if (proto != "http" && proto != "https") return false;
                s = s.Substring(scheme + 3);
            }
            int slash = s.IndexOf('/');
            if (slash >= 0) s = s.Substring(0, slash);
            if (s.Length == 0) return false;

            string portText;
            if (s.StartsWith("["))
            {
                int close = s.IndexOf(']');
                if (close < 0) return false;
                host = s.Substring(1, close - 1);
                string rest = s.Substring(close + 1);
                if (!rest.StartsWith(":")) return false;
                portText = rest.Substring(1);
            }
            else
            {
                int colon = s.LastIndexOf(':');
                if (colon <= 0) return false;
                host = s.Substring(0, colon);
                portText = s.Substring(colon + 1);
            }
            host = host.Trim();
            if (!IsValidHost(host)) return false;
            int p;
            if (!int.TryParse(portText.Trim(), NumberStyles.Integer, CultureInfo.InvariantCulture, out p)) return false;
            if (p < 1 || p > 65535) return false;
            port = p;
            return true;
        }

        public static string ProxyUrl(string host, int port)
        {
            return "http://" + FormatEndpoint(host, port);
        }

        private static string StripYamlCommentAndQuotes(string value)
        {
            if (value == null) return "";
            string s = value.Trim();
            if (s.Length == 0) return "";
            if (s[0] == '"' || s[0] == '\'')
            {
                char q = s[0];
                int close = s.IndexOf(q, 1);
                if (close > 0) return s.Substring(1, close - 1).Trim();
                return s.Substring(1).Trim();
            }
            int hash = s.IndexOf('#');
            if (hash >= 0) s = s.Substring(0, hash);
            return s.Trim();
        }

        public static int? ParseClashMixedPort(string file)
        {
            try
            {
                if (string.IsNullOrEmpty(file) || !File.Exists(file)) return null;
                string[] lines = File.ReadAllLines(file, Encoding.UTF8);
                foreach (string line in lines)
                {
                    string clean = line.TrimStart('\uFEFF');
                    if (string.IsNullOrWhiteSpace(clean)) continue;
                    if (clean.TrimStart().StartsWith("#", StringComparison.Ordinal)) continue;
                    if (!clean.StartsWith("mixed-port:", StringComparison.Ordinal)) continue;
                    string rest = StripYamlCommentAndQuotes(clean.Substring("mixed-port:".Length));
                    int p;
                    if (int.TryParse(rest, NumberStyles.Integer, CultureInfo.InvariantCulture, out p) && p >= 1 && p <= 65535)
                        return p;
                }
            }
            catch (Exception ex)
            {
                Log.Write("ParseClashMixedPort failed for " + file + ": " + ex.Message);
            }
            return null;
        }

        public static PortDetection DetectPort(Settings settings)
        {
            return DetectPort(settings, ReadSystemProxy(), AppPaths.ClashDir);
        }

        public static PortDetection DetectPort(Settings settings, SystemProxyInfo sysProxy, string clashDir)
        {
            PortDetection d = new PortDetection();
            if (sysProxy != null && sysProxy.Enabled && sysProxy.HasEndpoint)
            {
                d.Host = sysProxy.Host;
                d.Port = sysProxy.Port;
                d.Source = "system";
                return d;
            }

            if (!string.IsNullOrEmpty(clashDir))
            {
                string[] files = new string[]
                {
                    Path.Combine(clashDir, "config.yaml"),
                    Path.Combine(clashDir, "clash-verge.yaml"),
                    Path.Combine(clashDir, "clash-verge-manual.yaml")
                };
                foreach (string f in files)
                {
                    int? p = ParseClashMixedPort(f);
                    if (p.HasValue)
                    {
                        d.Host = "127.0.0.1";
                        d.Port = p.Value;
                        d.Source = "clash";
                        return d;
                    }
                }
            }

            if (settings != null && settings.LoadedFromFile && settings.Port >= 1 && settings.Port <= 65535)
            {
                d.Host = string.IsNullOrWhiteSpace(settings.Host) ? "127.0.0.1" : settings.Host.Trim();
                d.Port = settings.Port;
                d.Source = "saved";
                return d;
            }

            d.Host = "127.0.0.1";
            d.Port = 7897;
            d.Source = "default";
            return d;
        }

        public static string ReadTunState()
        {
            return ReadTunState(AppPaths.ClashDir);
        }

        public static string ReadTunState(string clashDir)
        {
            try
            {
                if (string.IsNullOrEmpty(clashDir)) return "unknown";
                string verge = Path.Combine(clashDir, "verge.yaml");
                if (File.Exists(verge))
                {
                    foreach (string line in File.ReadAllLines(verge, Encoding.UTF8))
                    {
                        string clean = line.TrimStart('\uFEFF');
                        if (string.IsNullOrWhiteSpace(clean)) continue;
                        if (clean.TrimStart().StartsWith("#", StringComparison.Ordinal)) continue;
                        if (clean.StartsWith("enable_tun_mode:", StringComparison.Ordinal))
                        {
                            string v = StripYamlCommentAndQuotes(clean.Substring("enable_tun_mode:".Length)).ToLowerInvariant();
                            if (v == "true") return "on";
                            if (v == "false") return "off";
                        }
                    }
                }

                string[] runtimeFiles = new string[]
                {
                    Path.Combine(clashDir, "clash-verge.yaml"),
                    Path.Combine(clashDir, "config.yaml")
                };
                foreach (string f in runtimeFiles)
                {
                    if (!File.Exists(f)) continue;
                    bool inTun = false;
                    foreach (string line in File.ReadAllLines(f, Encoding.UTF8))
                    {
                        string clean = line.TrimStart('\uFEFF');
                        if (string.IsNullOrWhiteSpace(clean)) continue;
                        string trimmed = clean.TrimStart();
                        if (trimmed.StartsWith("#", StringComparison.Ordinal)) continue;

                        if (!char.IsWhiteSpace(clean[0]))
                        {
                            if (clean.StartsWith("tun:", StringComparison.Ordinal) &&
                                StripYamlCommentAndQuotes(clean.Substring(4)).Length == 0)
                            {
                                inTun = true;
                            }
                            else
                            {
                                inTun = false;
                            }
                            continue;
                        }

                        if (inTun && trimmed.StartsWith("enable:", StringComparison.Ordinal))
                        {
                            string v = StripYamlCommentAndQuotes(trimmed.Substring("enable:".Length)).ToLowerInvariant();
                            if (v == "true") return "on";
                            if (v == "false") return "off";
                        }
                    }
                }
            }
            catch (Exception ex)
            {
                Log.Write("ReadTunState failed: " + ex.Message);
            }
            return "unknown";
        }

        public static bool IsListening(string host, int port)
        {
            if (port < 1 || port > 65535) return false;
            string probe = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host.Trim();
            if (probe.StartsWith("[") && probe.EndsWith("]") && probe.Length >= 2)
                probe = probe.Substring(1, probe.Length - 2);
            if (probe == "0.0.0.0") probe = "127.0.0.1";
            else if (probe == "::") probe = "::1";

            IPAddress ip;
            bool isIp = IPAddress.TryParse(probe, out ip);
            TcpClient client = null;
            IAsyncResult ar = null;
            WaitHandle waitHandle = null;
            try
            {
                client = isIp ? new TcpClient(ip.AddressFamily) : new TcpClient();
                ar = isIp
                    ? client.BeginConnect(ip, port, null, null)
                    : client.BeginConnect(probe, port, null, null);
                waitHandle = ar.AsyncWaitHandle;
                bool ok = waitHandle.WaitOne(300, false);
                if (!ok) return false;
                client.EndConnect(ar);
                return true;
            }
            catch
            {
                return false;
            }
            finally
            {
                if (client != null)
                {
                    try { client.Close(); } catch { }
                }
                if (waitHandle != null)
                {
                    try { waitHandle.Close(); } catch { }
                }
            }
        }
    }
}
