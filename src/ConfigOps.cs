using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32;

namespace GeminiProxyHelper
{
    public static class ConfigOps
    {
        private const string EnvironmentSubKey = "Environment";

        [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, IntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out IntPtr lpdwResult);

        public static ArgoState ReadArgoState()
        {
            return ReadArgoState(AppPaths.SysPrefsFile);
        }

        public static ArgoState ReadArgoState(string sysPrefsFile)
        {
            ArgoState st = new ArgoState();
            try
            {
                if (string.IsNullOrEmpty(sysPrefsFile) || !File.Exists(sysPrefsFile)) return st;
                st.Exists = true;
                string text = File.ReadAllText(sysPrefsFile, Encoding.UTF8);
                Dictionary<string, object> map = Js.ParseObject(text);
                if (map == null) return st;
                st.Valid = true;
                object v;
                if (map.TryGetValue("EnableProxyResolver", out v) && v is bool)
                    st.Enabled = (bool)v;
                return st;
            }
            catch
            {
                st.Valid = false;
                st.Enabled = false;
                return st;
            }
        }

        private static void BackupSysPrefs(string backupDir, string content)
        {
            Directory.CreateDirectory(backupDir);
            string name = "sys_preferences." + DateTime.Now.ToString("yyyyMMdd-HHmmssfff") + ".json";
            File.WriteAllText(Path.Combine(backupDir, name), content, new UTF8Encoding(false));
        }

        private static void WriteTextAtomic(string path, string text)
        {
            string dir = Path.GetDirectoryName(path);
            if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
            string tmp = path + ".tmp-" + System.Diagnostics.Process.GetCurrentProcess().Id.ToString();
            try
            {
                File.WriteAllText(tmp, text, new UTF8Encoding(false));
                try
                {
                    if (File.Exists(path)) File.Replace(tmp, path, null);
                    else File.Move(tmp, path);
                }
                catch
                {
                    File.Copy(tmp, path, true);
                }
            }
            finally
            {
                try
                {
                    if (File.Exists(tmp)) File.Delete(tmp);
                }
                catch { }
            }
        }

        public static void ApplyArgo()
        {
            ApplyArgo(AppPaths.SysPrefsFile, AppPaths.BackupDir);
        }

        public static void ApplyArgo(string sysPrefsFile, string backupDir)
        {
            string dir = Path.GetDirectoryName(sysPrefsFile);
            if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
            Dictionary<string, object> map;
            if (File.Exists(sysPrefsFile))
            {
                string text = File.ReadAllText(sysPrefsFile, Encoding.UTF8);
                map = Js.ParseObject(text);
                if (map == null) throw new InvalidOperationException("sys_preferences.json is not a JSON object");
                BackupSysPrefs(backupDir, text);
            }
            else
            {
                map = new Dictionary<string, object>();
            }
            map["EnableProxyResolver"] = true;
            WriteTextAtomic(sysPrefsFile, Js.Serialize(map));
        }

        public static void RollbackArgo()
        {
            RollbackArgo(AppPaths.SysPrefsFile, AppPaths.BackupDir);
        }

        public static void RollbackArgo(string sysPrefsFile, string backupDir)
        {
            if (string.IsNullOrEmpty(sysPrefsFile) || !File.Exists(sysPrefsFile)) return;
            string text = File.ReadAllText(sysPrefsFile, Encoding.UTF8);
            Dictionary<string, object> map = Js.ParseObject(text);
            if (map == null) throw new InvalidOperationException("sys_preferences.json is not a JSON object");
            BackupSysPrefs(backupDir, text);
            map.Remove("EnableProxyResolver");
            if (map.Count == 0)
            {
                File.Delete(sysPrefsFile);
            }
            else
            {
                WriteTextAtomic(sysPrefsFile, Js.Serialize(map));
            }
        }

        public static string GetUserEnv(string name)
        {
            try
            {
                using (RegistryKey key = Registry.CurrentUser.OpenSubKey(EnvironmentSubKey, false))
                {
                    if (key == null) return "";
                    object v = key.GetValue(name, "", RegistryValueOptions.DoNotExpandEnvironmentNames);
                    return v == null ? "" : Convert.ToString(v);
                }
            }
            catch
            {
                return "";
            }
        }

        public static bool BroadcastEnvironmentChange()
        {
            try
            {
                IntPtr result;
                IntPtr res = SendMessageTimeout(new IntPtr(0xffff), 0x001A, IntPtr.Zero, "Environment", 2, 1500, out result);
                return res != IntPtr.Zero;
            }
            catch (Exception ex)
            {
                Log.Write("Broadcast environment change failed: " + ex.Message);
                return false;
            }
        }

