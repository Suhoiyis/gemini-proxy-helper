using System;
using System.Collections.Generic;
using System.Globalization;

namespace GeminiProxyHelper
{
    public static class StatusCollector
    {
        public static StatusReport Collect(string host, int port)
        {
            StatusReport r = new StatusReport();
            string h = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host.Trim();
            r.TargetHost = h;
            r.TargetPort = port;
            string endpoint = h + ":" + port.ToString(CultureInfo.InvariantCulture);
            r.TargetUrl = ProxyCore.ProxyUrl(h, port);

            r.SysProxy = ProxyCore.ReadSystemProxy();
            r.Listening = ProxyCore.IsListening(h, port);
            r.TunState = ProxyCore.ReadTunState();
            r.TunOn = r.TunState == "on";
            r.Argo = ConfigOps.ReadArgoState();
            r.HttpEnv = ConfigOps.GetUserEnv("HTTP_PROXY");
            r.HttpsEnv = ConfigOps.GetUserEnv("HTTPS_PROXY");
            r.NoProxyEnv = ConfigOps.GetUserEnv("NO_PROXY");
            r.EnvOk = ConfigOps.EnvMatches(h, port);
            r.Gemini = GeminiProbeRunner.Run(port);

            int attention = 0;

            CheckItem portItem = new CheckItem();
            portItem.Name = L.T("CheckPort");
            portItem.Detail = r.Listening ? L.F("DetailPortOk", endpoint) : L.F("DetailPortNo", endpoint);
            portItem.Level = r.Listening ? CheckLevel.Ok : CheckLevel.Fail;
            r.Items.Add(portItem);
            if (!r.Listening) attention++;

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
            bool proxyMatch = string.Equals(r.HttpEnv, expected, StringComparison.OrdinalIgnoreCase)
                           && string.Equals(r.HttpsEnv, expected, StringComparison.OrdinalIgnoreCase);
            string no = r.NoProxyEnv ?? "";
            bool noMatch = no.IndexOf("localhost", StringComparison.OrdinalIgnoreCase) >= 0
                        && no.IndexOf("127.0.0.1", StringComparison.Ordinal) >= 0;
            if (r.EnvOk)
            {
                envItem.Level = CheckLevel.Ok;
                envItem.Detail = L.F("DetailEnvOk", expected);
            }
            else if (!proxyMatch)
            {
                envItem.Level = CheckLevel.Fail;
                string cur = string.IsNullOrEmpty(r.HttpEnv) ? "(unset)" : r.HttpEnv;
                envItem.Detail = L.F("DetailEnvBad", cur, expected);
            }
            else
            {
                envItem.Level = CheckLevel.Fail;
                envItem.Detail = L.T("DetailEnvBadNoProxy");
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


            r.NotReadyCount = attention;
            bool gemOk = !r.Gemini.Running || (r.Gemini.NetstatOk && r.Gemini.PublicEstablished == 0);
            r.Ready = r.SysProxy.Enabled && r.SysProxy.HasEndpoint && r.Listening && !r.TunOn
                      && r.Argo.Valid && r.Argo.Enabled && r.EnvOk && gemOk;
            return r;
        }
    }
}
