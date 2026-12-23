using System;
using System.Drawing;
using System.Globalization;
using System.Windows.Forms;

namespace GeminiProxyHelper
{
    public class MainForm : Form
    {
        private readonly Settings _settings;
        private string _host = "127.0.0.1";
        private string _source = "default";
        private bool _suppressPortChange;
        private bool _suppressLangChange;

        private Label _lblTitle;
        private Label _lblSubtitle;
        private Label _banner;
        private Label _secStatus;
        private TableLayoutPanel _grid;
        private Label _lblPort;
        private TextBox _txtPort;
        private Label _lblSource;
        private Button _btnDetect;
        private Button _btnApply;
        private Button _btnRollback;
        private Button _btnRefresh;
        private Button _btnRestart;
        private Label _lblLog;
        private TextBox _txtLog;
        private Label _lblFooter;
        private Label _lblLang;
        private ComboBox _cboLang;

        public MainForm()
        {
            _settings = Settings.Load();
            L.Zh = Cli.ResolveZh(_settings.Language);
            InitializeUi();
            ApplyLanguage();
            LoadDetected(false);
            RefreshStatus(false);
        }

        private void InitializeUi()
        {
            Text = L.T("Title");
            Font = new Font("Microsoft YaHei UI", 9F);
            BackColor = Color.White;
            ClientSize = new Size(780, 660);
            MinimumSize = new Size(700, 580);
            StartPosition = FormStartPosition.CenterScreen;

            TableLayoutPanel root = new TableLayoutPanel();
            root.Dock = DockStyle.Fill;
            root.ColumnCount = 1;
            root.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));
            root.Padding = new Padding(18, 14, 18, 10);
            root.RowCount = 9;
            for (int i = 0; i < 7; i++) root.RowStyles.Add(new RowStyle(SizeType.AutoSize));
            root.RowStyles.Add(new RowStyle(SizeType.Percent, 100F));
            root.RowStyles.Add(new RowStyle(SizeType.AutoSize));

