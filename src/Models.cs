using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using System.Web.Script.Serialization;

namespace GeminiProxyHelper
{
    public static class AppPaths
    {
        public static readonly string LocalAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        public static readonly string RoamingAppData = Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData);

        public static readonly string DataDir = Path.Combine(LocalAppData, "GeminiProxyHelper");
        public static readonly string SettingsFile = Path.Combine(DataDir, "settings.json");
        public static readonly string LaunchStateFile = Path.Combine(DataDir, "launch.json");
        public static readonly string BackupDir = Path.Combine(DataDir, "backups");
        public static readonly string LogFile = Path.Combine(DataDir, "helper.log");

        public static readonly string GeminiRoot = Path.Combine(LocalAppData, "Google", "Gemini");
        public static readonly string GeminiConfigDir = Path.Combine(GeminiRoot, "Config");
        public static readonly string SysPrefsFile = Path.Combine(GeminiConfigDir, "sys_preferences.json");

        public static readonly string ClashDir = Path.Combine(RoamingAppData, "io.github.clash-verge-rev.clash-verge-rev");
    }

    public static class Log
    {
        private static readonly object Sync = new object();

        public static void Write(string message)
        {
            try
            {
                lock (Sync)
                {
                    Directory.CreateDirectory(AppPaths.DataDir);
                    string line = DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss") + "  " + message + Environment.NewLine;
                    File.AppendAllText(AppPaths.LogFile, line, new UTF8Encoding(false));
                }
            }
            catch
            {
                // Logging must never break the tool.
            }
        }
    }

    public static class Js
    {
        public static Dictionary<string, object> ParseObject(string json)
        {
            return new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(json);
        }

        public static string Serialize(object value)
        {
            return new JavaScriptSerializer().Serialize(value);
        }

        public static T Deserialize<T>(string json)
        {
            return new JavaScriptSerializer().Deserialize<T>(json);
        }
    }

    public class Settings
    {
        public static readonly int[] AutoRefreshOptions = new int[] { 0, 15, 30, 60 };

        public string Host = "127.0.0.1";
        public int Port = 7897;
        public string Language = "auto";
        public int AutoRefreshSeconds = 30;

        [ScriptIgnore]
        public bool LoadedFromFile;

        public static int NormalizeAutoRefreshSeconds(int seconds)
        {
            for (int i = 0; i < AutoRefreshOptions.Length; i++)
            {
                if (AutoRefreshOptions[i] == seconds) return seconds;
            }
            return 30;
        }

        public static Settings Load()
        {
            return Load(AppPaths.SettingsFile);
        }

        public static Settings Load(string filePath)
        {
            Settings s = new Settings();
            try
            {
                if (!string.IsNullOrEmpty(filePath) && File.Exists(filePath))
                {
                    string text = File.ReadAllText(filePath, Encoding.UTF8);
                    Settings loaded = Js.Deserialize<Settings>(text);
                    if (loaded != null)
                    {
                        if (!string.IsNullOrWhiteSpace(loaded.Host)) s.Host = loaded.Host.Trim();
                        if (loaded.Port >= 1 && loaded.Port <= 65535)
                        {
                            s.Port = loaded.Port;
                            s.LoadedFromFile = true;
                        }
                        if (!string.IsNullOrWhiteSpace(loaded.Language)) s.Language = loaded.Language.Trim();
                        s.AutoRefreshSeconds = NormalizeAutoRefreshSeconds(loaded.AutoRefreshSeconds);
                    }
                }
            }
            catch (Exception ex)
            {
                Log.Write("Settings.Load failed: " + ex.Message);
            }
            return s;
        }

        public void Save()
        {
            Save(AppPaths.SettingsFile);
        }

        public void Save(string filePath)
        {
            try
            {
                string dir = Path.GetDirectoryName(filePath);
                if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
                File.WriteAllText(filePath, Js.Serialize(this), new UTF8Encoding(false));
                LoadedFromFile = true;
            }
            catch (Exception ex)
            {
                Log.Write("Settings.Save failed: " + ex.Message);
            }
        }
    }

    public class LaunchState
    {
        public int Pid;
        public long StartTimeUtcTicks;
        public string ProxyUrl = "";
        public bool Injected;
    }

    public class PortDetection
    {
        public string Host = "127.0.0.1";
        public int Port = 7897;
        public string Source = "default"; // system | clash | saved | default | manual
    }

    public class SystemProxyInfo
    {
        public bool Enabled;
        public string Raw = "";
        public bool HasEndpoint;
        public string Host = "";
        public int Port;
    }

    public class ArgoState
    {
        public bool Exists;
        public bool Valid;
        public bool Enabled;
    }

    public enum CheckLevel
    {
        Ok,
        Warn,
        Fail,
        Info
    }

    public class CheckItem
    {
        public string Name = "";
        public string Detail = "";
        public CheckLevel Level;
    }

    public class GeminiProbe
    {
        public bool Running;
        public int ProcessCount;
        public int ConnectorCount;
        public int ConnectorEstablished;
        public int PublicEstablished;
        public bool NetstatOk;
        public int NonLoopbackUdpCount;
        public bool UdpTableOk;
        public bool LaunchedWithProxy;
        public string LaunchedProxyUrl = "";
    }

    public class StatusReport
    {
        public SystemProxyInfo SysProxy = new SystemProxyInfo();
        public bool Listening;
        public string TunState = "unknown"; // on | off | unknown
        public ArgoState Argo = new ArgoState();
        public bool EnvOk;
        public bool GlobalEnvClean;
        public string HttpEnv = "";
        public string HttpsEnv = "";
        public string NoProxyEnv = "";
        public GeminiProbe Gemini = new GeminiProbe();
        public List<CheckItem> Items = new List<CheckItem>();
        public bool Ready;
        public bool TunOn;
        public bool UdpWarning;
        public int NotReadyCount;
        public string TargetHost = "127.0.0.1";
        public int TargetPort = 7897;
        public string TargetUrl = "http://127.0.0.1:7897";
    }

    public class OpResult
    {
        public bool Ok;
        public string Message = "";

        public static OpResult Good(string message)
        {
            OpResult r = new OpResult();
            r.Ok = true;
            r.Message = message;
            return r;
        }

        public static OpResult Fail(string message)
        {
            OpResult r = new OpResult();
            r.Ok = false;
            r.Message = message;
            return r;
        }
    }
}
