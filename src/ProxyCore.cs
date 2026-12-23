using System;
using System.Globalization;
using System.IO;
using System.Net.Sockets;
using System.Text;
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

        public static bool TryParseProxyServer(string raw, out string host, out int port)
        {
            host = "";
            port = 0;
            if (raw == null) return false;
            string s = raw.Trim().Trim('"');
            if (s.Length == 0) return false;

            if (s.IndexOf('=') >= 0)
            {
                string http = null, https = null, socks = null;
                string[] parts = s.Split(';');
                foreach (string part in parts)
                {
                    int eq = part.IndexOf('=');
                    if (eq <= 0) continue;
                    string k = part.Substring(0, eq).Trim().ToLowerInvariant();
                    string v = part.Substring(eq + 1).Trim();
                    if (k == "http") http = v;
                    else if (k == "https") https = v;
                    else if (k == "socks") socks = v;
                }
                string chosen = http;
                if (string.IsNullOrEmpty(chosen)) chosen = https;
                if (string.IsNullOrEmpty(chosen)) chosen = socks;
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
            if (scheme >= 0) s = s.Substring(scheme + 3);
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
            if (host.Length == 0) return false;
            int p;
            if (!int.TryParse(portText.Trim(), NumberStyles.Integer, CultureInfo.InvariantCulture, out p)) return false;
            if (p < 1 || p > 65535) return false;
            port = p;
            return true;
        }

        public static string ProxyUrl(string host, int port)
        {
            string h = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host.Trim();
            if (h.StartsWith("[") && h.EndsWith("]")) h = h.Substring(1, h.Length - 2);
            if (h.IndexOf(':') >= 0) h = "[" + h + "]";
            return "http://" + h + ":" + port.ToString(CultureInfo.InvariantCulture);
        }

        public static int? ParseClashMixedPort(string file)
        {
            try
            {
                if (!File.Exists(file)) return null;
                string[] lines = File.ReadAllLines(file, Encoding.UTF8);
                foreach (string line in lines)
                {
                    if (!line.StartsWith("mixed-port:", StringComparison.Ordinal)) continue;
                    string rest = line.Substring("mixed-port:".Length).Trim();
                    int hash = rest.IndexOf('#');
                    if (hash >= 0) rest = rest.Substring(0, hash).Trim();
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
            PortDetection d = new PortDetection();
            SystemProxyInfo sys = ReadSystemProxy();
            if (sys.Enabled && sys.HasEndpoint)
            {
                d.Host = sys.Host;
                d.Port = sys.Port;
                d.Source = "system";
                return d;
            }

            string[] files = new string[]
            {
                Path.Combine(AppPaths.ClashDir, "config.yaml"),
                Path.Combine(AppPaths.ClashDir, "clash-verge.yaml"),
                Path.Combine(AppPaths.ClashDir, "clash-verge-manual.yaml")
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

            if (settings != null && settings.Port >= 1 && settings.Port <= 65535)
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
            try
            {
                string verge = Path.Combine(AppPaths.ClashDir, "verge.yaml");
                if (File.Exists(verge))
                {
                    foreach (string line in File.ReadAllLines(verge, Encoding.UTF8))
                    {
                        if (line.StartsWith("enable_tun_mode:", StringComparison.Ordinal))
                        {
                            string v = line.Substring("enable_tun_mode:".Length).Trim().ToLowerInvariant();
                            if (v.StartsWith("true")) return "on";
                            if (v.StartsWith("false")) return "off";
                        }
                    }
                }

                string[] runtimeFiles = new string[]
                {
                    Path.Combine(AppPaths.ClashDir, "clash-verge.yaml"),
                    Path.Combine(AppPaths.ClashDir, "config.yaml")
                };
                foreach (string f in runtimeFiles)
                {
                    if (!File.Exists(f)) continue;
                    bool inTun = false;
                    foreach (string line in File.ReadAllLines(f, Encoding.UTF8))
                    {
                        if (line.StartsWith("tun:", StringComparison.Ordinal))
                        {
                            inTun = true;
                            continue;
                        }
                        if (inTun)
                        {
                            if (line.Length > 0 && !char.IsWhiteSpace(line[0]))
                            {
                                inTun = false;
                                continue;
                            }
                            string t = line.Trim();
                            if (t.StartsWith("enable:", StringComparison.Ordinal))
                            {
                                string v = t.Substring("enable:".Length).Trim().ToLowerInvariant();
                                if (v.StartsWith("true")) return "on";
                                if (v.StartsWith("false")) return "off";
                            }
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
            string probe = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host.Trim();
            if (probe == "0.0.0.0" || probe == "::") probe = "127.0.0.1";
            try
            {
                using (TcpClient client = new TcpClient())
                {
                    IAsyncResult ar = client.BeginConnect(probe, port, null, null);
                    bool ok = ar.AsyncWaitHandle.WaitOne(300, false);
                    if (!ok) return false;
                    client.EndConnect(ar);
                    return true;
                }
            }
            catch
            {
                return false;
            }
        }
    }
}
