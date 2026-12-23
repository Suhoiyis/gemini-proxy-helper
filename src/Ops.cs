using System;
using System.Diagnostics;
using System.IO;
using System.Threading;

namespace GeminiProxyHelper
{
    public static class Ops
    {
        public static bool GeminiRunning()
        {
            try
            {
                return Process.GetProcessesByName("Gemini").Length > 0;
            }
            catch
            {
                return false;
            }
        }

        public static string FindGeminiExe()
        {
            try
            {
                if (!Directory.Exists(AppPaths.GeminiRoot)) return null;
                string best = null;
                Version bestVer = null;
                string[] dirs = Directory.GetDirectories(AppPaths.GeminiRoot, "app-*");
                foreach (string dir in dirs)
                {
                    string name = Path.GetFileName(dir);
                    string suffix = name.Substring(4);
                    Version v;
                    if (!Version.TryParse(suffix, out v)) continue;
                    string exe = Path.Combine(dir, "Gemini.exe");
                    if (!File.Exists(exe)) continue;
                    if (bestVer == null || v > bestVer)
                    {
                        bestVer = v;
                        best = exe;
                    }
                }
                return best;
            }
            catch (Exception ex)
            {
                Log.Write("FindGeminiExe failed: " + ex.Message);
                return null;
            }
        }

        public static OpResult Apply(Settings settings, string host, int port, bool saveSettings)
        {
            if (port < 1 || port > 65535) return OpResult.Fail(L.T("MsgInvalidPort"));
            try
            {
                ConfigOps.ApplyEnv(host, port);
                ConfigOps.ApplyArgo();
                if (saveSettings && settings != null)
                {
                    settings.Host = host;
                    settings.Port = port;
                    settings.Save();
                }
                string url = ProxyCore.ProxyUrl(host, port);
                Log.Write("Applied: env -> " + url + ", sys_preferences EnableProxyResolver=true");
                return OpResult.Good(L.T("MsgApplied"));
            }
            catch (Exception ex)
            {
                Log.Write("Apply failed: " + ex);
                return OpResult.Fail(ex.Message);
            }
        }

        public static OpResult Rollback()
        {
            string err = "";
            try { ConfigOps.RemoveEnv(); }
            catch (Exception ex) { err += ex.Message; }
            try { ConfigOps.RollbackArgo(); }
            catch (Exception ex) { err += " " + ex.Message; }
            if (err.Trim().Length > 0)
            {
                Log.Write("Rollback failed: " + err);
                return OpResult.Fail(err.Trim());
            }
            Log.Write("Rolled back: removed the three env vars and EnableProxyResolver");
            return OpResult.Good(L.T("MsgRolledBack"));
        }

        public static OpResult RestartGemini()
        {
            string exe = FindGeminiExe();
            if (string.IsNullOrEmpty(exe)) return OpResult.Fail(L.T("MsgGeminiNotInstalled"));
            try
            {
                string[] names = new string[] { "Gemini", "GeminiConnector", "GeminiAppLauncher", "GeminiCrashpadHandler" };
                foreach (string n in names)
                {
                    foreach (Process p in Process.GetProcessesByName(n))
                    {
                        try { p.Kill(); } catch { }
                        p.Dispose();
                    }
                }
                Thread.Sleep(1800);
                ProcessStartInfo psi = new ProcessStartInfo("explorer.exe", "\"" + exe + "\"");
                psi.UseShellExecute = true;
                Process.Start(psi);
                Log.Write("Restarted Gemini: " + exe);
                return OpResult.Good(L.T("MsgRestarted"));
            }
            catch (Exception ex)
            {
                Log.Write("Restart failed: " + ex);
                return OpResult.Fail(ex.Message);
            }
        }
    }
}
