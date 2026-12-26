using System;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Reflection;
using System.Threading;
using System.Windows.Forms;

namespace GeminiProxyHelper
{
    public class MainForm : Form
    {
        private class GridRow
        {
            public Label Dot;
            public Label Name;
            public Label Detail;
        }

        private readonly Settings _settings;
        private readonly bool _autoProbeOnShown;
        private StatusReport _lastReport;
        private string _host = "127.0.0.1";
        private string _source = "default";
        private bool _suppressPortChange;
        private bool _suppressLangChange;
        private bool _suppressAutoRefreshChange;
        private bool _busy;
        private bool _refreshInFlight;
        private bool _dialogOpen;
        private int _refreshGeneration;
        private DateTime? _lastUpdatedAt;
        private bool _geminiRunning;
        private float _dpiScale = 1.0f;

        private System.Windows.Forms.Timer _autoRefreshTimer;
        private Font _fontRegular;
        private Font _fontBold;
        private Font _fontTitle;
        private Font _fontSection;
        private Icon _appIcon;
        private Bitmap _headerLogo;

        private PictureBox _picLogo;
        private Label _lblTitle;
        private Label _lblSubtitle;
        private Label _banner;
        private Label _secStatus;
        private Label _lblAutoRefresh;
        private ComboBox _cboAutoRefresh;
        private TableLayoutPanel _grid;
        private GridRow[] _gridRows;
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
            : this(Settings.Load(), true)
        {
        }

        internal MainForm(Settings settings, bool autoProbeOnShown)
        {
            _settings = settings ?? new Settings();
            _autoProbeOnShown = autoProbeOnShown;
            L.Zh = Cli.ResolveZh(_settings.Language);
            InitializeUi();
            ApplyLanguage();
            Shown += OnFormShown;
        }

        private int S(int px)
        {
            return (int)Math.Round(px * _dpiScale);
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                if (_autoRefreshTimer != null)
                {
                    _autoRefreshTimer.Stop();
                    _autoRefreshTimer.Dispose();
                    _autoRefreshTimer = null;
                }
                if (_fontRegular != null) { _fontRegular.Dispose(); _fontRegular = null; }
                if (_fontBold != null) { _fontBold.Dispose(); _fontBold = null; }
                if (_fontTitle != null) { _fontTitle.Dispose(); _fontTitle = null; }
                if (_fontSection != null) { _fontSection.Dispose(); _fontSection = null; }
                if (_appIcon != null) { _appIcon.Dispose(); _appIcon = null; }
                if (_headerLogo != null) { _headerLogo.Dispose(); _headerLogo = null; }
            }
            base.Dispose(disposing);
        }

