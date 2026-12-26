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
                // Validate and update sys_preferences.json first so a corrupt file never leaves half-applied state.
                ConfigOps.ApplyArgo();
                bool cleaned = ConfigOps.RemoveEnv();
                if (saveSettings && settings != null)
                {
                    settings.Host = h;
                    settings.Port = port;
                    settings.Save();
                }
                string url = ProxyCore.ProxyUrl(h, port);
                Log.Write("Applied: sys_preferences EnableProxyResolver=true, target=" + url + (cleaned ? ", removed global proxy env vars" : ", global proxy env already clean"));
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
            try { ConfigOps.ClearLaunchState(); }
            catch (Exception ex) { err += " " + ex.Message; }
            if (err.Trim().Length > 0)
            {
                Log.Write("Rollback failed: " + err);
                return OpResult.Fail(err.Trim());
            }
            Log.Write("Rolled back: cleared global proxy env vars, launch state, and EnableProxyResolver");
            return OpResult.Good(L.T("MsgRolledBack"));
        }

        public static OpResult LaunchGemini(string host, int port, bool injectProxy)
        {
            string exe = FindGeminiExe();
            if (string.IsNullOrEmpty(exe)) return OpResult.Fail(L.T("MsgGeminiNotInstalled"));

            string h = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host.Trim();
            if (injectProxy)
            {
                if (port < 1 || port > 65535) return OpResult.Fail(L.T("MsgInvalidPort"));
                if (!ProxyCore.IsValidHost(h)) return OpResult.Fail(L.T("MsgInvalidHost"));
            }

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

                ProcessStartInfo psi = new ProcessStartInfo(exe);
                psi.UseShellExecute = false;
                psi.WorkingDirectory = Path.GetDirectoryName(exe);
                psi.EnvironmentVariables.Remove("HTTP_PROXY");
                psi.EnvironmentVariables.Remove("HTTPS_PROXY");
                psi.EnvironmentVariables.Remove("NO_PROXY");

                string url = "";
                if (injectProxy)
                {
                    url = ProxyCore.ProxyUrl(h, port);
                    psi.EnvironmentVariables["HTTP_PROXY"] = url;
                    psi.EnvironmentVariables["HTTPS_PROXY"] = url;
                    psi.EnvironmentVariables["NO_PROXY"] = ProxyCore.NoProxyDefault;
                }

                int pid = 0;
                long startTicks = DateTime.UtcNow.Ticks;
                using (Process started = Process.Start(psi))
                {
                    if (started != null)
                    {
                        pid = started.Id;
                        try
                        {
                            startTicks = started.StartTime.ToUniversalTime().Ticks;
                        }
                        catch { }
                    }
                }

                LaunchState st = new LaunchState();
                st.Pid = pid;
                st.StartTimeUtcTicks = startTicks;
                st.Injected = injectProxy;
                st.ProxyUrl = url;
                ConfigOps.SaveLaunchState(st);

                if (injectProxy)
                {
                    Log.Write("Launched Gemini with process proxy " + url + ": " + exe + " (PID " + pid + ")");
                    return OpResult.Good(L.F("MsgLaunchedProxy", url));
                }
                else
                {
                    Log.Write("Launched Gemini without process proxy: " + exe + " (PID " + pid + ")");
                    return OpResult.Good(L.T("MsgLaunchedDirect"));
                }
            }
            catch (Exception ex)
            {
                Log.Write("LaunchGemini failed: " + ex);
                return OpResult.Fail(ex.Message);
            }
        }

        public static OpResult RestartGemini(string host, int port, bool injectProxy)
        {
            return LaunchGemini(host, port, injectProxy);
        }
    }
}
