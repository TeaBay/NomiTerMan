# Nomi TerMan

[English](#english) · [繁體中文](#繁體中文) · [Setup guide / 安裝指引](INSTALL.md)

## English

**Nomi TerMan lets you control multiple Linux terminals from one browser page.** You host it on your Linux PC or VPS. From a Windows desktop or an Android phone, tap a session to see its live output and type directly into it. The programs run on your Linux host, so you don't need a terminal app on each device.

For example, start a coding agent in one Nomi terminal and run tests in another. Close the tab and leave your desk. Both sessions keep running. On your phone, open the same private site, check the test results, then switch back to the agent and answer its question. You don't need to start a new chat or reconnect to each shell over SSH.

### Why use Nomi?

- **Find the right task.** See your running Nomi sessions in one list, with the program, folder, and a title when available. You can also include existing tmux panes.
- **Start work from your phone.** With a compatible agent configured, type a task on the home page and tap **Start task**. Nomi opens a new terminal and passes the instructions to the agent.
- **Use the CLI you already know.** Run a shell, OMP, Claude Code, Codex, or another installed tool. Type its own commands directly, including slash commands. There's no chat bot to configure or command list to register.
- **Send a file from the device that has it.** Take a photo on your phone or paste a screenshot on your computer. Nomi uploads it to the Linux host and can insert its path into the current command.
- **Keep the terminal on your own host.** Nomi needs no cloud account or relay service. For access from another device, use a [private HTTPS connection](INSTALL.md#private-https). Programs you run can still contact their own providers.

The screenshots show the optional task box and a live terminal. You can use Nomi without an AI agent or tmux.

<img src="screenshots/home-en.png" width="45%" alt="Start a task with a CSS attachment or resume one of two live sessions"> <img src="screenshots/terminal-en.png" width="45%" alt="Mobile terminal with a text file ready to upload and insert">

### Open your first terminal

From the source directory on Linux, use Rust 1.101 or newer with rustup. Run these commands as a regular user:

```sh
cargo +stable build --release --locked
./target/release/nomi
```

The Rust executable includes the web interface. If you already have a Linux x86-64 binary kit, [verify and unpack it](INSTALL.md#english) instead.

- **On the same computer**, open the full link printed by Nomi, including the secret after `#`. Keep it private. Anyone with access can run commands as you.
- **On a phone or another computer**, configure [authenticated private HTTPS](INSTALL.md#private-https) and open that address instead. The proxy controls access in this mode. You don't use a `#` key. Never expose the HTTP port directly.

Choose **Open terminal**, run `pwd`, then use the back arrow. Tap the same session to see your output again.

### Start a task or attach a file

The task box in the screenshot is optional. If you have `omp` installed, set `NOMI_TASK_AGENT=omp` in `.env.local` and launch with `./serve.sh`. Other interactive programs can work if they accept an `@/path/to/task.md` argument. **Start task** opens a new session with your instructions and any uploaded paths. **Open terminal** still works independently.

Choose **+** to select files or take a photo. On a desktop, drop files or paste a screenshot with Ctrl+V. Review the selection before sending. In a terminal with files selected, **Upload & insert paths** or Enter sends the files to the host and pastes their paths. Check the command before pressing Enter again to run it.

See [file limits and retention](INSTALL.md#files-and-tasks).

### Manage live sessions

- Choose an existing folder or use the launch directory. The folder is not a sandbox.
- Edit a session title in your browser. Automatic titles come from the terminal, not an AI summary.
- To stop one terminal, choose **⋮** next to it, select **End session**, and confirm. This closes the terminal on every device. Save your work first.
- To include existing panes from your local default tmux server, set `NOMI_TMUX=true` in `.env.local` and run `./serve.sh`. Everyone with access can control those panes. New sessions use native Linux pseudoterminals.
- Nomi cannot take over arbitrary SSH terminals or restore running programs after a host reboot.

### Package a release

The release script requires the stable toolchain to be **Rust 1.101.0**. Runtime license checks are pinned to that release. Install the `x86_64-unknown-linux-musl` target with `rustup target add --toolchain stable x86_64-unknown-linux-musl`, then run `cargo +stable fetch --locked`. Run `./packaging/release.sh` on Linux with Python 3.11+, GNU tar and gzip. It builds offline from cached dependencies and produces separate binary and source archives with SHA-256 checksums in `target/dist/`. Review both before distribution. It does not publish, push, or include Git history. Never distribute your working directory or `.env.local`.

## 繁體中文

**Nomi TerMan 讓你在同一個網頁操作多個 Linux 終端機。** 在自己的 Linux 電腦或 VPS 上啟動 Nomi，再用 Windows 電腦或 Android 手機的瀏覽器打開網頁。點選工作階段，就能即時查看輸出、直接輸入指令。程式在 Linux 主機上執行，不必在每台裝置上安裝終端機 App。

例如，你在 Nomi 開了兩個終端機，一個讓 AI 助理改程式，另一個跑測試。關掉分頁出門後，兩邊仍會繼續執行。用手機打開同一個私人網站，先看測試結果，再切回原本的 AI 助理回答問題。不必重開對話，也不用逐一透過 SSH 重新連線。

### 為什麼用 Nomi？

- **找回正在做的工作。** 同一份清單列出 Nomi 中執行的程式、所在目錄和可用的標題。也可以把現有的 tmux 窗格列進來。
- **用手機直接交代任務。** 設定好相容的 AI 助理後，在首頁輸入要求，按「開始任務」，Nomi 就會開啟新的終端機，將指示交給助理。
- **沿用熟悉的指令。** 你可以操作一般 shell、OMP、Claude Code、Codex 或其他已安裝的工具。直接輸入程式原有的指令，包括斜線指令，不必設定聊天機器人或逐一註冊指令。
- **檔案在哪台裝置，就從哪裡傳。** 用手機拍照，或在電腦貼上截圖。Nomi 會將檔案上傳到 Linux 主機，還能把路徑插入正在輸入的指令。
- **終端機由自己掌管。** Nomi 不需要雲端帳號或中轉服務。跨裝置使用時，請設定[私人 HTTPS 連線](INSTALL.md#私人-https-連線)。你啟動的程式仍可能連線到各自的服務供應商。

下圖是選用的首頁任務輸入框和執行中的終端機。沒有安裝 AI 工具或 tmux 也能使用 Nomi。

<img src="screenshots/home-zh-TW.png" width="45%" alt="在首頁附加 CSS 檔案並輸入任務，也可以接手下方的工作階段"> <img src="screenshots/terminal-zh-TW.png" width="45%" alt="手機終端機已選取文字檔，等待上傳並插入路徑">

### 開啟第一個終端機

在 Linux 主機上使用 rustup 安裝 Rust 穩定版（1.101 或更新版本）。進入原始碼目錄，以一般帳號執行：

```sh
cargo +stable build --release --locked
./target/release/nomi
```

網頁介面已內建在 Rust 執行檔中。如果已有 Linux x86-64 安裝包，可以直接[驗證並解壓縮](INSTALL.md#繁體中文)，不用自行建置。

- **在同一台電腦使用**：開啟 Nomi 顯示的完整連結，包含 `#` 後面的密鑰。請勿分享，獲准連線的人可以你的身分執行指令。
- **在手機或另一台電腦使用**：設定[有身分驗證的私人 HTTPS 連線](INSTALL.md#私人-https-連線)，再開啟該私人網址。這個模式由代理控制存取，不需要 `#` 密鑰。不要直接對外開放 HTTP 連接埠。

選擇「開啟終端機」，執行 `pwd`，再按返回箭頭。點選原本的工作階段，就能再次看到剛才的輸出。

### 從首頁開始任務或加入附件

截圖中的任務輸入框需要另外啟用。如果已安裝 `omp`，請在 `.env.local` 設定 `NOMI_TASK_AGENT=omp`，再執行 `./serve.sh`。也可以指定能讀取 `@/路徑/任務.md` 引數的互動式程式。按「開始任務」會開啟新的工作階段，傳入任務文字與附件路徑。「開啟終端機」仍可獨立使用。

按「＋」選檔或拍照。使用電腦時，可拖放檔案或按 Ctrl+V 貼上截圖。送出前可以預覽及移除附件。在終端機選好附件後，按「上傳並插入路徑」或 Enter 就會上傳檔案並貼入路徑。確認指令後，再按一次 Enter 才會執行。

詳見[檔案限制與保留期限](INSTALL.md#檔案與任務)。

### 管理執行中的工作階段

- 可選擇現有目錄或使用啟動目錄。起始目錄不是沙箱。
- 工作摘要取自終端機標題，並非 AI 生成。你可以在瀏覽器自行編輯。
- 要結束單一終端機，請先儲存工作，再按該列的「⋮」→「結束工作階段」→「確認結束」。這個終端機會在所有裝置上關閉。
- 若要顯示本機預設 tmux 伺服器的現有窗格，請在 `.env.local` 設定 `NOMI_TMUX=true`，再執行 `./serve.sh`。所有獲准連線的人都能操作這些窗格。新工作階段仍使用 Linux 原生虛擬終端機。
- Nomi 無法直接接管任意 SSH 終端機，也無法在主機重新啟動後復原執行中的程式。

### 打包發行版本

打包時，穩定版工具鏈必須是 **Rust 1.101.0**，因為授權校驗只對應此版本。先執行 `rustup target add --toolchain stable x86_64-unknown-linux-musl` 和 `cargo +stable fetch --locked`。在備有 Python 3.11 以上、GNU tar 和 gzip 的 Linux 執行 `./packaging/release.sh`。腳本會使用已快取的套件離線建置，在 `target/dist/` 產生執行檔與原始碼兩份獨立壓縮包及 SHA-256 校驗碼。請先檢查內容再發行。腳本不會對外發布、推送或包含 Git 歷史。不要分享工作目錄或 `.env.local`。

[MIT license](LICENSE) · [Third-party notices / 第三方授權聲明](THIRD-PARTY-NOTICES.txt)
