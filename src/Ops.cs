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
            foreach (string name in GeminiProbeRunner.ProcessNames)
            {
                Process[] procs = null;
                try
                {
                    procs = Process.GetProcessesByName(name);
                    if (procs.Length > 0) return true;
                }
                catch { }
                finally
                {
                    if (procs != null)
                    {
                        for (int i = 0; i < procs.Length; i++)
                        {
                            try { procs[i].Dispose(); } catch { }
                        }
                    }
                }
            }
            return false;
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
            string h = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host.Trim();
            if (!ProxyCore.IsValidHost(h)) return OpResult.Fail(L.T("MsgInvalidHost"));
            try
            {
                // Validate and update sys_preferences.json first so a corrupt file never leaves half-applied env vars.
                ConfigOps.ApplyArgo();
                ConfigOps.ApplyEnv(h, port);
                if (saveSettings && settings != null)
                {
                    settings.Host = h;
                    settings.Port = port;
                    settings.Save();
                }
                string url = ProxyCore.ProxyUrl(h, port);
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
            try { ConfigOps.RollbackArgo(); }
            catch (Exception ex) { err += ex.Message; }
            try { ConfigOps.RemoveEnv(); }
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
                bool killedAny = false;
                foreach (string n in GeminiProbeRunner.ProcessNames)
                {
                    Process[] procs = null;
                    try
                    {
                        procs = Process.GetProcessesByName(n);
                        foreach (Process p in procs)
                        {
                            try
                            {
                                p.Kill();
                                killedAny = true;
                                p.WaitForExit(3000);
                            }
                            catch { }
                        }
                    }
                    finally
                    {
                        if (procs != null)
                        {
                            for (int i = 0; i < procs.Length; i++)
                            {
                                try { procs[i].Dispose(); } catch { }
                            }
                        }
                    }
                }
                if (killedAny) Thread.Sleep(500);
                ProcessStartInfo psi = new ProcessStartInfo("explorer.exe", "\"" + exe + "\"");
                psi.UseShellExecute = true;
                using (Process started = Process.Start(psi)) { }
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