            root.Controls.Add(BuildHeader(), 0, 0);
            root.Controls.Add(BuildBanner(), 0, 1);
            root.Controls.Add(BuildStatusHeader(), 0, 2);
            root.Controls.Add(BuildStatusGrid(), 0, 3);
            root.Controls.Add(BuildPortRow(), 0, 4);
            root.Controls.Add(BuildActionRow(), 0, 5);
            root.Controls.Add(BuildLogLabel(), 0, 6);
            root.Controls.Add(BuildLogBox(), 0, 7);
            root.Controls.Add(BuildFooter(), 0, 8);
            Controls.Add(root);
        }

        private Control BuildHeader()
        {
            Panel p = new Panel();
            p.Dock = DockStyle.Fill;
            p.Height = 62;
            p.Margin = new Padding(0);
            _lblTitle = new Label();
            _lblTitle.AutoSize = true;
            _lblTitle.Font = new Font("Microsoft YaHei UI", 15F, FontStyle.Bold);
            _lblTitle.Location = new Point(0, 0);
            _lblSubtitle = new Label();
            _lblSubtitle.AutoSize = true;
            _lblSubtitle.ForeColor = Color.DimGray;
            _lblSubtitle.Location = new Point(2, 38);
            p.Controls.Add(_lblTitle);
            p.Controls.Add(_lblSubtitle);
            return p;
        }

        private Control BuildBanner()
        {
            _banner = new Label();
            _banner.Dock = DockStyle.Fill;
            _banner.AutoSize = false;
            _banner.Height = 46;
            _banner.TextAlign = ContentAlignment.MiddleLeft;
            _banner.Padding = new Padding(10, 4, 10, 4);
            _banner.Margin = new Padding(0, 8, 0, 6);
            _banner.Font = new Font(Font.FontFamily, 10F, FontStyle.Bold);
            _banner.BackColor = Color.FromArgb(241, 243, 244);
            _banner.ForeColor = Color.FromArgb(60, 64, 67);
            return _banner;
        }

        private Control BuildStatusHeader()
        {
            _secStatus = new Label();
            _secStatus.AutoSize = true;
            _secStatus.Font = new Font(Font.FontFamily, 10F, FontStyle.Bold);
            _secStatus.Margin = new Padding(0, 6, 0, 4);
            return _secStatus;
        }

        private Control BuildStatusGrid()
        {
            _grid = new TableLayoutPanel();
            _grid.Dock = DockStyle.Fill;
            _grid.AutoSize = true;
            _grid.AutoSizeMode = AutoSizeMode.GrowAndShrink;
            _grid.ColumnCount = 3;
            _grid.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 24F));
            _grid.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, 160F));
            _grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));
            _grid.Margin = new Padding(0, 0, 0, 4);
            return _grid;
        }

        private Button MakeButton(string text, int width)
        {
            Button b = new Button();
            b.Text = text;
            b.Width = width;
            b.Height = 30;
            b.Margin = new Padding(0, 0, 8, 6);
            b.UseVisualStyleBackColor = true;
            return b;
        }

        private Control BuildPortRow()
        {
            FlowLayoutPanel row = new FlowLayoutPanel();
            row.Dock = DockStyle.Fill;
            row.AutoSize = true;
            row.WrapContents = true;
            row.Margin = new Padding(0, 10, 0, 4);

            _lblPort = new Label();
            _lblPort.AutoSize = true;
            _lblPort.Margin = new Padding(0, 8, 8, 0);

            _txtPort = new TextBox();
            _txtPort.Width = 72;
            _txtPort.Margin = new Padding(0, 4, 6, 0);
            _txtPort.TextChanged += OnPortTextChanged;

            _btnDetect = MakeButton("", 96);
            _btnDetect.Margin = new Padding(0, 3, 6, 0);
            _btnDetect.Click += OnDetectClick;

            _lblSource = new Label();
            _lblSource.AutoSize = true;
            _lblSource.ForeColor = Color.DimGray;
            _lblSource.Margin = new Padding(6, 9, 0, 0);

            row.Controls.Add(_lblPort);
            row.Controls.Add(_txtPort);
            row.Controls.Add(_btnDetect);
            row.Controls.Add(_lblSource);
            return row;
        }

        private Control BuildActionRow()
        {
            FlowLayoutPanel row = new FlowLayoutPanel();
            row.Dock = DockStyle.Fill;
            row.AutoSize = true;
            row.WrapContents = true;
            row.Margin = new Padding(0, 2, 0, 4);

            _btnApply = MakeButton("", 130);
            _btnApply.Font = new Font(Font, FontStyle.Bold);
            _btnApply.Click += OnApplyClick;

            _btnRollback = MakeButton("", 130);
            _btnRollback.Click += OnRollbackClick;

            _btnRefresh = MakeButton("", 104);
            _btnRefresh.Click += OnRefreshClick;

            _btnRestart = MakeButton("", 136);
            _btnRestart.Click += OnRestartClick;

            row.Controls.Add(_btnApply);
            row.Controls.Add(_btnRollback);
            row.Controls.Add(_btnRefresh);
            row.Controls.Add(_btnRestart);
            return row;
        }

        private Control BuildLogLabel()
        {
            _lblLog = new Label();
            _lblLog.AutoSize = true;
            _lblLog.Font = new Font(Font.FontFamily, 10F, FontStyle.Bold);
            _lblLog.Margin = new Padding(0, 8, 0, 4);
            return _lblLog;
        }

        private Control BuildLogBox()
        {
            _txtLog = new TextBox();
            _txtLog.Multiline = true;
            _txtLog.ReadOnly = true;
            _txtLog.ScrollBars = ScrollBars.Vertical;
            _txtLog.Dock = DockStyle.Fill;
            _txtLog.BackColor = Color.FromArgb(248, 249, 250);
            _txtLog.BorderStyle = BorderStyle.FixedSingle;
            _txtLog.Font = new Font("Microsoft YaHei UI", 9F);
            _txtLog.MinimumSize = new Size(100, 110);
            _txtLog.Margin = new Padding(0, 0, 0, 4);
            return _txtLog;
        }

        private Control BuildFooter()
        {
            TableLayoutPanel f = new TableLayoutPanel();
            f.Dock = DockStyle.Fill;
            f.AutoSize = true;
            f.ColumnCount = 3;
            f.RowCount = 1;
            f.Margin = new Padding(0, 8, 0, 0);
            f.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));
            f.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
            f.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));

            _lblFooter = new Label();
            _lblFooter.AutoSize = false;
            _lblFooter.Dock = DockStyle.Fill;
            _lblFooter.AutoEllipsis = true;
            _lblFooter.Height = 24;
            _lblFooter.TextAlign = ContentAlignment.MiddleLeft;
            _lblFooter.ForeColor = Color.Gray;
            _lblFooter.Margin = new Padding(0, 0, 8, 0);

            _lblLang = new Label();
            _lblLang.AutoSize = true;
            _lblLang.Anchor = AnchorStyles.Left;
            _lblLang.ForeColor = Color.Gray;
            _lblLang.Margin = new Padding(0, 6, 6, 0);

            _cboLang = new ComboBox();
            _cboLang.DropDownStyle = ComboBoxStyle.DropDownList;
            _cboLang.Width = 108;
            _cboLang.Items.Add("中文");
            _cboLang.Items.Add("English");
            _cboLang.Margin = new Padding(0, 2, 0, 0);
            _cboLang.SelectedIndexChanged += OnLanguageChanged;

            f.Controls.Add(_lblFooter, 0, 0);
            f.Controls.Add(_lblLang, 1, 0);
            f.Controls.Add(_cboLang, 2, 0);
            return f;
        }

        private void ApplyLanguage()
        {
            _suppressLangChange = true;
            Text = L.T("Title");
            _lblTitle.Text = Text;
            _lblSubtitle.Text = L.T("Subtitle");
            _secStatus.Text = L.T("SecStatus");
            _lblPort.Text = L.T("PortLabel");
            _btnDetect.Text = L.T("Detect");
            _btnApply.Text = L.T("Apply");
            _btnRollback.Text = L.T("Rollback");
            _btnRefresh.Text = L.T("Refresh");
            _lblLog.Text = L.T("LogLabel");
            _lblFooter.Text = L.T("Footer");
            _lblLang.Text = L.T("LangLabel");
            _cboLang.SelectedIndex = L.Zh ? 0 : 1;
            _suppressLangChange = false;
            UpdateSourceLabel();
            UpdateRestartButton();
        }

        private void LoadDetected(bool log)
        {
            PortDetection det = ProxyCore.DetectPort(_settings);
            _host = string.IsNullOrWhiteSpace(det.Host) ? "127.0.0.1" : det.Host;
            _source = det.Source;
            _suppressPortChange = true;
            _txtPort.Text = det.Port.ToString(CultureInfo.InvariantCulture);
            _suppressPortChange = false;
            UpdateSourceLabel();
            if (log) AppendLog(L.F("LogDetect", det.Port, L.SourceLabel(det.Source)));
        }

        private void UpdateSourceLabel()
        {
            int p;
            string text = _txtPort.Text.Trim();
            string portText = int.TryParse(text, out p) ? p.ToString(CultureInfo.InvariantCulture) : text;
            _lblSource.Text = L.F("SrcFormat", L.SourceLabel(_source), _host, portText);
        }

        private void OnPortTextChanged(object sender, EventArgs e)
        {
            if (_suppressPortChange) return;
            _source = "manual";
            UpdateSourceLabel();
        }

        private void RefreshStatus(bool log)
        {
            int port;
            if (!TryParsePort(out port))
            {
                _banner.Text = L.T("MsgInvalidPort");
                _banner.BackColor = Color.FromArgb(252, 232, 230);
                _banner.ForeColor = Color.FromArgb(197, 34, 31);
                _grid.SuspendLayout();
                _grid.Controls.Clear();
                _grid.RowStyles.Clear();
                _grid.RowCount = 0;
                _grid.ResumeLayout();
                return;
            }

            StatusReport r = StatusCollector.Collect(_host, port);

            if (r.TunOn)
            {
                _banner.Text = L.T("BannerTun");
                _banner.BackColor = Color.FromArgb(254, 247, 224);
                _banner.ForeColor = Color.FromArgb(138, 83, 0);
            }
            else if (r.Ready)
            {
                _banner.Text = L.F("BannerReady", r.TargetUrl);
                _banner.BackColor = Color.FromArgb(230, 244, 234);
                _banner.ForeColor = Color.FromArgb(19, 115, 51);
            }
            else
            {
                _banner.Text = L.F("BannerNotReady", r.NotReadyCount);
                _banner.BackColor = Color.FromArgb(252, 232, 230);
                _banner.ForeColor = Color.FromArgb(197, 34, 31);
            }

            _grid.SuspendLayout();
            _grid.Controls.Clear();
            _grid.RowStyles.Clear();
            _grid.RowCount = r.Items.Count;
            for (int i = 0; i < r.Items.Count; i++)
            {
                _grid.RowStyles.Add(new RowStyle(SizeType.AutoSize));
                CheckItem item = r.Items[i];

                Label dot = new Label();
                dot.Text = "●";
                dot.AutoSize = true;
                dot.ForeColor = LevelColor(item.Level);
                dot.Margin = new Padding(0, 1, 4, 0);

                Label name = new Label();
                name.Text = item.Name;
                name.AutoSize = true;
                name.Margin = new Padding(0, 1, 4, 0);

                Label detail = new Label();
                detail.Text = item.Detail;
                detail.AutoSize = true;
                detail.ForeColor = Color.FromArgb(60, 64, 67);
                detail.Margin = new Padding(0, 1, 0, 0);

                _grid.Controls.Add(dot, 0, i);
                _grid.Controls.Add(name, 1, i);
                _grid.Controls.Add(detail, 2, i);
            }
            _grid.ResumeLayout();

            if (log)
            {
                if (r.TunOn) AppendLog(L.T("LogTunOn"));
                else if (r.Ready) AppendLog(L.F("LogReady", r.TargetUrl));
                else AppendLog(L.F("LogNotReady", r.NotReadyCount));
            }
            UpdateRestartButton();
        }

        private static Color LevelColor(CheckLevel level)
        {
            if (level == CheckLevel.Ok) return Color.FromArgb(30, 142, 62);
            if (level == CheckLevel.Fail) return Color.FromArgb(217, 48, 37);
            if (level == CheckLevel.Warn) return Color.FromArgb(176, 96, 0);
            return Color.FromArgb(128, 134, 139);
        }

        private bool TryParsePort(out int port)
        {
            port = 0;
            if (!int.TryParse(_txtPort.Text.Trim(), NumberStyles.Integer, CultureInfo.InvariantCulture, out port))
                return false;
            return port >= 1 && port <= 65535;
        }

        private void AppendLog(string message)
        {
            _txtLog.AppendText("[" + DateTime.Now.ToString("HH:mm:ss") + "] " + message + Environment.NewLine);
            _txtLog.SelectionStart = _txtLog.TextLength;
            _txtLog.ScrollToCaret();
        }

        private void UpdateRestartButton()
        {
            _btnRestart.Text = Ops.GeminiRunning() ? L.T("Restart") : L.T("Start");
        }

        private void OnDetectClick(object sender, EventArgs e)
        {
            LoadDetected(true);
            RefreshStatus(true);
        }

        private void OnRefreshClick(object sender, EventArgs e)
        {
            RefreshStatus(true);
        }

        private void OnLanguageChanged(object sender, EventArgs e)
        {
            if (_suppressLangChange) return;
            L.Zh = _cboLang.SelectedIndex == 0;
            _settings.Language = L.Zh ? "zh" : "en";
            _settings.Save();
            ApplyLanguage();
            RefreshStatus(false);
        }

        private void OnApplyClick(object sender, EventArgs e)
        {
            int port;
            if (!TryParsePort(out port))
            {
                MessageBox.Show(this, L.T("MsgInvalidPort"), L.T("Title"), MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return;
            }
            if (!ProxyCore.IsListening(_host, port))
            {
                DialogResult a = MessageBox.Show(this, L.F("ConfirmNotListening", port), L.T("Title"), MessageBoxButtons.YesNo, MessageBoxIcon.Question);
                if (a != DialogResult.Yes) return;
            }

            Cursor = Cursors.WaitCursor;
            OpResult res = Ops.Apply(_settings, _host, port, true);
            Cursor = Cursors.Default;

            if (!res.Ok)
            {
                AppendLog("Apply failed: " + res.Message);
                MessageBox.Show(this, L.F("MsgApplyFailed", res.Message), L.T("Title"), MessageBoxButtons.OK, MessageBoxIcon.Error);
                RefreshStatus(false);
                return;
            }
            AppendLog(L.F("LogApplied", ProxyCore.ProxyUrl(_host, port)));
            RefreshStatus(false);

            if (Ops.GeminiRunning())
            {
                DialogResult rs = MessageBox.Show(this, L.T("MsgAskRestartApply"), L.T("Title"), MessageBoxButtons.YesNo, MessageBoxIcon.Question);
                if (rs == DialogResult.Yes) DoRestart();
            }
            else
            {
                RefreshStatus(true);
            }
        }

        private void OnRollbackClick(object sender, EventArgs e)
        {
            DialogResult c = MessageBox.Show(this, L.T("ConfirmRollback"), L.T("Title"), MessageBoxButtons.YesNo, MessageBoxIcon.Warning);
            if (c != DialogResult.Yes) return;

            Cursor = Cursors.WaitCursor;
            OpResult res = Ops.Rollback();
            Cursor = Cursors.Default;

            if (!res.Ok)
            {
                AppendLog("Rollback failed: " + res.Message);
                MessageBox.Show(this, L.F("MsgRollbackFailed", res.Message), L.T("Title"), MessageBoxButtons.OK, MessageBoxIcon.Error);
                RefreshStatus(false);
                return;
            }
            AppendLog(L.T("LogRollback"));
            RefreshStatus(false);

            if (Ops.GeminiRunning())
            {
                DialogResult rs = MessageBox.Show(this, L.T("MsgAskRestartRollback"), L.T("Title"), MessageBoxButtons.YesNo, MessageBoxIcon.Question);
                if (rs == DialogResult.Yes) DoRestart();
            }
            else
            {
                RefreshStatus(true);
            }
        }

        private void OnRestartClick(object sender, EventArgs e)
        {
            if (Ops.GeminiRunning())
            {
                DialogResult c = MessageBox.Show(this, L.T("ConfirmRestart"), L.T("Title"), MessageBoxButtons.YesNo, MessageBoxIcon.Warning);
                if (c != DialogResult.Yes) return;
            }
            DoRestart();
        }

        private void DoRestart()
        {
            AppendLog(L.T("LogRestart"));
            Cursor = Cursors.WaitCursor;
            OpResult res = Ops.RestartGemini();
            Cursor = Cursors.Default;
            if (!res.Ok)
            {
                AppendLog("Restart failed: " + res.Message);
                MessageBox.Show(this, L.F("MsgRestartFailed", res.Message), L.T("Title"), MessageBoxButtons.OK, MessageBoxIcon.Error);
                return;
            }
            AppendLog(res.Message);
            System.Threading.Thread.Sleep(5000);
            RefreshStatus(true);
        }
    }
}
