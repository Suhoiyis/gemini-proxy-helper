using System;
using System.Threading;
using System.Windows.Forms;

namespace GeminiProxyHelper
{
    public static class Program
    {
        [STAThread]
        public static int Main(string[] args)
        {
            if (args != null && args.Length > 0)
                return Cli.Run(args);

            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.CatchException);
            Application.ThreadException += OnThreadException;
            AppDomain.CurrentDomain.UnhandledException += OnUnhandledException;

            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            Application.Run(new MainForm());
            return 0;
        }

        private static void OnThreadException(object sender, ThreadExceptionEventArgs e)
        {
            Log.Write("Unhandled UI exception: " + e.Exception);
            MessageBox.Show(e.Exception.Message, L.T("Title"), MessageBoxButtons.OK, MessageBoxIcon.Error);
        }

        private static void OnUnhandledException(object sender, UnhandledExceptionEventArgs e)
        {
            Exception ex = e.ExceptionObject as Exception;
            Log.Write("Unhandled domain exception: " + (ex == null ? Convert.ToString(e.ExceptionObject) : ex.ToString()));
        }
    }
}
