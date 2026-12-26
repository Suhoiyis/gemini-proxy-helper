using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;

namespace GeminiProxyHelper
{
    public struct TcpConnectionInfo
    {
        public int Pid;
        public IPAddress RemoteAddress;
        public int RemotePort;
        public uint State;

        public TcpConnectionInfo(int pid, IPAddress remoteAddress, int remotePort, uint state)
        {
            Pid = pid;
            RemoteAddress = remoteAddress;
            RemotePort = remotePort;
            State = state;
        }
    }

    public struct UdpEndpointInfo
    {
        public int Pid;
        public IPAddress LocalAddress;
        public int LocalPort;

        public UdpEndpointInfo(int pid, IPAddress localAddress, int localPort)
        {
            Pid = pid;
            LocalAddress = localAddress;
            LocalPort = localPort;
        }
    }

    public static class GeminiProbeRunner
    {
        public const uint TcpStateSynSent = 3;
        public const uint TcpStateEstablished = 5;

        public static readonly string[] ProcessNames = new string[]
        {
            "Gemini", "GeminiConnector", "GeminiAppLauncher", "GeminiCrashpadHandler"
        };

        private static readonly HashSet<string> GeminiNames = new HashSet<string>(ProcessNames, StringComparer.OrdinalIgnoreCase);

        private const int AF_INET = 2;
        private const int AF_INET6 = 23;
        private const int TCP_TABLE_OWNER_PID_ALL = 5;
        private const int UDP_TABLE_OWNER_PID = 1;
        private const uint ERROR_INSUFFICIENT_BUFFER = 122;
        private const uint ERROR_NOT_SUPPORTED = 50;

        [DllImport("iphlpapi.dll", SetLastError = true)]
        private static extern uint GetExtendedTcpTable(
            IntPtr pTcpTable,
            ref int pdwSize,
            bool bOrder,
            int ulAf,
            int tableClass,
            uint reserved);

        [DllImport("iphlpapi.dll", SetLastError = true)]
        private static extern uint GetExtendedUdpTable(
            IntPtr pUdpTable,
            ref int pdwSize,
            bool bOrder,
            int ulAf,
            int tableClass,
            uint reserved);

