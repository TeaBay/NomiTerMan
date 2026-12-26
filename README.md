# Nomi TerMan

[Install and use Nomi TerMan](INSTALL.md#english) · [安裝與使用說明](INSTALL.md#繁體中文)

## English

Run a Linux terminal in your browser. Start work on your computer, close the tab, and pick up the same session on your phone. Nomi TerMan is a single Rust executable with a built-in web interface. You don't need a Nomi account, an AI agent, or tmux.

<img src="screenshots/home-en.png" width="45%" alt="Start a task with a CSS attachment or resume one of two live sessions"> <img src="screenshots/terminal-en.png" width="45%" alt="Mobile terminal with a text file ready to upload and insert">

### Open your first terminal

1. [Verify and unpack the Linux x86-64 kit](INSTALL.md#english). Run `./nomi` as a regular user.
2. Open the full link on the same computer. Keep it secret. Anyone with access can run commands as you.
3. Choose **Open terminal**. Use the back arrow to switch sessions. For another device, set up [private HTTPS access](INSTALL.md#private-https). Never expose the HTTP port.

### Start a task or attach a file

The task box in the screenshot is optional. If you have `omp` installed, set `NOMI_TASK_AGENT=omp` in `.env.local` and launch with `./serve.sh`. Other interactive programs can work if they accept an `@/path/to/task.md` argument. **Start task** opens a new session with your instructions and any uploaded paths. **Open terminal** still works independently.

Choose **+** to select files or take a photo. On a desktop, drop files or paste a screenshot with Ctrl+V. Review the selection before sending. In a terminal with files selected, **Upload & insert paths** or Enter sends the files to the host and pastes their paths. Check the command before pressing Enter again to run it.

Nomi stores uploads on your Linux host. The program you run may send data to its provider. See [file limits and retention](INSTALL.md#files-and-tasks).

### Manage live sessions

- Choose an existing folder or use the launch directory. The folder is not a sandbox.
- Edit a session title in your browser. Automatic titles come from the terminal, not an AI summary.
- To stop one terminal, choose **⋮** next to it, select **End session**, and confirm. This closes the terminal on every device. Save your work first.
- To include existing panes from your local default tmux server, set `NOMI_TMUX=true` in `.env.local` and run `./serve.sh`. Everyone with access can control those panes. New sessions use native Linux pseudoterminals.
- Nomi cannot take over arbitrary SSH terminals or restore running programs after a host reboot.

### Build and package

Use stable Rust 1.101 or newer with rustup. Run `cargo +stable build --release --locked` and `./target/release/nomi`.

The release script requires the stable toolchain to be **Rust 1.101.0**. Runtime license checks are pinned to that release. Install the `x86_64-unknown-linux-musl` target with `rustup target add --toolchain stable x86_64-unknown-linux-musl`, then run `cargo +stable fetch --locked`. Run `./packaging/release.sh` on Linux with Python 3.11+, GNU tar and gzip. It builds offline from cached dependencies and produces separate binary and source archives with SHA-256 checksums in `target/dist/`. Review both before distribution. It does not publish, push, or include Git history. Never distribute your working directory or `.env.local`.

## 繁體中文

在電腦上開啟 Linux 終端機，關閉分頁後，還能用手機接手同一個工作階段。Nomi TerMan 將網頁介面內建在單一 Rust 執行檔中，不需要註冊帳號、安裝 AI 工具或使用 tmux。

<img src="screenshots/home-zh-TW.png" width="45%" alt="在首頁附加 CSS 檔案並輸入任務，也可以接手下方的工作階段"> <img src="screenshots/terminal-zh-TW.png" width="45%" alt="手機終端機已選取文字檔，等待上傳並插入路徑">

### 開啟第一個終端機

1. [驗證並解壓縮 Linux x86-64 安裝包](INSTALL.md#繁體中文)，以一般帳號執行 `./nomi`。
2. 在同一台電腦開啟完整連結。請勿分享，獲准連線的人可以你的身分執行指令。
3. 選擇「開啟終端機」。按返回箭頭即可切換工作階段。若要讓其他裝置連線，請設定[私人 HTTPS 連線](INSTALL.md#私人-https-連線)，不要直接開放 HTTP 連接埠。

### 從首頁開始任務或加入附件

截圖中的任務輸入框需要另外啟用。如果已安裝 `omp`，請在 `.env.local` 設定 `NOMI_TASK_AGENT=omp`，再執行 `./serve.sh`。也可以指定能讀取 `@/路徑/任務.md` 引數的互動式程式。按「開始任務」會開啟新的工作階段，傳入任務文字與附件路徑。「開啟終端機」仍可獨立使用。

按「＋」選檔或拍照。使用電腦時，可拖放檔案或按 Ctrl+V 貼上截圖。送出前可以預覽及移除附件。在終端機選好附件後，按「上傳並插入路徑」或 Enter 就會上傳檔案並貼入路徑。確認指令後，再按一次 Enter 才會執行。

Nomi 將檔案存放在你的 Linux 主機。你啟動的程式可能將資料傳給自己的服務供應商。詳見[檔案限制與保留期限](INSTALL.md#檔案與任務)。

### 管理執行中的工作階段

- 可選擇現有目錄或使用啟動目錄。起始目錄不是沙箱。
- 工作摘要取自終端機標題，並非 AI 生成。你可以在瀏覽器自行編輯。
- 要結束單一終端機，請先儲存工作，再按該列的「⋮」→「結束工作階段」→「確認結束」。這個終端機會在所有裝置上關閉。
- 若要顯示本機預設 tmux 伺服器的現有窗格，請在 `.env.local` 設定 `NOMI_TMUX=true`，再執行 `./serve.sh`。所有獲准連線的人都能操作這些窗格。新工作階段仍使用 Linux 原生虛擬終端機。
- Nomi 無法直接接管任意 SSH 終端機，也無法在主機重新啟動後復原執行中的程式。

### 建置與打包

使用 rustup 安裝 Rust 穩定版（1.101 或更新版本）。執行 `cargo +stable build --release --locked`，再啟動 `./target/release/nomi`。

打包時，穩定版工具鏈必須是 **Rust 1.101.0**，因為授權校驗只對應此版本。先執行 `rustup target add --toolchain stable x86_64-unknown-linux-musl` 和 `cargo +stable fetch --locked`。在備有 Python 3.11 以上、GNU tar 和 gzip 的 Linux 執行 `./packaging/release.sh`。腳本會使用已快取的套件離線建置，在 `target/dist/` 產生執行檔與原始碼兩份獨立壓縮包及 SHA-256 校驗碼。請先檢查內容再發行。腳本不會對外發布、推送或包含 Git 歷史。不要分享工作目錄或 `.env.local`。

[MIT license](LICENSE) · [Third-party notices / 第三方授權聲明](THIRD-PARTY-NOTICES.txt)
