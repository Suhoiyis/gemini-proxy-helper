using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

namespace GeminiProxyHelper
{
    public static class ConfigOps
    {
        [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
        private static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, IntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out IntPtr lpdwResult);

        public static ArgoState ReadArgoState()
        {
            ArgoState st = new ArgoState();
            try
            {
                if (!File.Exists(AppPaths.SysPrefsFile)) return st;
                st.Exists = true;
                string text = File.ReadAllText(AppPaths.SysPrefsFile, Encoding.UTF8);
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

        private static void BackupSysPrefs(string content)
        {
            try
            {
                Directory.CreateDirectory(AppPaths.BackupDir);
                string name = "sys_preferences." + DateTime.Now.ToString("yyyyMMdd-HHmmssfff") + ".json";
                File.WriteAllText(Path.Combine(AppPaths.BackupDir, name), content, new UTF8Encoding(false));
            }
            catch (Exception ex)
            {
                Log.Write("Backup sys_preferences failed: " + ex.Message);
            }
        }

        private static void WriteTextAtomic(string path, string text)
        {
            string dir = Path.GetDirectoryName(path);
            if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
            string tmp = path + ".tmp-" + System.Diagnostics.Process.GetCurrentProcess().Id.ToString();
            File.WriteAllText(tmp, text, new UTF8Encoding(false));
            try
            {
                if (File.Exists(path)) File.Replace(tmp, path, null);
                else File.Move(tmp, path);
            }
            catch
            {
                File.Copy(tmp, path, true);
                try { File.Delete(tmp); } catch { }
            }
        }

        public static void ApplyArgo()
        {
            Directory.CreateDirectory(AppPaths.GeminiConfigDir);
            Dictionary<string, object> map;
            if (File.Exists(AppPaths.SysPrefsFile))
            {
                string text = File.ReadAllText(AppPaths.SysPrefsFile, Encoding.UTF8);
                map = Js.ParseObject(text);
                if (map == null) throw new InvalidOperationException("sys_preferences.json is not a JSON object");
                BackupSysPrefs(text);
            }
            else
            {
                map = new Dictionary<string, object>();
            }
            map["EnableProxyResolver"] = true;
            WriteTextAtomic(AppPaths.SysPrefsFile, Js.Serialize(map));
        }

        public static void RollbackArgo()
        {
            if (!File.Exists(AppPaths.SysPrefsFile)) return;
            string text = File.ReadAllText(AppPaths.SysPrefsFile, Encoding.UTF8);
            Dictionary<string, object> map = Js.ParseObject(text);
            if (map == null) throw new InvalidOperationException("sys_preferences.json is not a JSON object");
            BackupSysPrefs(text);
            map.Remove("EnableProxyResolver");
            if (map.Count == 0)
            {
                File.Delete(AppPaths.SysPrefsFile);
            }
            else
            {
                WriteTextAtomic(AppPaths.SysPrefsFile, Js.Serialize(map));
            }
        }

        public static string GetUserEnv(string name)
        {
            try
            {
                string v = Environment.GetEnvironmentVariable(name, EnvironmentVariableTarget.User);
                return v ?? "";
            }
            catch
            {
                return "";
            }
        }

        public static void SetUserEnv(string name, string value)
        {
            Environment.SetEnvironmentVariable(name, value, EnvironmentVariableTarget.User);
        }

        public static void DeleteUserEnv(string name)
        {
            Environment.SetEnvironmentVariable(name, null, EnvironmentVariableTarget.User);
        }

        public static bool BroadcastEnvironmentChange()
        {
            try
            {
                IntPtr result;
                IntPtr res = SendMessageTimeout(new IntPtr(0xffff), 0x001A, IntPtr.Zero, "Environment", 2, 5000, out result);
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
            SetUserEnv("HTTP_PROXY", url);
            SetUserEnv("HTTPS_PROXY", url);
            SetUserEnv("NO_PROXY", ProxyCore.NoProxyDefault);
            BroadcastEnvironmentChange();
        }

        public static void RemoveEnv()
        {
            DeleteUserEnv("HTTP_PROXY");
            DeleteUserEnv("HTTPS_PROXY");
            DeleteUserEnv("NO_PROXY");
            BroadcastEnvironmentChange();
        }

        public static bool EnvMatches(string host, int port)
        {
            string expected = ProxyCore.ProxyUrl(host, port);
            string http = GetUserEnv("HTTP_PROXY");
            string https = GetUserEnv("HTTPS_PROXY");
            string no = GetUserEnv("NO_PROXY");
            bool proxies = string.Equals(http, expected, StringComparison.OrdinalIgnoreCase)
                        && string.Equals(https, expected, StringComparison.OrdinalIgnoreCase);
            bool noOk = no.IndexOf("localhost", StringComparison.OrdinalIgnoreCase) >= 0
                     && no.IndexOf("127.0.0.1", StringComparison.Ordinal) >= 0;
            return proxies && noOk;
        }
    }
}