        [StructLayout(LayoutKind.Sequential)]
        private struct MIB_TCPROW_OWNER_PID
        {
            public uint state;
            public uint localAddr;
            public uint localPort;
            public uint remoteAddr;
            public uint remotePort;
            public uint owningPid;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct MIB_TCP6ROW_OWNER_PID
        {
            [MarshalAs(UnmanagedType.ByValArray, SizeConst = 16)]
            public byte[] localAddr;
            public uint localScopeId;
            public uint localPort;
            [MarshalAs(UnmanagedType.ByValArray, SizeConst = 16)]
            public byte[] remoteAddr;
            public uint remoteScopeId;
            public uint remotePort;
            public uint state;
            public uint owningPid;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct MIB_UDPROW_OWNER_PID
        {
            public uint localAddr;
            public uint localPort;
            public uint owningPid;
        }

        [StructLayout(LayoutKind.Sequential)]
        private struct MIB_UDP6ROW_OWNER_PID
        {
            [MarshalAs(UnmanagedType.ByValArray, SizeConst = 16)]
            public byte[] localAddr;
            public uint localScopeId;
            public uint localPort;
            public uint owningPid;
        }

        private static int NetworkToHostPort(uint rawPort)
        {
            return ((int)(rawPort & 0xFF) << 8) | (int)((rawPort >> 8) & 0xFF);
        }

        private static IPAddress NormalizeAddress(IPAddress addr)
        {
            if (addr == null) return null;
            if (addr.IsIPv4MappedToIPv6) return addr.MapToIPv4();
            return addr;
        }

        private static bool TryQueryTable(int af, List<TcpConnectionInfo> results, out uint errorCode)
        {
            errorCode = 0;
            int buffSize = 0;
            uint ret = GetExtendedTcpTable(IntPtr.Zero, ref buffSize, false, af, TCP_TABLE_OWNER_PID_ALL, 0);
            if (ret != 0 && ret != ERROR_INSUFFICIENT_BUFFER)
            {
                errorCode = ret;
                return false;
            }
            if (buffSize <= 0)
            {
                return true;
            }

            for (int attempt = 0; attempt < 3; attempt++)
            {
                int allocSize = buffSize + 1024;
                IntPtr buffer = Marshal.AllocHGlobal(allocSize);
                try
                {
                    buffSize = allocSize;
                    ret = GetExtendedTcpTable(buffer, ref buffSize, false, af, TCP_TABLE_OWNER_PID_ALL, 0);
                    if (ret == ERROR_INSUFFICIENT_BUFFER)
                    {
                        continue;
                    }
                    if (ret != 0)
                    {
                        errorCode = ret;
                        return false;
                    }

                    int numEntries = Marshal.ReadInt32(buffer);
                    IntPtr rowPtr = IntPtr.Add(buffer, sizeof(int));
                    if (af == AF_INET)
                    {
                        int rowSize = Marshal.SizeOf(typeof(MIB_TCPROW_OWNER_PID));
                        for (int i = 0; i < numEntries; i++)
                        {
                            MIB_TCPROW_OWNER_PID row = (MIB_TCPROW_OWNER_PID)Marshal.PtrToStructure(rowPtr, typeof(MIB_TCPROW_OWNER_PID));
                            IPAddress addr = new IPAddress(BitConverter.GetBytes(row.remoteAddr));
                            results.Add(new TcpConnectionInfo(
                                unchecked((int)row.owningPid),
                                addr,
                                NetworkToHostPort(row.remotePort),
                                row.state));
                            rowPtr = IntPtr.Add(rowPtr, rowSize);
                        }
                    }
                    else
                    {
                        int rowSize = Marshal.SizeOf(typeof(MIB_TCP6ROW_OWNER_PID));
                        for (int i = 0; i < numEntries; i++)
                        {
                            MIB_TCP6ROW_OWNER_PID row = (MIB_TCP6ROW_OWNER_PID)Marshal.PtrToStructure(rowPtr, typeof(MIB_TCP6ROW_OWNER_PID));
                            IPAddress addr = NormalizeAddress(new IPAddress(row.remoteAddr));
                            results.Add(new TcpConnectionInfo(
                                unchecked((int)row.owningPid),
                                addr,
                                NetworkToHostPort(row.remotePort),
                                row.state));
                            rowPtr = IntPtr.Add(rowPtr, rowSize);
                        }
                    }
                    return true;
                }
                finally
                {
                    Marshal.FreeHGlobal(buffer);
                }
            }

            errorCode = ERROR_INSUFFICIENT_BUFFER;
            return false;
        }

        public static bool TryQueryTcpConnections(out List<TcpConnectionInfo> connections)
        {
            connections = new List<TcpConnectionInfo>();
            try
            {
                uint err4;
                if (!TryQueryTable(AF_INET, connections, out err4))
                {
                    Log.Write("GetExtendedTcpTable(AF_INET) failed: " + err4);
                    return false;
                }

                uint err6;
                if (!TryQueryTable(AF_INET6, connections, out err6))
                {
                    if (err6 != ERROR_NOT_SUPPORTED)
                    {
                        Log.Write("GetExtendedTcpTable(AF_INET6) failed: " + err6);
                        return false;
                    }
                }

                return true;
            }
            catch (Exception ex)
            {
                Log.Write("TryQueryTcpConnections failed: " + ex.Message);
                return false;
            }
        }

        private static bool TryQueryUdpTable(int af, List<UdpEndpointInfo> results, out uint errorCode)
        {
            errorCode = 0;
            int buffSize = 0;
            uint ret = GetExtendedUdpTable(IntPtr.Zero, ref buffSize, false, af, UDP_TABLE_OWNER_PID, 0);
            if (ret != 0 && ret != ERROR_INSUFFICIENT_BUFFER)
            {
                errorCode = ret;
                return false;
            }
            if (buffSize <= 0)
            {
                return true;
            }

            for (int attempt = 0; attempt < 3; attempt++)
            {
                int allocSize = buffSize + 1024;
                IntPtr buffer = Marshal.AllocHGlobal(allocSize);
                try
                {
                    buffSize = allocSize;
                    ret = GetExtendedUdpTable(buffer, ref buffSize, false, af, UDP_TABLE_OWNER_PID, 0);
                    if (ret == ERROR_INSUFFICIENT_BUFFER)
                    {
                        continue;
                    }
                    if (ret != 0)
                    {
                        errorCode = ret;
                        return false;
                    }

                    int numEntries = Marshal.ReadInt32(buffer);
                    IntPtr rowPtr = IntPtr.Add(buffer, sizeof(int));
                    if (af == AF_INET)
                    {
                        int rowSize = Marshal.SizeOf(typeof(MIB_UDPROW_OWNER_PID));
                        for (int i = 0; i < numEntries; i++)
                        {
                            MIB_UDPROW_OWNER_PID row = (MIB_UDPROW_OWNER_PID)Marshal.PtrToStructure(rowPtr, typeof(MIB_UDPROW_OWNER_PID));
                            IPAddress addr = new IPAddress(BitConverter.GetBytes(row.localAddr));
                            results.Add(new UdpEndpointInfo(
                                unchecked((int)row.owningPid),
                                addr,
                                NetworkToHostPort(row.localPort)));
                            rowPtr = IntPtr.Add(rowPtr, rowSize);
                        }
                    }
                    else
                    {
                        int rowSize = Marshal.SizeOf(typeof(MIB_UDP6ROW_OWNER_PID));
                        for (int i = 0; i < numEntries; i++)
                        {
                            MIB_UDP6ROW_OWNER_PID row = (MIB_UDP6ROW_OWNER_PID)Marshal.PtrToStructure(rowPtr, typeof(MIB_UDP6ROW_OWNER_PID));
                            IPAddress addr = NormalizeAddress(new IPAddress(row.localAddr));
                            results.Add(new UdpEndpointInfo(
                                unchecked((int)row.owningPid),
                                addr,
                                NetworkToHostPort(row.localPort)));
                            rowPtr = IntPtr.Add(rowPtr, rowSize);
                        }
                    }
                    return true;
                }
                finally
                {
                    Marshal.FreeHGlobal(buffer);
                }
            }

            errorCode = ERROR_INSUFFICIENT_BUFFER;
            return false;
        }

        public static bool TryQueryUdpEndpoints(out List<UdpEndpointInfo> endpoints)
        {
            endpoints = new List<UdpEndpointInfo>();
            try
            {
                uint err4;
                if (!TryQueryUdpTable(AF_INET, endpoints, out err4))
                {
                    Log.Write("GetExtendedUdpTable(AF_INET) failed: " + err4);
                    return false;
                }

                uint err6;
                if (!TryQueryUdpTable(AF_INET6, endpoints, out err6))
                {
                    if (err6 != ERROR_NOT_SUPPORTED)
                    {
                        Log.Write("GetExtendedUdpTable(AF_INET6) failed: " + err6);
                        return false;
                    }
                }

                return true;
            }
            catch (Exception ex)
            {
                Log.Write("TryQueryUdpEndpoints failed: " + ex.Message);
                return false;
            }
        }

        public static void AnalyzeUdpEndpoints(
            IEnumerable<UdpEndpointInfo> endpoints,
            HashSet<int> geminiPids,
            GeminiProbe probe)
        {
            if (endpoints == null || geminiPids == null || probe == null) return;
            foreach (UdpEndpointInfo e in endpoints)
            {
                if (!geminiPids.Contains(e.Pid)) continue;
                if (e.LocalPort <= 0) continue;
                IPAddress addr = NormalizeAddress(e.LocalAddress);
                if (addr == null) continue;
                if (!IPAddress.IsLoopback(addr))
                {
                    probe.NonLoopbackUdpCount++;
                }
            }
        }

        public static HashSet<IPAddress> ResolveTargetAddresses(string targetHost, out bool targetIsLoopback)
        {
            HashSet<IPAddress> result = new HashSet<IPAddress>();
            targetIsLoopback = false;
            string h = string.IsNullOrWhiteSpace(targetHost) ? "" : targetHost.Trim();
            if (h.StartsWith("[") && h.EndsWith("]") && h.Length >= 2)
                h = h.Substring(1, h.Length - 2);
            h = h.Trim();

            if (h.Length == 0 ||
                string.Equals(h, "localhost", StringComparison.OrdinalIgnoreCase) ||
                h == "0.0.0.0" ||
                h == "::" ||
                h == "127.0.0.1" ||
                h == "::1")
            {
                targetIsLoopback = true;
                result.Add(IPAddress.Loopback);
                result.Add(IPAddress.IPv6Loopback);
                return result;
            }

            IPAddress ip;
            if (IPAddress.TryParse(h, out ip))
            {
                ip = NormalizeAddress(ip);
                if (IPAddress.IsLoopback(ip))
                {
                    targetIsLoopback = true;
                    result.Add(IPAddress.Loopback);
                    result.Add(IPAddress.IPv6Loopback);
                }
                result.Add(ip);
            }
            return result;
        }

        public static bool IsNonPublicAddress(IPAddress addr)
        {
            if (addr == null) return true;
            addr = NormalizeAddress(addr);
            if (IPAddress.IsLoopback(addr)) return true;

            if (addr.AddressFamily == AddressFamily.InterNetwork)
            {
                byte[] b = addr.GetAddressBytes();
                if (b[0] == 0) return true;                                  // 0.0.0.0/8
                if (b[0] == 10) return true;                                 // 10.0.0.0/8
                if (b[0] == 172 && b[1] >= 16 && b[1] <= 31) return true;    // 172.16.0.0/12
                if (b[0] == 192 && b[1] == 168) return true;                 // 192.168.0.0/16
                if (b[0] == 169 && b[1] == 254) return true;                 // 169.254.0.0/16
                return false;
            }

            if (addr.AddressFamily == AddressFamily.InterNetworkV6)
            {
                if (IPAddress.IPv6Any.Equals(addr)) return true;
                if (addr.IsIPv6LinkLocal || addr.IsIPv6SiteLocal) return true;
                byte[] b = addr.GetAddressBytes();
                if ((b[0] & 0xFE) == 0xFC) return true;                      // fc00::/7 (ULA)
                return false;
            }

            return false;
        }

        public static void AnalyzeConnections(
            IEnumerable<TcpConnectionInfo> connections,
            HashSet<int> geminiPids,
            HashSet<int> connectorPids,
            string targetHost,
            int targetPort,
            GeminiProbe probe)
        {
            if (connections == null || geminiPids == null || probe == null) return;
            bool targetIsLoopback;
            HashSet<IPAddress> targetAddresses = ResolveTargetAddresses(targetHost, out targetIsLoopback);

            foreach (TcpConnectionInfo c in connections)
            {
                if (!geminiPids.Contains(c.Pid)) continue;
                if (c.State != TcpStateEstablished && c.State != TcpStateSynSent) continue;
                IPAddress addr = NormalizeAddress(c.RemoteAddress);
                if (addr == null) continue;
                if (IPAddress.Any.Equals(addr) || IPAddress.IPv6Any.Equals(addr)) continue;

                bool isTargetProxy = (c.RemotePort == targetPort) &&
                    (targetAddresses.Contains(addr) || (targetIsLoopback && IPAddress.IsLoopback(addr)));

                if (connectorPids != null && connectorPids.Contains(c.Pid) && c.State == TcpStateEstablished && isTargetProxy)
                {
                    probe.ConnectorEstablished++;
                }
                else if (!isTargetProxy && !IsNonPublicAddress(addr))
                {
                    probe.PublicEstablished++;
                }
            }
        }

        public static void MatchLaunchState(
            LaunchState state,
            int livePid,
            long liveStartTimeUtcTicks,
            string targetHost,
            int targetPort,
            GeminiProbe probe)
        {
            if (state == null || probe == null || !state.Injected || state.Pid <= 0 || state.Pid != livePid)
                return;
            long diff = Math.Abs(liveStartTimeUtcTicks - state.StartTimeUtcTicks);
            if (diff > TimeSpan.TicksPerSecond * 2)
                return;
            probe.LaunchedProxyUrl = state.ProxyUrl ?? "";
            probe.LaunchedWithProxy = string.Equals(
                probe.LaunchedProxyUrl,
                ProxyCore.ProxyUrl(targetHost, targetPort),
                StringComparison.OrdinalIgnoreCase);
        }

        public static GeminiProbe Run(string targetHost, int targetPort)
        {
            GeminiProbe probe = new GeminiProbe();
            HashSet<int> geminiPids = new HashSet<int>();
            HashSet<int> connectorPids = new HashSet<int>();
            int selfPid = Process.GetCurrentProcess().Id;
            LaunchState launchState = ConfigOps.ReadLaunchState();

            Process[] all = Process.GetProcesses();
            foreach (Process p in all)
            {
                try
                {
                    if (p.Id == selfPid) continue;
                    string name = p.ProcessName;
                    if (!GeminiNames.Contains(name)) continue;
                    geminiPids.Add(p.Id);
                    if (string.Equals(name, "GeminiConnector", StringComparison.OrdinalIgnoreCase))
                        connectorPids.Add(p.Id);
                    if (launchState != null && launchState.Injected && p.Id == launchState.Pid)
                    {
                        try
                        {
                            long startTicks = p.StartTime.ToUniversalTime().Ticks;
                            MatchLaunchState(launchState, p.Id, startTicks, targetHost, targetPort, probe);
                        }
                        catch { }
                    }
                }
                catch { }
                finally { p.Dispose(); }
            }

            probe.Running = geminiPids.Count > 0;
            probe.ProcessCount = geminiPids.Count;
            probe.ConnectorCount = connectorPids.Count;
            if (!probe.Running) return probe;

            List<TcpConnectionInfo> connections;
            if (TryQueryTcpConnections(out connections))
            {
                AnalyzeConnections(connections, geminiPids, connectorPids, targetHost, targetPort, probe);
                probe.NetstatOk = true;
            }
            else
            {
                probe.NetstatOk = false;
            }

            List<UdpEndpointInfo> udpEndpoints;
            if (TryQueryUdpEndpoints(out udpEndpoints))
            {
                AnalyzeUdpEndpoints(udpEndpoints, geminiPids, probe);
                probe.UdpTableOk = true;
            }
            else
            {
                probe.UdpTableOk = false;
            }
            return probe;
        }
    }
}
