using System;
using System.Collections.Generic;
using System.IO;
using System.Net;
using System.Net.Sockets;
using System.Text;

namespace GeminiProxyHelper.Tests
{
    public static class TestRunner
    {
        private static int _passed;
        private static int _failed;

        public static int Main()
        {
            L.Zh = false;

            Run("ProxyCore.TryParseProxyServer", TestTryParseProxyServer);
            Run("ProxyCore.ProxyUrl and FormatEndpoint", TestProxyUrlAndFormat);
            Run("ProxyCore.IsValidHost and HostsEquivalent", TestHostHelpers);
            Run("ProxyCore.ParseClashMixedPort", TestParseClashMixedPort);
            Run("ProxyCore.ReadTunState", TestReadTunState);
            Run("ProxyCore.DetectPort precedence", TestDetectPort);
            Run("ProxyCore.IsListening IPv4/IPv6", TestIsListening);
            Run("ConfigOps.NoProxyHasLoopback and EnvMatchesValues", TestEnvMatching);
            Run("ConfigOps.Argo JSON apply/merge/corrupt/rollback", TestArgoOps);
            Run("Settings.Load/Save LoadedFromFile", TestSettingsRoundTrip);
            Run("GeminiProbeRunner.AnalyzeConnections", TestAnalyzeConnections);
            Run("GeminiProbeRunner.TryQueryTcpConnections smoke", TestQueryTcpSmoke);
            Run("GeminiProbeRunner.AnalyzeUdpEndpoints", TestAnalyzeUdpEndpoints);
            Run("GeminiProbeRunner.TryQueryUdpEndpoints smoke", TestQueryUdpSmoke);
            Run("StatusCollector.BuildReport matrix", TestStatusCollectorMatrix);
            Run("Cli.ParseArgs validation", TestCliParseArgs);

            Console.WriteLine("Summary: " + _passed + " passed, " + _failed + " failed");
            return _failed == 0 ? 0 : 1;
        }

        private static void Run(string name, Action test)
        {
            try
            {
                test();
                _passed++;
                Console.WriteLine("[PASS] " + name);
            }
            catch (Exception ex)
            {
                _failed++;
                Console.WriteLine("[FAIL] " + name + " -> " + ex.Message);
            }
        }

        private static void AssertTrue(bool cond, string msg)
        {
            if (!cond) throw new InvalidOperationException("Assertion failed: " + msg);
        }

        private static void AssertFalse(bool cond, string msg)
        {
            if (cond) throw new InvalidOperationException("Assertion failed (expected false): " + msg);
        }

        private static void AssertEqual<T>(T expected, T actual, string msg)
        {
            if (!object.Equals(expected, actual))
                throw new InvalidOperationException(msg + " (expected=" + expected + ", actual=" + actual + ")");
        }