        public static void ApplyEnv(string host, int port)
        {
            string url = ProxyCore.ProxyUrl(host, port);
            using (RegistryKey key = Registry.CurrentUser.CreateSubKey(EnvironmentSubKey))
            {
                if (key == null) throw new InvalidOperationException("Failed to open HKCU\\Environment");
                key.SetValue("HTTP_PROXY", url, RegistryValueKind.String);
                key.SetValue("HTTPS_PROXY", url, RegistryValueKind.String);
                key.SetValue("NO_PROXY", ProxyCore.NoProxyDefault, RegistryValueKind.String);
            }
            BroadcastEnvironmentChange();
        }

        public static bool RemoveEnv()
        {
            bool removedAny = false;
            string[] names = new string[] { "HTTP_PROXY", "HTTPS_PROXY", "NO_PROXY" };
            using (RegistryKey key = Registry.CurrentUser.OpenSubKey(EnvironmentSubKey, true))
            {
                if (key != null)
                {
                    for (int i = 0; i < names.Length; i++)
                    {
                        object existing = key.GetValue(names[i], null, RegistryValueOptions.DoNotExpandEnvironmentNames);
                        if (existing != null)
                        {
                            key.DeleteValue(names[i], false);
                            removedAny = true;
                        }
                    }
                }
            }
            if (removedAny)
            {
                BroadcastEnvironmentChange();
            }
            return removedAny;
        }

        public static bool IsGlobalProxyEnvClean(string httpEnv, string httpsEnv)
        {
            return string.IsNullOrWhiteSpace(httpEnv) && string.IsNullOrWhiteSpace(httpsEnv);
        }

        public static LaunchState ReadLaunchState()
        {
            return ReadLaunchState(AppPaths.LaunchStateFile);
        }

        public static LaunchState ReadLaunchState(string filePath)
        {
            try
            {
                if (string.IsNullOrEmpty(filePath) || !File.Exists(filePath)) return null;
                string text = File.ReadAllText(filePath, Encoding.UTF8);
                return Js.Deserialize<LaunchState>(text);
            }
            catch
            {
                return null;
            }
        }

        public static void SaveLaunchState(LaunchState state)
        {
            SaveLaunchState(state, AppPaths.LaunchStateFile);
        }

        public static void SaveLaunchState(LaunchState state, string filePath)
        {
            if (state == null || string.IsNullOrEmpty(filePath)) return;
            try
            {
                WriteTextAtomic(filePath, Js.Serialize(state));
            }
            catch (Exception ex)
            {
                Log.Write("SaveLaunchState failed: " + ex.Message);
            }
        }

        public static void ClearLaunchState()
        {
            ClearLaunchState(AppPaths.LaunchStateFile);
        }

        public static void ClearLaunchState(string filePath)
        {
            try
            {
                if (!string.IsNullOrEmpty(filePath) && File.Exists(filePath))
                {
                    File.Delete(filePath);
                }
            }
            catch (Exception ex)
            {
                Log.Write("ClearLaunchState failed: " + ex.Message);
            }
        }

        public static bool NoProxyHasLoopback(string noProxy)
        {
            if (string.IsNullOrEmpty(noProxy)) return false;
            HashSet<string> tokens = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
            string[] parts = noProxy.Split(new char[] { ',', ';' }, StringSplitOptions.RemoveEmptyEntries);
            for (int i = 0; i < parts.Length; i++)
            {
                string t = parts[i].Trim();
                if (t.Length > 0) tokens.Add(t);
            }
            return tokens.Contains("localhost") && tokens.Contains("127.0.0.1") && tokens.Contains("::1");
        }

        public static bool EnvMatchesValues(string host, int port, string httpEnv, string httpsEnv, string noProxyEnv)
        {
            string expected = ProxyCore.ProxyUrl(host, port);
            bool proxies = string.Equals(httpEnv, expected, StringComparison.OrdinalIgnoreCase)
                        && string.Equals(httpsEnv, expected, StringComparison.OrdinalIgnoreCase);
            return proxies && NoProxyHasLoopback(noProxyEnv);
        }

        public static bool EnvMatches(string host, int port)
        {
            return EnvMatchesValues(host, port, GetUserEnv("HTTP_PROXY"), GetUserEnv("HTTPS_PROXY"), GetUserEnv("NO_PROXY"));
        }
    }
}
