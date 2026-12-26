# Nomi TerMan

[English](#english) · [繁體中文](#繁體中文) · [v0.1.0](https://github.com/TeaBay/NomiTerMan/releases/tag/v0.1.0)

## English

**Control multiple Linux terminals from one browser page.** Start a coding agent in one terminal and run tests in another. Close the tab, leave your desk, then pick up the same sessions on your phone.

[Download for Linux x86-64](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz) · [SHA-256](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz.sha256) · [Connect a phone or PC](#connect-another-device)

<img src="screenshots/home-en.png" width="45%" alt="Start a task with a CSS attachment or resume one of two live sessions"> <img src="screenshots/terminal-en.png" width="45%" alt="Mobile terminal with a text file ready to upload and insert">

*Session list with the optional task box enabled (left) and a live terminal ready to upload a file (right).*

### Why use Nomi?

- Find a running session by its program, folder, or title. Closing the browser leaves it running on your Linux PC or VPS.
- Use your shell or an installed CLI such as OMP, Claude Code, or Codex. Answer prompts and type slash commands directly, without registering them with a chat bot.
- Take a photo on your phone or paste a screenshot on your computer. Nomi can insert the uploaded file's Linux path into your command.

### Open your first terminal

On the Linux host, check that `uname -m` prints `x86_64`. Save the [kit](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz) and its [checksum](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz.sha256) in the same new folder. Run these commands there as a regular user. No compiler or Nomi account required.

```sh
sha256sum -c nomi-0.1.0-linux-x86_64.tar.gz.sha256 &&
tar -xzf nomi-0.1.0-linux-x86_64.tar.gz &&
cd nomi-0.1.0-linux-x86_64
```

If verification or extraction fails, stop. Otherwise, choose where to connect:

- **On this Linux computer**, run `./serve.sh` and keep the window open. Open the full printed link, including the secret after `#`. Choose **Open terminal** and run `pwd`. Close the tab and reopen the original link to resume.
- **On another device**, set up private access below. Don't copy the local link to your phone.

### Connect another device

For a VPS, Android phone, or Windows PC, we recommend [Tailscale Serve](INSTALL.md#tailscale-serve). After setup, connect to Tailscale and open the private HTTPS address in your browser. Bookmark it for next time. If you already run a [private HTTPS proxy](INSTALL.md#custom-https-proxy), you can use that instead.

### Optional features

**Open terminal** works without an AI agent. To get the **Start task** box shown above, [configure a compatible agent](INSTALL.md#start-tasks-from-the-home-page). You can also [include existing tmux panes](INSTALL.md#settings). New terminals don't require tmux.

### Security and limits

- Anyone with access can run commands as your Linux user. Keep local links secret and never expose the HTTP port directly.
- Uploads go to your host. Programs you run may send data to their providers.
- Nomi lists its own live terminals and any tmux panes you enable. It can't take over arbitrary SSH terminals or recover running programs after a host reboot.

[Installation guide](INSTALL.md#english) · [Files and tasks](INSTALL.md#files-and-tasks) · [Troubleshooting](INSTALL.md#troubleshooting) · [Build from source](INSTALL.md#build-from-source) · [MIT license](LICENSE)

## 繁體中文

**用同一個網頁操作多個 Linux 終端機。** 在電腦上開兩個終端機，一個讓 AI 助理改程式，另一個跑測試。關掉分頁出門後，用手機就能查看測試結果，再回到原本的工作階段回答助理的問題。

[下載 Linux x86-64 安裝包](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz) · [SHA-256 校驗檔](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz.sha256) · [手機或電腦連線](#用其他裝置連線)

<img src="screenshots/home-zh-TW.png" width="45%" alt="在首頁附加 CSS 檔案並輸入任務，也可以接手下方的工作階段"> <img src="screenshots/terminal-zh-TW.png" width="45%" alt="手機終端機已選取文字檔，等待上傳並插入路徑">

*左圖是已啟用任務輸入框的工作階段清單。右圖是正在使用的終端機，已選好要上傳的檔案。*

### 為什麼用 Nomi？

- 依照程式、目錄或標題找到工作階段。關掉瀏覽器後，程式仍在你的 Linux 電腦或 VPS 上執行。
- 直接操作一般 shell 或已安裝的 OMP、Claude Code、Codex 等工具。可以回覆提示、輸入斜線指令，不必向聊天機器人註冊指令。
- 用手機拍照，或在電腦貼上截圖。Nomi 可以把上傳後的 Linux 檔案路徑插入指令。

### 開啟第一個終端機

在 Linux 主機執行 `uname -m`，確認顯示 `x86_64`。把[安裝包](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz)和 [SHA-256 校驗檔](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz.sha256)放在同一個新目錄。進入該目錄，以一般帳號執行以下指令。不用自行編譯或註冊 Nomi 帳號。

```sh
sha256sum -c nomi-0.1.0-linux-x86_64.tar.gz.sha256 &&
tar -xzf nomi-0.1.0-linux-x86_64.tar.gz &&
cd nomi-0.1.0-linux-x86_64
```

如果校驗或解壓縮失敗，請停止。成功後，依照使用裝置選擇下一步：

- **同一台 Linux 電腦**：執行 `./serve.sh` 並保留視窗。開啟畫面顯示的完整連結，包含 `#` 和後面的密鑰。按「開啟終端機」並執行 `pwd`。關掉分頁再開啟原本的完整連結，就能接手同一個工作階段。
- **其他裝置**：先依照下方指引設定私人連線，不要把本機連結傳到手機。

### 用其他裝置連線

如果主機是 VPS，或你想用 Android 手機、Windows 電腦操作，建議使用 [Tailscale Serve](INSTALL.md#使用-tailscale-serve)。設定完成後，連上 Tailscale，用瀏覽器開啟私人 HTTPS 網址，再加入書籤。已有[私人 HTTPS 代理](INSTALL.md#自訂-https-代理)也可以直接使用，不需要額外安裝 Tailscale。

### 選用功能

「開啟終端機」不需要 AI 助理。想使用截圖中的「開始任務」，請先[設定相容的助理](INSTALL.md#從首頁開始任務)。你也可以[顯示現有的 tmux 窗格](INSTALL.md#進階設定)。開啟新終端機不需要 tmux。

### 安全與限制

- 獲准連線的人可以你的 Linux 帳號執行指令。不要分享本機連結，也不要直接對外開放 HTTP 連接埠。
- 上傳的檔案存放在你的主機，執行的程式仍可能把資料傳給各自的服務供應商。
- 清單只顯示從 Nomi 啟動的終端機，以及你選擇顯示的 tmux 窗格。Nomi 無法接管任意 SSH 終端機，也無法在主機重新開機後還原執行中的程式。

[安裝指引](INSTALL.md#繁體中文) · [檔案與任務](INSTALL.md#檔案與任務) · [疑難排解](INSTALL.md#疑難排解) · [從原始碼建置](INSTALL.md#從原始碼建置) · [MIT 授權](LICENSE)

[Third-party notices / 第三方授權聲明](THIRD-PARTY-NOTICES.txt)