        private static string CreateTempDir()
        {
            string dir = Path.Combine(Path.GetTempPath(), "gph-test-" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(dir);
            return dir;
        }

        private static void SafeDeleteDir(string dir)
        {
            try
            {
                if (!string.IsNullOrEmpty(dir) && Directory.Exists(dir))
                    Directory.Delete(dir, true);
            }
            catch { }
        }

        private static void TestTryParseProxyServer()
        {
            string h;
            int p;

            AssertTrue(ProxyCore.TryParseProxyServer("127.0.0.1:7897", out h, out p), "plain host:port");
            AssertEqual("127.0.0.1", h, "plain host");
            AssertEqual(7897, p, "plain port");

            AssertTrue(ProxyCore.TryParseProxyServer("http://127.0.0.1:8080/", out h, out p), "http url");
            AssertEqual("127.0.0.1", h, "http url host");
            AssertEqual(8080, p, "http url port");

            AssertTrue(ProxyCore.TryParseProxyServer("[::1]:7897", out h, out p), "ipv6 bracketed");
            AssertEqual("::1", h, "ipv6 host");
            AssertEqual(7897, p, "ipv6 port");

            AssertTrue(ProxyCore.TryParseProxyServer("http=127.0.0.1:7897;https=127.0.0.1:7898;socks=127.0.0.1:1080", out h, out p), "multi protocol");
            AssertEqual("127.0.0.1", h, "multi host");
            AssertEqual(7897, p, "multi prefers http");

            AssertTrue(ProxyCore.TryParseProxyServer("https=10.0.0.2:8443;socks=10.0.0.2:1080", out h, out p), "https fallback");
            AssertEqual("10.0.0.2", h, "https host");
            AssertEqual(8443, p, "https port");

            AssertFalse(ProxyCore.TryParseProxyServer("socks=127.0.0.1:1080", out h, out p), "socks-only kv rejected");
            AssertFalse(ProxyCore.TryParseProxyServer("socks5://127.0.0.1:1080", out h, out p), "socks5 url rejected");
            AssertFalse(ProxyCore.TryParseProxyServer("socks4://127.0.0.1:1080", out h, out p), "socks4 url rejected");
            AssertFalse(ProxyCore.TryParseProxyServer("ftp://127.0.0.1:21", out h, out p), "ftp url rejected");
            AssertFalse(ProxyCore.TryParseProxyServer("127.0.0.1:0", out h, out p), "port 0 rejected");
            AssertFalse(ProxyCore.TryParseProxyServer("127.0.0.1:65536", out h, out p), "port 65536 rejected");
            AssertFalse(ProxyCore.TryParseProxyServer("127.0.0.1", out h, out p), "missing port rejected");
            AssertFalse(ProxyCore.TryParseProxyServer("", out h, out p), "empty rejected");
        }

        private static void TestProxyUrlAndFormat()
        {
            AssertEqual("http://127.0.0.1:7897", ProxyCore.ProxyUrl("127.0.0.1", 7897), "ipv4 url");
            AssertEqual("http://[::1]:7897", ProxyCore.ProxyUrl("::1", 7897), "ipv6 url");
            AssertEqual("http://[::1]:7897", ProxyCore.ProxyUrl("[::1]", 7897), "bracketed ipv6 url");
            AssertEqual("[::1]:7897", ProxyCore.FormatEndpoint("::1", 7897), "ipv6 endpoint");
            AssertEqual("192.168.1.5:7897", ProxyCore.FormatEndpoint("192.168.1.5", 7897), "lan endpoint");
        }

        private static void TestHostHelpers()
        {
            AssertTrue(ProxyCore.IsValidHost("127.0.0.1"), "valid ipv4");
            AssertTrue(ProxyCore.IsValidHost("localhost"), "valid localhost");
            AssertTrue(ProxyCore.IsValidHost("::1"), "valid ipv6");
            AssertTrue(ProxyCore.IsValidHost("[::1]"), "valid bracketed ipv6");
            AssertFalse(ProxyCore.IsValidHost(""), "empty host");
            AssertFalse(ProxyCore.IsValidHost("127.0.0.1 80"), "whitespace host");
            AssertFalse(ProxyCore.IsValidHost("bad/host"), "slash host");
            AssertFalse(ProxyCore.IsValidHost("bad;host"), "semicolon host");
            AssertFalse(ProxyCore.IsValidHost("not:an:ip"), "invalid colon host");

            AssertTrue(ProxyCore.HostsEquivalent("localhost", "127.0.0.1"), "localhost == 127.0.0.1");
            AssertTrue(ProxyCore.HostsEquivalent("[::1]", "::1"), "[::1] == ::1");
            AssertTrue(ProxyCore.HostsEquivalent("::ffff:127.0.0.1", "127.0.0.1"), "v4-mapped == v4");
            AssertFalse(ProxyCore.HostsEquivalent("127.0.0.1", "192.168.1.5"), "loopback != lan");
        }

        private static void TestParseClashMixedPort()
        {
            string dir = CreateTempDir();
            try
            {
                string f1 = Path.Combine(dir, "config1.yaml");
                File.WriteAllText(f1, "\uFEFF# header\nmixed-port: \"7899\" # quoted\n", new UTF8Encoding(false));
                AssertEqual((int?)7899, ProxyCore.ParseClashMixedPort(f1), "bom + quoted + inline comment");

                string f2 = Path.Combine(dir, "config2.yaml");
                File.WriteAllText(f2, "mixed-port: '8001'\n", new UTF8Encoding(false));
                AssertEqual((int?)8001, ProxyCore.ParseClashMixedPort(f2), "single quoted");

                string f3 = Path.Combine(dir, "config3.yaml");
                File.WriteAllText(f3, "# mixed-port: 9999\nmixed-port: 70000\n", new UTF8Encoding(false));
                AssertEqual((int?)null, ProxyCore.ParseClashMixedPort(f3), "commented and out-of-range");
            }
            finally { SafeDeleteDir(dir); }
        }

        private static void TestReadTunState()
        {
            string dir = CreateTempDir();
            try
            {
                string verge = Path.Combine(dir, "verge.yaml");
                File.WriteAllText(verge, "\uFEFFenable_tun_mode: \"true\" # enabled\n", new UTF8Encoding(false));
                AssertEqual("on", ProxyCore.ReadTunState(dir), "verge quoted true");

                File.WriteAllText(verge, "enable_tun_mode: false # off\n", new UTF8Encoding(false));
                AssertEqual("off", ProxyCore.ReadTunState(dir), "verge false");

                File.WriteAllText(verge, "enable_tun_mode: trueish\n", new UTF8Encoding(false));
                AssertEqual("unknown", ProxyCore.ReadTunState(dir), "verge rejects prefix match");

                File.Delete(verge);
                string cv = Path.Combine(dir, "clash-verge.yaml");
                string yaml =
                    "tun:\n" +
                    "# top-level comment inside tun block\n" +
                    "  stack: system\n" +
                    "  enable: 'true' # comment\n" +
                    "dns:\n" +
                    "  enable: false\n";
                File.WriteAllText(cv, yaml, new UTF8Encoding(false));
                AssertEqual("on", ProxyCore.ReadTunState(dir), "tun with top-level comment");

                string yamlNoBleed =
                    "tun:\n" +
                    "  stack: system\n" +
                    "dns:\n" +
                    "  enable: true\n";
                File.WriteAllText(cv, yamlNoBleed, new UTF8Encoding(false));
                AssertEqual("unknown", ProxyCore.ReadTunState(dir), "tun must not bleed into dns");
            }
            finally { SafeDeleteDir(dir); }
        }

        private static void TestDetectPort()
        {
            string dir = CreateTempDir();
            try
            {
                Settings fresh = new Settings();
                PortDetection dDefault = ProxyCore.DetectPort(fresh, new SystemProxyInfo(), dir);
                AssertEqual("default", dDefault.Source, "fresh settings yields default");
                AssertEqual(7897, dDefault.Port, "default port 7897");

                Settings saved = new Settings();
                saved.Host = "127.0.0.1";
                saved.Port = 8888;
                saved.LoadedFromFile = true;
                PortDetection dSaved = ProxyCore.DetectPort(saved, new SystemProxyInfo(), dir);
                AssertEqual("saved", dSaved.Source, "loaded settings yields saved");
                AssertEqual(8888, dSaved.Port, "saved port 8888");

                File.WriteAllText(Path.Combine(dir, "clash-verge.yaml"), "mixed-port: 7900\n", new UTF8Encoding(false));
                PortDetection dClash = ProxyCore.DetectPort(saved, new SystemProxyInfo(), dir);
                AssertEqual("clash", dClash.Source, "clash overrides saved");
                AssertEqual(7900, dClash.Port, "clash port 7900");

                SystemProxyInfo sys = new SystemProxyInfo();
                sys.Enabled = true;
                sys.HasEndpoint = true;
                sys.Host = "192.168.1.10";
                sys.Port = 9090;
                PortDetection dSys = ProxyCore.DetectPort(saved, sys, dir);
                AssertEqual("system", dSys.Source, "system overrides clash");
                AssertEqual("192.168.1.10", dSys.Host, "system host");
                AssertEqual(9090, dSys.Port, "system port");
            }
            finally { SafeDeleteDir(dir); }
        }

        private static void TestIsListening()
        {
            AssertFalse(ProxyCore.IsListening("127.0.0.1", 99999), "invalid port");

            TcpListener l4 = new TcpListener(IPAddress.Loopback, 0);
            l4.Start();
            int port4 = ((IPEndPoint)l4.LocalEndpoint).Port;
            try
            {
                AssertTrue(ProxyCore.IsListening("127.0.0.1", port4), "ipv4 listening");
            }
            finally { l4.Stop(); }
            AssertFalse(ProxyCore.IsListening("127.0.0.1", port4), "ipv4 stopped");

            if (Socket.OSSupportsIPv6)
            {
                TcpListener l6 = null;
                try
                {
                    l6 = new TcpListener(IPAddress.IPv6Loopback, 0);
                    l6.Start();
                    int port6 = ((IPEndPoint)l6.LocalEndpoint).Port;
                    AssertTrue(ProxyCore.IsListening("::1", port6), "ipv6 listening");
                    AssertTrue(ProxyCore.IsListening("[::1]", port6), "bracketed ipv6 listening");
                }
                finally
                {
                    if (l6 != null) l6.Stop();
                }
            }
        }

        private static void TestEnvMatching()
        {
            AssertTrue(ConfigOps.NoProxyHasLoopback("localhost,127.0.0.1,::1"), "comma exact");
            AssertTrue(ConfigOps.NoProxyHasLoopback(" LOCALHOST ; 127.0.0.1 ; ::1 "), "semicolon + whitespace + case");
            AssertFalse(ConfigOps.NoProxyHasLoopback("notlocalhost.com,127.0.0.10,::1"), "substring must fail");
            AssertFalse(ConfigOps.NoProxyHasLoopback("localhost,127.0.0.1"), "missing ::1 must fail");

            AssertTrue(ConfigOps.EnvMatchesValues("127.0.0.1", 7897, "http://127.0.0.1:7897", "http://127.0.0.1:7897", "localhost,127.0.0.1,::1"), "all match");
            AssertFalse(ConfigOps.EnvMatchesValues("127.0.0.1", 7897, "http://127.0.0.1:7897", "http://127.0.0.1:7898", "localhost,127.0.0.1,::1"), "https mismatch");
        }

        private static void TestArgoOps()
        {
            string dir = CreateTempDir();
            string prefs = Path.Combine(dir, "sys_preferences.json");
            string backups = Path.Combine(dir, "backups");
            try
            {
                ArgoState missing = ConfigOps.ReadArgoState(prefs);
                AssertFalse(missing.Exists, "missing exists");

                ConfigOps.ApplyArgo(prefs, backups);
                ArgoState created = ConfigOps.ReadArgoState(prefs);
                AssertTrue(created.Exists && created.Valid && created.Enabled, "created enabled");

                ConfigOps.RollbackArgo(prefs, backups);
                AssertFalse(File.Exists(prefs), "rollback deletes empty file");
                AssertTrue(Directory.GetFiles(backups, "*.json").Length >= 1, "backup created on rollback");

                File.WriteAllText(prefs, "{\"Theme\":\"dark\",\"EnableProxyResolver\":false}", new UTF8Encoding(false));
                int backupBefore = Directory.GetFiles(backups, "*.json").Length;
                ConfigOps.ApplyArgo(prefs, backups);
                Dictionary<string, object> merged = Js.ParseObject(File.ReadAllText(prefs, Encoding.UTF8));
                AssertEqual("dark", Convert.ToString(merged["Theme"]), "preserves other key");
                AssertEqual(true, merged["EnableProxyResolver"], "sets true");
                AssertTrue(Directory.GetFiles(backups, "*.json").Length > backupBefore, "backup created on merge");

                ConfigOps.RollbackArgo(prefs, backups);
                Dictionary<string, object> afterRollback = Js.ParseObject(File.ReadAllText(prefs, Encoding.UTF8));
                AssertTrue(File.Exists(prefs), "keeps non-empty file");
                AssertEqual("dark", Convert.ToString(afterRollback["Theme"]), "preserves other key on rollback");
                AssertFalse(afterRollback.ContainsKey("EnableProxyResolver"), "removes EnableProxyResolver");

                string corrupt = "{not valid json";
                File.WriteAllText(prefs, corrupt, new UTF8Encoding(false));
                bool threw = false;
                try { ConfigOps.ApplyArgo(prefs, backups); }
                catch (Exception) { threw = true; }
                AssertTrue(threw, "corrupt json throws");
                AssertEqual(corrupt, File.ReadAllText(prefs, Encoding.UTF8), "corrupt file untouched");
            }
            finally { SafeDeleteDir(dir); }
        }

        private static void TestSettingsRoundTrip()
        {
            AssertEqual(0, Settings.NormalizeAutoRefreshSeconds(0), "normalize 0");
            AssertEqual(15, Settings.NormalizeAutoRefreshSeconds(15), "normalize 15");
            AssertEqual(30, Settings.NormalizeAutoRefreshSeconds(30), "normalize 30");
            AssertEqual(60, Settings.NormalizeAutoRefreshSeconds(60), "normalize 60");
            AssertEqual(30, Settings.NormalizeAutoRefreshSeconds(-5), "normalize negative -> 30");
            AssertEqual(30, Settings.NormalizeAutoRefreshSeconds(45), "normalize invalid -> 30");
            AssertEqual(30, Settings.NormalizeAutoRefreshSeconds(999), "normalize huge -> 30");

            string dir = CreateTempDir();
            string path = Path.Combine(dir, "settings.json");
            try
            {
                Settings missing = Settings.Load(path);
                AssertFalse(missing.LoadedFromFile, "missing file LoadedFromFile=false");
                AssertEqual(30, missing.AutoRefreshSeconds, "default auto-refresh 30s");

                // Legacy settings.json without AutoRefreshSeconds defaults to 30
                File.WriteAllText(path, "{\"Host\":\"127.0.0.1\",\"Port\":7897,\"Language\":\"auto\"}", new UTF8Encoding(false));
                Settings legacy = Settings.Load(path);
                AssertTrue(legacy.LoadedFromFile, "legacy file LoadedFromFile=true");
                AssertEqual(30, legacy.AutoRefreshSeconds, "legacy auto-refresh defaults to 30s");

                missing.Host = "127.0.0.1";
                missing.Port = 7999;
                missing.Language = "en";
                missing.AutoRefreshSeconds = 0;
                missing.Save(path);

                Settings loadedOff = Settings.Load(path);
                AssertTrue(loadedOff.LoadedFromFile, "saved file LoadedFromFile=true");
                AssertEqual(7999, loadedOff.Port, "roundtrip port");
                AssertEqual("en", loadedOff.Language, "roundtrip lang");
                AssertEqual(0, loadedOff.AutoRefreshSeconds, "roundtrip auto-refresh 0");

                loadedOff.AutoRefreshSeconds = 60;
                loadedOff.Save(path);
                Settings loaded60 = Settings.Load(path);
                AssertEqual(60, loaded60.AutoRefreshSeconds, "roundtrip auto-refresh 60");
            }
            finally { SafeDeleteDir(dir); }
        }

        private static void TestAnalyzeConnections()
        {
            HashSet<int> geminiPids = new HashSet<int>();
            geminiPids.Add(100);
            geminiPids.Add(200);
            HashSet<int> connectorPids = new HashSet<int>();
            connectorPids.Add(200);

            List<TcpConnectionInfo> conns = new List<TcpConnectionInfo>();
            conns.Add(new TcpConnectionInfo(200, IPAddress.Loopback, 7897, GeminiProbeRunner.TcpStateEstablished));
            conns.Add(new TcpConnectionInfo(200, IPAddress.IPv6Loopback, 7897, GeminiProbeRunner.TcpStateEstablished));
            conns.Add(new TcpConnectionInfo(100, IPAddress.Parse("142.250.1.1"), 443, 8)); // CLOSE_WAIT ignored
            conns.Add(new TcpConnectionInfo(100, IPAddress.Parse("142.250.1.1"), 443, 11)); // TIME_WAIT ignored
            conns.Add(new TcpConnectionInfo(999, IPAddress.Parse("8.8.8.8"), 443, GeminiProbeRunner.TcpStateEstablished)); // non-Gemini ignored

            GeminiProbe p1 = new GeminiProbe();
            GeminiProbeRunner.AnalyzeConnections(conns, geminiPids, connectorPids, "127.0.0.1", 7897, p1);
            AssertEqual(2, p1.ConnectorEstablished, "v4 + v6 loopback proxy");
            AssertEqual(0, p1.PublicEstablished, "closed/other pid ignored");

            // LAN proxy should be recognized as proxy, not public direct
            List<TcpConnectionInfo> lanConns = new List<TcpConnectionInfo>();
            lanConns.Add(new TcpConnectionInfo(200, IPAddress.Parse("192.168.1.5"), 7897, GeminiProbeRunner.TcpStateEstablished));
            GeminiProbe pLan = new GeminiProbe();
            GeminiProbeRunner.AnalyzeConnections(lanConns, geminiPids, connectorPids, "192.168.1.5", 7897, pLan);
            AssertEqual(1, pLan.ConnectorEstablished, "lan proxy recognized");
            AssertEqual(0, pLan.PublicEstablished, "lan proxy not counted as public");

            // IPv6 public leak, IPv4-mapped IPv6 public leak, and SYN_SENT public leak
            List<TcpConnectionInfo> leaks = new List<TcpConnectionInfo>();
            leaks.Add(new TcpConnectionInfo(100, IPAddress.Parse("2001:4860:4860::8888"), 443, GeminiProbeRunner.TcpStateEstablished));
            leaks.Add(new TcpConnectionInfo(100, IPAddress.Parse("::ffff:8.8.4.4"), 443, GeminiProbeRunner.TcpStateEstablished));
            leaks.Add(new TcpConnectionInfo(100, IPAddress.Parse("1.1.1.1"), 443, GeminiProbeRunner.TcpStateSynSent));
            leaks.Add(new TcpConnectionInfo(100, IPAddress.Parse("fe80::1"), 443, GeminiProbeRunner.TcpStateEstablished)); // link-local ignored
            GeminiProbe pLeak = new GeminiProbe();
            GeminiProbeRunner.AnalyzeConnections(leaks, geminiPids, connectorPids, "127.0.0.1", 7897, pLeak);
            AssertEqual(3, pLeak.PublicEstablished, "ipv6 + v4-mapped + syn_sent leaks counted");
        }

        private static void TestQueryTcpSmoke()
        {
            List<TcpConnectionInfo> conns;
            bool ok = GeminiProbeRunner.TryQueryTcpConnections(out conns);
            AssertTrue(ok, "TryQueryTcpConnections succeeds on Windows");
            AssertTrue(conns != null, "connections list non-null");
        }

        private static void TestAnalyzeUdpEndpoints()
        {
            HashSet<int> geminiPids = new HashSet<int>();
            geminiPids.Add(100);
            geminiPids.Add(200);

            List<UdpEndpointInfo> endpoints = new List<UdpEndpointInfo>();
            endpoints.Add(new UdpEndpointInfo(100, IPAddress.Loopback, 5000));             // loopback v4 ignored
            endpoints.Add(new UdpEndpointInfo(100, IPAddress.IPv6Loopback, 5001));         // loopback v6 ignored
            endpoints.Add(new UdpEndpointInfo(100, IPAddress.Parse("::ffff:127.0.0.1"), 5002)); // v4-mapped loopback ignored
            endpoints.Add(new UdpEndpointInfo(100, IPAddress.Any, 0));                     // port 0 ignored
            endpoints.Add(new UdpEndpointInfo(999, IPAddress.Any, 5003));                  // non-Gemini PID ignored
            endpoints.Add(new UdpEndpointInfo(100, IPAddress.Any, 5004));                  // wildcard v4 counted
            endpoints.Add(new UdpEndpointInfo(200, IPAddress.IPv6Any, 5005));              // wildcard v6 counted
            endpoints.Add(new UdpEndpointInfo(200, IPAddress.Parse("192.168.1.5"), 5006)); // LAN interface counted

            GeminiProbe probe = new GeminiProbe();
            GeminiProbeRunner.AnalyzeUdpEndpoints(endpoints, geminiPids, probe);
            AssertEqual(3, probe.NonLoopbackUdpCount, "counts wildcard v4/v6 and LAN UDP sockets");
        }

        private static void TestQueryUdpSmoke()
        {
            List<UdpEndpointInfo> endpoints;
            bool ok = GeminiProbeRunner.TryQueryUdpEndpoints(out endpoints);
            AssertTrue(ok, "TryQueryUdpEndpoints succeeds on Windows");
            AssertTrue(endpoints != null, "udp endpoints list non-null");
        }

        private static void TestStatusCollectorMatrix()
        {
            SystemProxyInfo sysOk = new SystemProxyInfo();
            sysOk.Enabled = true;
            sysOk.HasEndpoint = true;
            sysOk.Host = "127.0.0.1";
            sysOk.Port = 7897;
            sysOk.Raw = "127.0.0.1:7897";

            ArgoState argoOk = new ArgoState();
            argoOk.Exists = true;
            argoOk.Valid = true;
            argoOk.Enabled = true;

            GeminiProbe gemOk = new GeminiProbe();
            gemOk.Running = true;
            gemOk.ProcessCount = 4;
            gemOk.NetstatOk = true;
            gemOk.ConnectorEstablished = 1;
            gemOk.PublicEstablished = 0;
            gemOk.UdpTableOk = true;
            gemOk.NonLoopbackUdpCount = 0;

            StatusReport ready = StatusCollector.BuildReport(
                "127.0.0.1", 7897, sysOk, true, "off", argoOk,
                "http://127.0.0.1:7897", "http://127.0.0.1:7897", "localhost,127.0.0.1,::1", gemOk);
            AssertTrue(ready.Ready, "all green is ready");
            AssertFalse(ready.UdpWarning, "0 udp has no warning");
            AssertEqual(0, ready.NotReadyCount, "ready attention count is 0");
            AssertEqual(8, ready.Items.Count, "report has 8 check items");
            AssertEqual(CheckLevel.Ok, ready.Items[7].Level, "0 udp item is Ok");

            // Non-loopback UDP while TUN off raises advisory UdpWarning without breaking TCP Ready
            GeminiProbe gemUdp = new GeminiProbe();
            gemUdp.Running = true;
            gemUdp.ProcessCount = 4;
            gemUdp.NetstatOk = true;
            gemUdp.ConnectorEstablished = 1;
            gemUdp.PublicEstablished = 0;
            gemUdp.UdpTableOk = true;
            gemUdp.NonLoopbackUdpCount = 2;
            StatusReport udpWarn = StatusCollector.BuildReport(
                "127.0.0.1", 7897, sysOk, true, "off", argoOk,
                "http://127.0.0.1:7897", "http://127.0.0.1:7897", "localhost,127.0.0.1,::1", gemUdp);
            AssertTrue(udpWarn.Ready && udpWarn.UdpWarning, "udp activity raises UdpWarning while TCP stays Ready");
            AssertEqual(CheckLevel.Warn, udpWarn.Items[7].Level, "udp warn item level");

            // Non-loopback UDP while TUN on is Info (handled by TUN)
            StatusReport udpTun = StatusCollector.BuildReport(
                "127.0.0.1", 7897, sysOk, true, "on", argoOk,
                "http://127.0.0.1:7897", "http://127.0.0.1:7897", "localhost,127.0.0.1,::1", gemUdp);
            AssertFalse(udpTun.UdpWarning, "udp under TUN does not raise advisory warning");
            AssertEqual(CheckLevel.Info, udpTun.Items[7].Level, "udp under TUN is Info");

            // UDP table failure shows Warn without breaking TCP Ready
            GeminiProbe gemUdpFail = new GeminiProbe();
            gemUdpFail.Running = true;
            gemUdpFail.ProcessCount = 4;
            gemUdpFail.NetstatOk = true;
            gemUdpFail.UdpTableOk = false;
            StatusReport udpFail = StatusCollector.BuildReport(
                "127.0.0.1", 7897, sysOk, true, "off", argoOk,
                "http://127.0.0.1:7897", "http://127.0.0.1:7897", "localhost,127.0.0.1,::1", gemUdpFail);
            AssertEqual(CheckLevel.Warn, udpFail.Items[7].Level, "udp table failure is Warn");
            AssertFalse(udpFail.UdpWarning, "udp table failure does not falsely claim UDP sockets detected");

            // System proxy port mismatch must NOT be ready
            StatusReport mismatch = StatusCollector.BuildReport(
                "127.0.0.1", 7898, sysOk, true, "off", argoOk,
                "http://127.0.0.1:7898", "http://127.0.0.1:7898", "localhost,127.0.0.1,::1", gemOk);
            AssertFalse(mismatch.Ready, "sys proxy mismatch is not ready");
            AssertTrue(mismatch.NotReadyCount >= 1, "sys proxy mismatch counted");

            // Netstat failure while Gemini running must have NotReadyCount >= 1
            GeminiProbe gemNetFail = new GeminiProbe();
            gemNetFail.Running = true;
            gemNetFail.ProcessCount = 2;
            gemNetFail.NetstatOk = false;
            StatusReport netFail = StatusCollector.BuildReport(
                "127.0.0.1", 7897, sysOk, true, "off", argoOk,
                "http://127.0.0.1:7897", "http://127.0.0.1:7897", "localhost,127.0.0.1,::1", gemNetFail);
            AssertFalse(netFail.Ready, "netstat failure is not ready");
            AssertEqual(1, netFail.NotReadyCount, "netstat failure counted as attention");

            // HTTPS_PROXY-only mismatch names HTTPS_PROXY
            StatusReport httpsMismatch = StatusCollector.BuildReport(
                "127.0.0.1", 7897, sysOk, true, "off", argoOk,
                "http://127.0.0.1:7897", "http://127.0.0.1:7898", "localhost,127.0.0.1,::1", gemOk);
            AssertFalse(httpsMismatch.Ready, "https mismatch not ready");
            AssertTrue(httpsMismatch.Items[4].Detail.IndexOf("HTTPS_PROXY", StringComparison.Ordinal) >= 0, "mentions HTTPS_PROXY");

            // TUN on
            StatusReport tunOn = StatusCollector.BuildReport(
                "127.0.0.1", 7897, sysOk, true, "on", argoOk,
                "http://127.0.0.1:7897", "http://127.0.0.1:7897", "localhost,127.0.0.1,::1", gemOk);
            AssertTrue(tunOn.TunOn && !tunOn.Ready, "tun on blocks ready");
        }

        private static void TestCliParseArgs()
        {
            CliOptions ok = Cli.ParseArgs(new string[] { "--status", "--port", "7898", "--host", "[::1]", "--lang", "en", "--out", "a.txt" });
            AssertFalse(ok.BadArg, "valid args");
            AssertEqual("status", ok.Command, "status cmd");
            AssertEqual((int?)7898, ok.Port, "port 7898");
            AssertEqual("[::1]", ok.Host, "host [::1]");
            AssertEqual("en", ok.Lang, "lang en");
            AssertEqual("a.txt", ok.OutFile, "out file");

            AssertTrue(Cli.ParseArgs(new string[] { "--status", "--port", "99999" }).BadArg, "port 99999 rejected");
            AssertTrue(Cli.ParseArgs(new string[] { "--status", "--port", "0" }).BadArg, "port 0 rejected");
            AssertTrue(Cli.ParseArgs(new string[] { "--status", "--lang", "fr" }).BadArg, "lang fr rejected");
            AssertTrue(Cli.ParseArgs(new string[] { "--apply", "--rollback" }).BadArg, "multiple commands rejected");
            AssertTrue(Cli.ParseArgs(new string[] { "--help", "--unknown" }).BadArg, "help + unknown rejected");
            AssertTrue(Cli.ParseArgs(new string[] { "--status", "--host", "bad host" }).BadArg, "invalid host rejected");
        }
    }
}