        private void InitializeUi()
        {
            using (Graphics g = CreateGraphics())
            {
                _dpiScale = g.DpiX / 96f;
                if (_dpiScale < 1.0f) _dpiScale = 1.0f;
            }

            AutoScaleMode = AutoScaleMode.None;
            _fontRegular = new Font("Microsoft YaHei UI", 9F);
            _fontBold = new Font("Microsoft YaHei UI", 9F, FontStyle.Bold);
            _fontTitle = new Font("Microsoft YaHei UI", 15F, FontStyle.Bold);
            _fontSection = new Font("Microsoft YaHei UI", 10F, FontStyle.Bold);

            _autoRefreshTimer = new System.Windows.Forms.Timer();
            _autoRefreshTimer.Tick += OnAutoRefreshTick;

            Text = L.T("Title");
            Font = _fontRegular;
            BackColor = Color.White;
            StartPosition = FormStartPosition.CenterScreen;
            LoadAppBranding();

            Rectangle work = Screen.FromControl(this).WorkingArea;
            int minW = Math.Min(S(700), work.Width - S(40));
            int minH = Math.Min(S(680), work.Height - S(40));
            int initW = Math.Min(S(876), work.Width - S(40));
            int initH = Math.Min(S(700), work.Height - S(40));
            ClientSize = new Size(Math.Max(minW, initW), Math.Max(minH, initH));
            MinimumSize = new Size(minW, minH);

            TableLayoutPanel root = new TableLayoutPanel();
            root.Dock = DockStyle.Fill;
            root.ColumnCount = 1;
            root.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));
            root.Padding = new Padding(S(18), S(14), S(18), S(10));
            root.RowCount = 9;
            root.RowStyles.Add(new RowStyle(SizeType.AutoSize));
            root.RowStyles.Add(new RowStyle(SizeType.Absolute, S(56)));
            root.RowStyles.Add(new RowStyle(SizeType.Absolute, S(34)));
            root.RowStyles.Add(new RowStyle(SizeType.Absolute, S(236)));
            root.RowStyles.Add(new RowStyle(SizeType.Absolute, S(42)));
            root.RowStyles.Add(new RowStyle(SizeType.Absolute, S(40)));
            root.RowStyles.Add(new RowStyle(SizeType.Absolute, S(28)));
            root.RowStyles.Add(new RowStyle(SizeType.Percent, 100F));
            root.RowStyles.Add(new RowStyle(SizeType.Absolute, S(42)));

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

        private void LoadAppBranding()
        {
            Assembly asm = Assembly.GetExecutingAssembly();
            try
            {
                using (Stream iconStream = asm.GetManifestResourceStream("GeminiProxyHelper.app.ico"))
                {
                    if (iconStream != null)
                        _appIcon = new Icon(iconStream);
                }
            }
            catch { }

            if (_appIcon == null)
            {
                try
                {
                    _appIcon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
                }
                catch { }
            }

            if (_appIcon != null)
                Icon = _appIcon;

            try
            {
                using (Stream pngStream = asm.GetManifestResourceStream("GeminiProxyHelper.logo.png"))
                {
                    if (pngStream != null)
                    {
                        using (Image tmp = Image.FromStream(pngStream))
                        {
                            _headerLogo = new Bitmap(tmp);
                        }
                    }
                }
            }
            catch { }
        }

        private Control BuildHeader()
        {
            TableLayoutPanel p = new TableLayoutPanel();
            p.Dock = DockStyle.Fill;
            p.AutoSize = true;
            p.AutoSizeMode = AutoSizeMode.GrowAndShrink;
            p.RowCount = 2;
            p.RowStyles.Add(new RowStyle(SizeType.Absolute, S(34)));
            p.RowStyles.Add(new RowStyle(SizeType.Absolute, S(40)));
            p.Margin = new Padding(0, 0, 0, S(2));

            _lblTitle = new Label();
            _lblTitle.AutoSize = false;
            _lblTitle.Dock = DockStyle.Fill;
            _lblTitle.TextAlign = ContentAlignment.MiddleLeft;
            _lblTitle.Font = _fontTitle;
            _lblTitle.Margin = new Padding(0);

            _lblSubtitle = new Label();
            _lblSubtitle.AutoSize = false;
            _lblSubtitle.Dock = DockStyle.Fill;
            _lblSubtitle.TextAlign = ContentAlignment.TopLeft;
            _lblSubtitle.Font = _fontRegular;
            _lblSubtitle.ForeColor = Color.DimGray;
            _lblSubtitle.Margin = new Padding(S(2), S(2), 0, S(2));

            if (_headerLogo != null)
            {
                p.ColumnCount = 2;
                p.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(52)));
                p.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));

                _picLogo = new PictureBox();
                _picLogo.Size = new Size(S(42), S(42));
                _picLogo.SizeMode = PictureBoxSizeMode.Zoom;
                _picLogo.BackColor = Color.Transparent;
                _picLogo.Image = _headerLogo;
                _picLogo.Anchor = AnchorStyles.Left;
                _picLogo.Margin = new Padding(0, S(2), S(10), S(2));

                p.Controls.Add(_picLogo, 0, 0);
                p.SetRowSpan(_picLogo, 2);
                p.Controls.Add(_lblTitle, 1, 0);
                p.Controls.Add(_lblSubtitle, 1, 1);
            }
            else
            {
                p.ColumnCount = 1;
                p.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));
                p.Controls.Add(_lblTitle, 0, 0);
                p.Controls.Add(_lblSubtitle, 0, 1);
            }
            return p;
        }

        private Control BuildBanner()
        {
            _banner = new Label();
            _banner.Dock = DockStyle.Fill;
            _banner.AutoSize = false;
            _banner.TextAlign = ContentAlignment.MiddleLeft;
            _banner.Padding = new Padding(S(10), S(4), S(10), S(4));
            _banner.Margin = new Padding(0, S(4), 0, S(4));
            _banner.Font = _fontSection;
            _banner.BackColor = Color.FromArgb(241, 243, 244);
            _banner.ForeColor = Color.FromArgb(60, 64, 67);
            return _banner;
        }

        private Control BuildStatusHeader()
        {
            TableLayoutPanel header = new TableLayoutPanel();
            header.Dock = DockStyle.Fill;
            header.ColumnCount = 3;
            header.RowCount = 1;
            header.Margin = new Padding(0, S(4), 0, S(2));
            header.RowStyles.Add(new RowStyle(SizeType.Percent, 100F));
            header.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));
            header.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(92)));
            header.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(112)));

            _secStatus = new Label();
            _secStatus.AutoSize = false;
            _secStatus.Dock = DockStyle.Fill;
            _secStatus.TextAlign = ContentAlignment.MiddleLeft;
            _secStatus.Font = _fontSection;
            _secStatus.Margin = new Padding(0, 0, S(8), 0);

            _lblAutoRefresh = new Label();
            _lblAutoRefresh.AutoSize = false;
            _lblAutoRefresh.Dock = DockStyle.Fill;
            _lblAutoRefresh.TextAlign = ContentAlignment.MiddleRight;
            _lblAutoRefresh.ForeColor = Color.Gray;
            _lblAutoRefresh.Margin = new Padding(0, 0, S(6), 0);

            _cboAutoRefresh = new ComboBox();
            _cboAutoRefresh.DropDownStyle = ComboBoxStyle.DropDownList;
            _cboAutoRefresh.Width = S(112);
            _cboAutoRefresh.Anchor = AnchorStyles.Right;
            _cboAutoRefresh.Margin = new Padding(0);
            _cboAutoRefresh.SelectedIndexChanged += OnAutoRefreshChanged;

            header.Controls.Add(_secStatus, 0, 0);
            header.Controls.Add(_lblAutoRefresh, 1, 0);
            header.Controls.Add(_cboAutoRefresh, 2, 0);
            return header;
        }

        private Control BuildStatusGrid()
        {
            _grid = new TableLayoutPanel();
            _grid.Dock = DockStyle.Fill;
            _grid.AutoSize = false;
            _grid.ColumnCount = 3;
            _grid.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(18)));
            _grid.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(168)));
            _grid.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));
            _grid.Margin = new Padding(0, 0, 0, S(4));

            int initialRows = 8;
            _grid.RowCount = initialRows;
            _gridRows = new GridRow[initialRows];
            for (int i = 0; i < initialRows; i++)
            {
                _grid.RowStyles.Add(new RowStyle(SizeType.AutoSize));
                GridRow row = CreateGridRow();
                _gridRows[i] = row;
                _grid.Controls.Add(row.Dot, 0, i);
                _grid.Controls.Add(row.Name, 1, i);
                _grid.Controls.Add(row.Detail, 2, i);
            }
            return _grid;
        }

        private GridRow CreateGridRow()
        {
            GridRow row = new GridRow();
            row.Dot = new Label();
            row.Dot.Text = "●";
            row.Dot.AutoSize = false;
            row.Dot.Dock = DockStyle.Fill;
            row.Dot.TextAlign = ContentAlignment.TopLeft;
            row.Dot.Margin = new Padding(0, S(2), 0, S(2));
            row.Dot.MinimumSize = new Size(0, S(20));
            row.Dot.Visible = false;

            row.Name = new Label();
            row.Name.AutoSize = false;
            row.Name.Dock = DockStyle.Fill;
            row.Name.TextAlign = ContentAlignment.TopLeft;
            row.Name.Margin = new Padding(0, S(2), S(10), S(2));
            row.Name.MinimumSize = new Size(0, S(20));
            row.Name.Visible = false;

            row.Detail = new Label();
            row.Detail.AutoSize = true;
            row.Detail.Dock = DockStyle.Fill;
            row.Detail.ForeColor = Color.FromArgb(60, 64, 67);
            row.Detail.Margin = new Padding(0, S(2), 0, S(2));
            row.Detail.MinimumSize = new Size(0, S(20));
            row.Detail.Visible = false;
            return row;
        }

        private Button MakeFixedButton(string text, int width)
        {
            Button b = new Button();
            b.Text = text;
            b.AutoSize = false;
            b.Size = new Size(S(width), S(30));
            b.Padding = new Padding(S(4), S(2), S(4), S(2));
            b.Margin = new Padding(0);
            b.UseVisualStyleBackColor = true;
            return b;
        }

        private Control BuildPortRow()
        {
            TableLayoutPanel row = new TableLayoutPanel();
            row.Dock = DockStyle.Fill;
            row.ColumnCount = 4;
            row.RowCount = 1;
            row.Margin = new Padding(0, S(4), 0, S(2));
            row.RowStyles.Add(new RowStyle(SizeType.Percent, 100F));
            row.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(78)));
            row.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(86)));
            row.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(124)));
            row.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));

            _lblPort = new Label();
            _lblPort.AutoSize = false;
            _lblPort.Dock = DockStyle.Fill;
            _lblPort.TextAlign = ContentAlignment.MiddleLeft;
            _lblPort.Margin = new Padding(0, 0, S(6), 0);

            _txtPort = new TextBox();
            _txtPort.Width = S(76);
            _txtPort.Anchor = AnchorStyles.Left;
            _txtPort.Margin = new Padding(0, 0, S(8), 0);
            _txtPort.TextChanged += OnPortTextChanged;

            _btnDetect = MakeFixedButton("", 114);
            _btnDetect.Anchor = AnchorStyles.Left;
            _btnDetect.Click += OnDetectClick;

            _lblSource = new Label();
            _lblSource.AutoSize = false;
            _lblSource.Dock = DockStyle.Fill;
            _lblSource.TextAlign = ContentAlignment.MiddleLeft;
            _lblSource.AutoEllipsis = true;
            _lblSource.ForeColor = Color.DimGray;
            _lblSource.Margin = new Padding(S(2), 0, 0, 0);

            row.Controls.Add(_lblPort, 0, 0);
            row.Controls.Add(_txtPort, 1, 0);
            row.Controls.Add(_btnDetect, 2, 0);
            row.Controls.Add(_lblSource, 3, 0);
            return row;
        }

        private Control BuildActionRow()
        {
            TableLayoutPanel row = new TableLayoutPanel();
            row.Dock = DockStyle.Fill;
            row.ColumnCount = 5;
            row.RowCount = 1;
            row.Margin = new Padding(0, S(2), 0, S(2));
            row.RowStyles.Add(new RowStyle(SizeType.Percent, 100F));
            row.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(144)));
            row.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(144)));
            row.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(120)));
            row.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(136)));
            row.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));

            _btnApply = MakeFixedButton("", 136);
            _btnApply.Font = _fontBold;
            _btnApply.Anchor = AnchorStyles.Left;
            _btnApply.Click += OnApplyClick;

            _btnRollback = MakeFixedButton("", 136);
            _btnRollback.Anchor = AnchorStyles.Left;
            _btnRollback.Click += OnRollbackClick;

            _btnRefresh = MakeFixedButton("", 112);
            _btnRefresh.Anchor = AnchorStyles.Left;
            _btnRefresh.Click += OnRefreshClick;

            _btnRestart = MakeFixedButton("", 136);
            _btnRestart.Anchor = AnchorStyles.Left;
            _btnRestart.Click += OnRestartClick;

            row.Controls.Add(_btnApply, 0, 0);
            row.Controls.Add(_btnRollback, 1, 0);
            row.Controls.Add(_btnRefresh, 2, 0);
            row.Controls.Add(_btnRestart, 3, 0);
            return row;
        }

        private Control BuildLogLabel()
        {
            _lblLog = new Label();
            _lblLog.AutoSize = false;
            _lblLog.Dock = DockStyle.Fill;
            _lblLog.TextAlign = ContentAlignment.BottomLeft;
            _lblLog.Font = _fontSection;
            _lblLog.Margin = new Padding(0, S(4), 0, S(2));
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
            _txtLog.Font = _fontRegular;
            _txtLog.MinimumSize = new Size(S(100), S(48));
            _txtLog.Margin = new Padding(0, 0, 0, S(4));
            return _txtLog;
        }

        private Control BuildFooter()
        {
            TableLayoutPanel f = new TableLayoutPanel();
            f.Dock = DockStyle.Fill;
            f.ColumnCount = 3;
            f.RowCount = 1;
            f.Margin = new Padding(0, S(4), 0, 0);
            f.RowStyles.Add(new RowStyle(SizeType.Percent, 100F));
            f.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100F));
            f.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(72)));
            f.ColumnStyles.Add(new ColumnStyle(SizeType.Absolute, S(112)));

            _lblFooter = new Label();
            _lblFooter.AutoSize = false;
            _lblFooter.Dock = DockStyle.Fill;
            _lblFooter.TextAlign = ContentAlignment.MiddleLeft;
            _lblFooter.ForeColor = Color.Gray;
            _lblFooter.Margin = new Padding(0, 0, S(10), 0);

            _lblLang = new Label();
            _lblLang.AutoSize = false;
            _lblLang.Dock = DockStyle.Fill;
            _lblLang.TextAlign = ContentAlignment.MiddleRight;
            _lblLang.ForeColor = Color.Gray;
            _lblLang.Margin = new Padding(0, 0, S(6), 0);

            _cboLang = new ComboBox();
            _cboLang.DropDownStyle = ComboBoxStyle.DropDownList;
            _cboLang.Width = S(112);
            _cboLang.Anchor = AnchorStyles.Right;
            _cboLang.Items.Add("中文");
            _cboLang.Items.Add("English");
            _cboLang.Margin = new Padding(0);
            _cboLang.SelectedIndexChanged += OnLanguageChanged;

            f.Controls.Add(_lblFooter, 0, 0);
            f.Controls.Add(_lblLang, 1, 0);
            f.Controls.Add(_cboLang, 2, 0);
            return f;
        }

        private void OnFormShown(object sender, EventArgs e)
        {
            if (!_autoProbeOnShown) return;
            ConfigureAutoRefreshTimer();
            DetectAndRefreshAsync(false);
        }

        private static int AutoRefreshIndex(int seconds)
        {
            for (int i = 0; i < Settings.AutoRefreshOptions.Length; i++)
            {
                if (Settings.AutoRefreshOptions[i] == seconds) return i;
            }
            return 2; // 30s default
        }

        private void ConfigureAutoRefreshTimer()
        {
            if (_autoRefreshTimer == null) return;
            _autoRefreshTimer.Stop();
            int sec = Settings.NormalizeAutoRefreshSeconds(_settings.AutoRefreshSeconds);
            if (sec > 0)
            {
                _autoRefreshTimer.Interval = sec * 1000;
                _autoRefreshTimer.Start();
            }
        }

        private void UpdateStatusHeaderText()
        {
            if (_lastUpdatedAt.HasValue)
                _secStatus.Text = L.T("SecStatus") + " · " + L.F("UpdatedAt", _lastUpdatedAt.Value.ToString("HH:mm:ss"));
            else
                _secStatus.Text = L.T("SecStatus");
        }

        private DialogResult ShowMessageBox(string text, MessageBoxButtons buttons, MessageBoxIcon icon)
        {
            _dialogOpen = true;
            try
            {
                return MessageBox.Show(this, text, L.T("Title"), buttons, icon);
            }
            finally
            {
                _dialogOpen = false;
            }
        }

        private void OnAutoRefreshChanged(object sender, EventArgs e)
        {
            if (_suppressAutoRefreshChange) return;
            int idx = _cboAutoRefresh.SelectedIndex;
            if (idx < 0 || idx >= Settings.AutoRefreshOptions.Length) return;
            _settings.AutoRefreshSeconds = Settings.AutoRefreshOptions[idx];
            _settings.Save();
            ConfigureAutoRefreshTimer();
            AppendLog(L.F("LogAutoRefresh", Convert.ToString(_cboAutoRefresh.SelectedItem)));
        }

        private void OnAutoRefreshTick(object sender, EventArgs e)
        {
            if (_busy || _refreshInFlight || _dialogOpen || IsDisposed) return;
            RefreshStatusSilentAsync();
        }

        private void RefreshStatusSilentAsync()
        {
            int port;
            if (!TryParsePort(out port)) return;
            string host = _host;
            int gen = ++_refreshGeneration;
            _refreshInFlight = true;
            ThreadPool.QueueUserWorkItem(delegate
            {
                StatusReport report = null;
                try
                {
                    report = StatusCollector.Collect(host, port);
                }
                catch (Exception ex)
                {
                    Log.Write("Auto-refresh failed: " + ex);
                }
                if (!IsDisposed && IsHandleCreated)
                {
                    try
                    {
                        BeginInvoke(new Action(delegate
                        {
                            _refreshInFlight = false;
                            if (IsDisposed || _busy || gen != _refreshGeneration) return;
                            RenderReport(report, false);
                        }));
                    }
                    catch
                    {
                        _refreshInFlight = false;
                    }
                }
                else
                {
                    _refreshInFlight = false;
                }
            });
        }

        private void SetBusy(bool busy)
        {
            _busy = busy;
            _btnDetect.Enabled = !busy;
            _btnApply.Enabled = !busy;
            _btnRollback.Enabled = !busy;
            _btnRefresh.Enabled = !busy;
            _btnRestart.Enabled = !busy;
            _txtPort.Enabled = !busy;
            _cboLang.Enabled = !busy;
            _cboAutoRefresh.Enabled = !busy;
            Cursor = busy ? Cursors.WaitCursor : Cursors.Default;
        }

        private void RunBackground(Action work, Action onUiDone)
        {
            if (_busy) return;
            _refreshGeneration++;
            SetBusy(true);
            ThreadPool.QueueUserWorkItem(delegate
            {
                try
                {
                    work();
                }
                catch (Exception ex)
                {
                    Log.Write("Background task failed: " + ex);
                }
                finally
                {
                    if (!IsDisposed && IsHandleCreated)
                    {
                        try
                        {
                            BeginInvoke(new Action(delegate
                            {
                                if (IsDisposed) return;
                                SetBusy(false);
                                if (onUiDone != null) onUiDone();
                            }));
                        }
                        catch { }
                    }
                }
            });
        }

        internal void ApplyLanguage()
        {
            _suppressLangChange = true;
            _suppressAutoRefreshChange = true;
            Text = L.T("Title");
            _lblTitle.Text = Text;
            _lblSubtitle.Text = L.T("Subtitle");
            UpdateStatusHeaderText();
            _lblAutoRefresh.Text = L.T("AutoRefreshLabel");
            _cboAutoRefresh.Items.Clear();
            _cboAutoRefresh.Items.Add(L.T("AutoRefreshOff"));
            _cboAutoRefresh.Items.Add(L.T("AutoRefresh15s"));
            _cboAutoRefresh.Items.Add(L.T("AutoRefresh30s"));
            _cboAutoRefresh.Items.Add(L.T("AutoRefresh60s"));
            _cboAutoRefresh.SelectedIndex = AutoRefreshIndex(_settings.AutoRefreshSeconds);
            _lblPort.Text = L.T("PortLabel");
            _btnDetect.Text = L.T("Detect");
            _btnApply.Text = L.T("Apply");
            _btnRollback.Text = L.T("Rollback");
            _btnRefresh.Text = L.T("Refresh");
            _lblLog.Text = L.T("LogLabel");
            _lblFooter.Text = L.T("Footer");
            _lblLang.Text = L.T("LangLabel");
            _cboLang.SelectedIndex = L.Zh ? 0 : 1;
            _suppressAutoRefreshChange = false;
            _suppressLangChange = false;
            UpdateSourceLabel();
            UpdateRestartButton();
        }

        private void ApplyDetected(PortDetection det, bool log)
        {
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
            string h = _host;
            if (h.StartsWith("[") && h.EndsWith("]") && h.Length >= 2)
                h = h.Substring(1, h.Length - 2);
            if (h.IndexOf(':') >= 0) h = "[" + h + "]";
            _lblSource.Text = L.F("SrcFormat", L.SourceLabel(_source), h, portText);
        }

        private void OnPortTextChanged(object sender, EventArgs e)
        {
            if (_suppressPortChange) return;
            _source = "manual";
            UpdateSourceLabel();
        }

        private void ShowInvalidPortBanner()
        {
            _banner.Text = L.T("MsgInvalidPort");
            _banner.BackColor = Color.FromArgb(252, 232, 230);
            _banner.ForeColor = Color.FromArgb(197, 34, 31);
            _grid.SuspendLayout();
            for (int i = 0; i < _gridRows.Length; i++)
            {
                _gridRows[i].Dot.Visible = false;
                _gridRows[i].Name.Visible = false;
                _gridRows[i].Detail.Visible = false;
            }
            _grid.ResumeLayout();
        }

        private void EnsureGridRows(int count)
        {
            if (count <= _gridRows.Length) return;
            GridRow[] expanded = new GridRow[count];
            Array.Copy(_gridRows, expanded, _gridRows.Length);
            _grid.RowCount = count;
            for (int i = _gridRows.Length; i < count; i++)
            {
                _grid.RowStyles.Add(new RowStyle(SizeType.AutoSize));
                GridRow row = CreateGridRow();
                expanded[i] = row;
                _grid.Controls.Add(row.Dot, 0, i);
                _grid.Controls.Add(row.Name, 1, i);
                _grid.Controls.Add(row.Detail, 2, i);
            }
            _gridRows = expanded;
        }

        private void RenderReport(StatusReport r, bool log)
        {
            RenderReport(r, log, true);
        }

        internal void RenderReport(StatusReport r, bool log, bool updateTimestamp)
        {
            if (r == null) return;
            _lastReport = r;
            if (updateTimestamp) _lastUpdatedAt = DateTime.Now;
            UpdateStatusHeaderText();
            _geminiRunning = r.Gemini != null && r.Gemini.Running;

            if (r.TunOn)
            {
                _banner.Text = L.T("BannerTun");
                _banner.BackColor = Color.FromArgb(254, 247, 224);
                _banner.ForeColor = Color.FromArgb(138, 83, 0);
            }
            else if (r.Ready && r.UdpWarning)
            {
                _banner.Text = L.F("BannerReadyUdpWarn", r.TargetUrl, r.Gemini.NonLoopbackUdpCount);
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
            EnsureGridRows(r.Items.Count);
            for (int i = 0; i < _gridRows.Length; i++)
            {
                GridRow row = _gridRows[i];
                if (i < r.Items.Count)
                {
                    CheckItem item = r.Items[i];
                    row.Dot.ForeColor = LevelColor(item.Level);
                    row.Name.Text = item.Name;
                    row.Detail.Text = item.Detail;
                    row.Dot.Visible = true;
                    row.Name.Visible = true;
                    row.Detail.Visible = true;
                }
                else
                {
                    row.Dot.Visible = false;
                    row.Name.Visible = false;
                    row.Detail.Visible = false;
                }
            }
            _grid.ResumeLayout();

            if (log)
            {
                if (r.TunOn) AppendLog(L.T("LogTunOn"));
                else if (r.Ready && r.UdpWarning) AppendLog(L.F("LogReadyUdpWarn", r.TargetUrl, r.Gemini.NonLoopbackUdpCount));
                else if (r.Ready) AppendLog(L.F("LogReady", r.TargetUrl));
                else AppendLog(L.F("LogNotReady", r.NotReadyCount));
            }
            UpdateRestartButton();
        }

        private void DetectAndRefreshAsync(bool log)
        {
            PortDetection det = null;
            StatusReport report = null;
            RunBackground(delegate
            {
                det = ProxyCore.DetectPort(_settings);
                report = StatusCollector.Collect(det.Host, det.Port);
            }, delegate
            {
                if (det != null) ApplyDetected(det, log);
                RenderReport(report, log);
            });
        }

        private void RefreshStatusAsync(bool log)
        {
            int port;
            if (!TryParsePort(out port))
            {
                ShowInvalidPortBanner();
                return;
            }
            string host = _host;
            StatusReport report = null;
            RunBackground(delegate
            {
                report = StatusCollector.Collect(host, port);
            }, delegate
            {
                RenderReport(report, log);
            });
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
            _btnRestart.Text = _geminiRunning ? L.T("Restart") : L.T("Start");
        }

        private void OnDetectClick(object sender, EventArgs e)
        {
            DetectAndRefreshAsync(true);
        }

        private void OnRefreshClick(object sender, EventArgs e)
        {
            RefreshStatusAsync(true);
        }

        internal void SwitchLanguage(bool zh, bool persist)
        {
            L.Zh = zh;
            if (persist)
            {
                _settings.Language = L.Zh ? "zh" : "en";
                _settings.Save();
            }
            _refreshGeneration++;
            SuspendLayout();
            try
            {
                ApplyLanguage();
                int port;
                bool validPort = TryParsePort(out port);
                if (!validPort)
                {
                    ShowInvalidPortBanner();
                }
                else if (_lastReport != null)
                {
                    StatusReport localized = StatusCollector.BuildReport(
                        _lastReport.TargetHost,
                        _lastReport.TargetPort,
                        _lastReport.SysProxy,
                        _lastReport.Listening,
                        _lastReport.TunState,
                        _lastReport.Argo,
                        _lastReport.HttpEnv,
                        _lastReport.HttpsEnv,
                        _lastReport.NoProxyEnv,
                        _lastReport.Gemini);
                    RenderReport(localized, false, false);
                }
            }
            finally
            {
                ResumeLayout(true);
            }
            int checkPort;
            if (persist && _lastReport == null && TryParsePort(out checkPort))
            {
                RefreshStatusAsync(false);
            }
        }

        internal void SetPortStateForTest(string host, string portText, string source)
        {
            _host = string.IsNullOrWhiteSpace(host) ? "127.0.0.1" : host;
            _source = source ?? "default";
            _suppressPortChange = true;
            _txtPort.Text = portText ?? "";
            _suppressPortChange = false;
            UpdateSourceLabel();
        }

        internal Control GetControlForTest(string name)
        {
            switch (name)
            {
                case "_lblTitle": return _lblTitle;
                case "_lblSubtitle": return _lblSubtitle;
                case "_banner": return _banner;
                case "_secStatus": return _secStatus;
                case "_lblAutoRefresh": return _lblAutoRefresh;
                case "_cboAutoRefresh": return _cboAutoRefresh;
                case "_grid": return _grid;
                case "_lblPort": return _lblPort;
                case "_txtPort": return _txtPort;
                case "_btnDetect": return _btnDetect;
                case "_lblSource": return _lblSource;
                case "_btnApply": return _btnApply;
                case "_btnRollback": return _btnRollback;
                case "_btnRefresh": return _btnRefresh;
                case "_btnRestart": return _btnRestart;
                case "_lblLog": return _lblLog;
                case "_txtLog": return _txtLog;
                case "_lblFooter": return _lblFooter;
                case "_lblLang": return _lblLang;
                case "_cboLang": return _cboLang;
                case "footer": return _lblFooter.Parent;
                case "row0.Name": return _gridRows[0].Name;
                case "row0.Detail": return _gridRows[0].Detail;
                case "row7.Name": return _gridRows[7].Name;
                default: return null;
            }
        }

        private void OnLanguageChanged(object sender, EventArgs e)
        {
            if (_suppressLangChange) return;
            SwitchLanguage(_cboLang.SelectedIndex == 0, true);
        }

        private void OnApplyClick(object sender, EventArgs e)
        {
            int port;
            if (!TryParsePort(out port))
            {
                ShowMessageBox(L.T("MsgInvalidPort"), MessageBoxButtons.OK, MessageBoxIcon.Warning);
                return;
            }
            string host = _host;
            bool listening = false;
            RunBackground(delegate
            {
                listening = ProxyCore.IsListening(host, port);
            }, delegate
            {
                if (!listening)
                {
                    DialogResult a = ShowMessageBox(L.F("ConfirmNotListening", port), MessageBoxButtons.YesNo, MessageBoxIcon.Question);
                    if (a != DialogResult.Yes) return;
                }

                OpResult res = null;
                StatusReport report = null;
                RunBackground(delegate
                {
                    res = Ops.Apply(_settings, host, port, true);
                    report = StatusCollector.Collect(host, port);
                }, delegate
                {
                    if (res == null || !res.Ok)
                    {
                        string msg = res == null ? "unknown error" : res.Message;
                        string errLine = L.F("MsgApplyFailed", msg);
                        AppendLog(errLine);
                        ShowMessageBox(errLine, MessageBoxButtons.OK, MessageBoxIcon.Error);
                        RenderReport(report, false);
                        return;
                    }
                    AppendLog(L.F("LogApplied", ProxyCore.ProxyUrl(host, port)));
                    bool running = report != null && report.Gemini != null && report.Gemini.Running;
                    RenderReport(report, !running);
                    if (running)
                    {
                        DialogResult rs = ShowMessageBox(L.T("MsgAskRestartApply"), MessageBoxButtons.YesNo, MessageBoxIcon.Question);
                        if (rs == DialogResult.Yes) DoRestartAsync(true);
                    }
                });
            });
        }

        private void OnRollbackClick(object sender, EventArgs e)
        {
            DialogResult c = ShowMessageBox(L.T("ConfirmRollback"), MessageBoxButtons.YesNo, MessageBoxIcon.Warning);
            if (c != DialogResult.Yes) return;

            int port;
            bool hasPort = TryParsePort(out port);
            string host = _host;
            OpResult res = null;
            StatusReport report = null;
            RunBackground(delegate
            {
                res = Ops.Rollback();
                if (hasPort) report = StatusCollector.Collect(host, port);
            }, delegate
            {
                if (res == null || !res.Ok)
                {
                    string msg = res == null ? "unknown error" : res.Message;
                    string errLine = L.F("MsgRollbackFailed", msg);
                    AppendLog(errLine);
                    ShowMessageBox(errLine, MessageBoxButtons.OK, MessageBoxIcon.Error);
                    RenderReport(report, false);
                    return;
                }
                AppendLog(L.T("LogRollback"));
                bool running = report != null && report.Gemini != null && report.Gemini.Running;
                RenderReport(report, !running);
                if (running)
                {
                    DialogResult rs = ShowMessageBox(L.T("MsgAskRestartRollback"), MessageBoxButtons.YesNo, MessageBoxIcon.Question);
                    if (rs == DialogResult.Yes) DoRestartAsync(false);
                }
            });
        }

        private void OnRestartClick(object sender, EventArgs e)
        {
            if (_geminiRunning)
            {
                DialogResult c = ShowMessageBox(L.T("ConfirmRestart"), MessageBoxButtons.YesNo, MessageBoxIcon.Warning);
                if (c != DialogResult.Yes) return;
            }
            DoRestartAsync(null);
        }

        private void DoRestartAsync(bool? forceInject)
        {
            int port;
            bool hasPort = TryParsePort(out port);
            string host = _host;
            OpResult res = null;
            StatusReport report = null;
            bool usedInject = false;
            RunBackground(delegate
            {
                bool injectProxy;
                if (forceInject.HasValue)
                {
                    injectProxy = forceInject.Value && hasPort;
                }
                else
                {
                    injectProxy = hasPort && ProxyCore.IsListening(host, port) && ProxyCore.ReadTunState() != "on";
                }
                usedInject = injectProxy;
                res = Ops.LaunchGemini(host, port, injectProxy);
                if (res.Ok)
                {
                    for (int i = 0; i < 8; i++)
                    {
                        Thread.Sleep(500);
                        if (Ops.GeminiRunning()) break;
                    }
                    Thread.Sleep(500);
                    if (hasPort) report = StatusCollector.Collect(host, port);
                }
            }, delegate
            {
                if (usedInject) AppendLog(L.F("LogRestartProxy", ProxyCore.ProxyUrl(host, port)));
                else AppendLog(L.T("LogRestartDirect"));
                if (res == null || !res.Ok)
                {
                    string msg = res == null ? "unknown error" : res.Message;
                    string errLine = L.F("MsgRestartFailed", msg);
                    AppendLog(errLine);
                    ShowMessageBox(errLine, MessageBoxButtons.OK, MessageBoxIcon.Error);
                    return;
                }
                AppendLog(res.Message);
                RenderReport(report, true);
            });
        }
    }
}
