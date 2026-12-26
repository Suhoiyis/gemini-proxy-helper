using System;

namespace GeminiProxyHelper
{
    public static class StatusCollector
    {
        public static StatusReport Collect(string host, int port)
        {
            string h = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host.Trim();
            SystemProxyInfo sysProxy = ProxyCore.ReadSystemProxy();
            bool listening = ProxyCore.IsListening(h, port);
            string tunState = ProxyCore.ReadTunState();
            ArgoState argo = ConfigOps.ReadArgoState();
            string httpEnv = ConfigOps.GetUserEnv("HTTP_PROXY");
            string httpsEnv = ConfigOps.GetUserEnv("HTTPS_PROXY");
            string noProxyEnv = ConfigOps.GetUserEnv("NO_PROXY");
            GeminiProbe gemini = GeminiProbeRunner.Run(h, port);
            return BuildReport(h, port, sysProxy, listening, tunState, argo, httpEnv, httpsEnv, noProxyEnv, gemini);
        }

        public static StatusReport BuildReport(
            string host,
            int port,
            SystemProxyInfo sysProxy,
            bool listening,
            string tunState,
            ArgoState argo,
            string httpEnv,
            string httpsEnv,
            string noProxyEnv,
            GeminiProbe gemini)
        {
            StatusReport r = new StatusReport();
            string h = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host.Trim();
            r.TargetHost = h;
            r.TargetPort = port;
            string endpoint = ProxyCore.FormatEndpoint(h, port);
            r.TargetUrl = ProxyCore.ProxyUrl(h, port);

            r.SysProxy = sysProxy ?? new SystemProxyInfo();
            r.Listening = listening;
            r.TunState = string.IsNullOrEmpty(tunState) ? "unknown" : tunState;
            r.TunOn = r.TunState == "on";
            r.Argo = argo ?? new ArgoState();
            r.HttpEnv = httpEnv ?? "";
            r.HttpsEnv = httpsEnv ?? "";
            r.NoProxyEnv = noProxyEnv ?? "";
            r.GlobalEnvClean = ConfigOps.IsGlobalProxyEnvClean(r.HttpEnv, r.HttpsEnv);
            r.Gemini = gemini ?? new GeminiProbe();

            int attention = 0;

            CheckItem portItem = new CheckItem();
            portItem.Name = L.T("CheckPort");
            portItem.Detail = r.Listening ? L.F("DetailPortOk", endpoint) : L.F("DetailPortNo", endpoint);
            portItem.Level = r.Listening ? CheckLevel.Ok : CheckLevel.Fail;
            r.Items.Add(portItem);
            if (!r.Listening) attention++;

            bool sysMatch = r.SysProxy.Enabled
                         && r.SysProxy.HasEndpoint
                         && r.SysProxy.Port == port
                         && ProxyCore.HostsEquivalent(r.SysProxy.Host, h);
            CheckItem sysItem = new CheckItem();
            sysItem.Name = L.T("CheckSysProxy");
            if (!r.SysProxy.Enabled)
            {
                sysItem.Detail = L.T("DetailSysOff");
                sysItem.Level = CheckLevel.Fail;
            }
            else if (!r.SysProxy.HasEndpoint)
            {
                sysItem.Detail = L.F("DetailSysBad", r.SysProxy.Raw);
                sysItem.Level = CheckLevel.Fail;
            }
            else if (!sysMatch)
            {
                sysItem.Detail = L.F("DetailSysMismatch", ProxyCore.FormatEndpoint(r.SysProxy.Host, r.SysProxy.Port), endpoint);
                sysItem.Level = CheckLevel.Fail;
            }
            else
            {
                sysItem.Detail = L.F("DetailSysOn", r.SysProxy.Raw);
                sysItem.Level = CheckLevel.Ok;
            }
            r.Items.Add(sysItem);
            if (sysItem.Level == CheckLevel.Fail) attention++;

            CheckItem tunItem = new CheckItem();
            tunItem.Name = L.T("CheckTun");
            if (r.TunState == "on")
            {
                tunItem.Level = CheckLevel.Warn;
                tunItem.Detail = L.T("DetailTunOn");
            }
            else if (r.TunState == "off")
            {
                tunItem.Level = CheckLevel.Ok;
                tunItem.Detail = L.T("DetailTunOff");
            }
            else
            {
                tunItem.Level = CheckLevel.Info;
                tunItem.Detail = L.T("DetailTunUnknown");
            }
            r.Items.Add(tunItem);

            CheckItem argoItem = new CheckItem();
            argoItem.Name = L.T("CheckArgo");
            if (!r.Argo.Exists)
            {
                argoItem.Level = CheckLevel.Fail;
                argoItem.Detail = L.T("DetailArgoMissing");
            }
            else if (!r.Argo.Valid)
            {
                argoItem.Level = CheckLevel.Fail;
                argoItem.Detail = L.T("DetailArgoInvalid");
            }
            else if (r.Argo.Enabled)
            {
                argoItem.Level = CheckLevel.Ok;
                argoItem.Detail = L.T("DetailArgoOn");
            }
            else
            {
                argoItem.Level = CheckLevel.Fail;
                argoItem.Detail = L.T("DetailArgoOff");
            }
            r.Items.Add(argoItem);
            if (argoItem.Level == CheckLevel.Fail) attention++;

            CheckItem envItem = new CheckItem();
            envItem.Name = L.T("CheckEnv");
            string expected = r.TargetUrl;
            if (!r.GlobalEnvClean)
            {
                r.EnvOk = false;
                envItem.Level = CheckLevel.Fail;
                bool hasHttp = !string.IsNullOrWhiteSpace(r.HttpEnv);
                bool hasHttps = !string.IsNullOrWhiteSpace(r.HttpsEnv);
                if (hasHttp && hasHttps)
                    envItem.Detail = L.F("DetailEnvGlobalDirty", "HTTP_PROXY / HTTPS_PROXY", r.HttpEnv);
                else if (hasHttp)
                    envItem.Detail = L.F("DetailEnvGlobalDirty", "HTTP_PROXY", r.HttpEnv);
                else
                    envItem.Detail = L.F("DetailEnvGlobalDirty", "HTTPS_PROXY", r.HttpsEnv);
            }
            else if (!r.Gemini.Running)
            {
                r.EnvOk = true;
                envItem.Level = CheckLevel.Ok;
                envItem.Detail = L.F("DetailEnvCleanIdle", expected);
            }
            else if (r.Gemini.LaunchedWithProxy)
            {
                r.EnvOk = true;
                envItem.Level = CheckLevel.Ok;
                envItem.Detail = L.F("DetailEnvInjected", expected);
            }
            else if (!string.IsNullOrEmpty(r.Gemini.LaunchedProxyUrl))
            {
                r.EnvOk = false;
                envItem.Level = CheckLevel.Fail;
                envItem.Detail = L.F("DetailEnvInjectedMismatch", r.Gemini.LaunchedProxyUrl, expected);
            }
            else if (r.Gemini.NetstatOk && r.Gemini.ConnectorEstablished > 0 && r.Gemini.PublicEstablished == 0)
            {
                r.EnvOk = true;
                envItem.Level = CheckLevel.Ok;
                envItem.Detail = L.F("DetailEnvCleanActive", expected);
            }
            else
            {
                r.EnvOk = false;
                envItem.Level = CheckLevel.Fail;
                envItem.Detail = L.T("DetailEnvNotInjected");
            }
            r.Items.Add(envItem);
            if (envItem.Level == CheckLevel.Fail) attention++;

            CheckItem gemItem = new CheckItem();
            gemItem.Name = L.T("CheckGemini");
            gemItem.Level = CheckLevel.Info;
            if (r.Gemini.Running) gemItem.Detail = L.F("DetailGeminiRun", r.Gemini.ProcessCount);
            else gemItem.Detail = L.T("DetailGeminiNone");
            r.Items.Add(gemItem);

            CheckItem connItem = new CheckItem();
            connItem.Name = L.T("CheckConnector");
            if (!r.Gemini.Running)
            {
                connItem.Level = CheckLevel.Info;
                connItem.Detail = L.T("DetailConnIdle");
            }
            else if (!r.Gemini.NetstatOk)
            {
                connItem.Level = CheckLevel.Warn;
                connItem.Detail = L.T("DetailConnUnknown");
                attention++;
            }
            else if (r.Gemini.PublicEstablished == 0)
            {
                connItem.Level = CheckLevel.Ok;
                connItem.Detail = r.Gemini.ConnectorEstablished > 0
                    ? L.F("DetailConnOk", r.TargetUrl, r.Gemini.PublicEstablished)
                    : L.T("DetailConnIdleOk");
            }
            else
            {
                connItem.Level = CheckLevel.Fail;
                connItem.Detail = L.F("DetailConnNot", r.TargetUrl, r.Gemini.PublicEstablished);
            }
            r.Items.Add(connItem);
            if (connItem.Level == CheckLevel.Fail) attention++;

            CheckItem udpItem = new CheckItem();
            udpItem.Name = L.T("CheckUdp");
            if (!r.Gemini.Running)
            {
                udpItem.Level = CheckLevel.Info;
                udpItem.Detail = L.T("DetailUdpIdle");
            }
            else if (!r.Gemini.UdpTableOk)
            {
                udpItem.Level = CheckLevel.Warn;
                udpItem.Detail = L.T("DetailUdpUnknown");
            }
            else if (r.Gemini.NonLoopbackUdpCount == 0)
            {
                udpItem.Level = CheckLevel.Ok;
                udpItem.Detail = L.T("DetailUdpOk");
            }
            else if (r.TunOn)
            {
                udpItem.Level = CheckLevel.Info;
                udpItem.Detail = L.F("DetailUdpTun", r.Gemini.NonLoopbackUdpCount);
            }
            else
            {
                udpItem.Level = CheckLevel.Warn;
                udpItem.Detail = L.F("DetailUdpWarn", r.Gemini.NonLoopbackUdpCount);
                r.UdpWarning = true;
            }
            r.Items.Add(udpItem);

            r.NotReadyCount = attention;
            bool gemOk = !r.Gemini.Running || (r.Gemini.NetstatOk && r.Gemini.PublicEstablished == 0);
            r.Ready = sysMatch && r.Listening && !r.TunOn
                      && r.Argo.Valid && r.Argo.Enabled && r.EnvOk && gemOk;
            return r;
        }
    }
}
