# Nomi TerMan

[English](#english) · [繁體中文](#繁體中文) · [Setup guide / 安裝指引](INSTALL.md)

## English

**Control multiple Linux terminals from one browser page.** Start a coding agent in one terminal and run tests in another. Close the tab, leave your desk, then open the same private site on your phone. Check the test results and answer the agent in the original session.

Nomi runs on your Linux PC or VPS. Your Windows computer or Android phone only needs a browser and a way to reach the host privately. You don't need a Nomi account, tmux, or an AI subscription.

[Try it on Linux](#open-your-first-terminal) · [Connect a phone or PC](INSTALL.md#tailscale-serve) · [Advanced settings](INSTALL.md#settings)

<img src="screenshots/home-en.png" width="45%" alt="Start a task with a CSS attachment or resume one of two live sessions"> <img src="screenshots/terminal-en.png" width="45%" alt="Mobile terminal with a text file ready to upload and insert">

*Left: session list with the optional task box enabled. Right: a live terminal with a file ready to upload.*

### Is Nomi a good fit?

- **Switch tasks without reconnecting.** Pick a session by program, folder, or title. Closing the browser leaves the programs running on Linux.
- **Use the actual terminal.** Run the CLI tools you already have, including OMP, Claude Code, or Codex. Enter slash commands and respond to prompts without registering commands with a chat bot.
- **Send a file from your device.** Take a photo, paste a screenshot, or drop a file. Nomi can insert the uploaded file's Linux path into your command. Review it before pressing Enter.

**Know the limits:** Nomi lists terminals started in Nomi and, optionally, [existing tmux panes](INSTALL.md#settings). It can't take over an arbitrary SSH terminal or restore running programs after a Linux reboot. Everyone with access can run commands as your Linux user. Use it only with devices you trust.

### Open your first terminal

On Linux, install a C linker. Install stable Rust 1.101 or newer via [rustup](https://rustup.rs/). From a fresh copy of the source folder, run as a regular user:

```sh
cargo +stable build --release --locked
./serve.sh
```

Open the full link printed in that window **on the same computer**. Keep the secret after `#` private. Choose **Open terminal**, run `pwd`, close the tab, then reopen the original link and select the same session. The output should still be there.

**Using a VPS or switching devices?** Skip the local link. Set up [Tailscale Serve](INSTALL.md#tailscale-serve) or [your own private HTTPS proxy](INSTALL.md#custom-https-proxy). Bookmark the private HTTPS address. Never expose the HTTP port directly.

### Why don't I see the task box?

**Open terminal** works without an agent. To get **Start task** as shown above, [configure a compatible agent](INSTALL.md#start-tasks-from-the-home-page). Nomi stores uploads on your Linux host. Programs you run may send data to their providers.

[Binary kit](INSTALL.md#binary-kit) · [Manage sessions](INSTALL.md#manage-sessions) · [File limits and retention](INSTALL.md#files-and-tasks) · [Package a release](INSTALL.md#package-a-release)

## 繁體中文

**用同一個網頁操作多個 Linux 終端機。** 在電腦上開兩個終端機，一個讓 AI 助理改程式，另一個跑測試。關掉分頁出門後，用手機開啟同一個私人網站，就能先看測試結果，再回到原本的工作階段回答助理的問題。

Nomi 在你的 Linux 電腦或 VPS 上執行。Windows 電腦或 Android 手機只要有瀏覽器，並能透過私人連線存取主機即可。不需要註冊 Nomi 帳號、安裝 tmux 或訂閱 AI 服務。

[在 Linux 試用](#開啟第一個終端機) · [用手機或其他電腦連線](INSTALL.md#使用-tailscale-serve) · [進階設定](INSTALL.md#進階設定)

<img src="screenshots/home-zh-TW.png" width="45%" alt="在首頁附加 CSS 檔案並輸入任務，也可以接手下方的工作階段"> <img src="screenshots/terminal-zh-TW.png" width="45%" alt="手機終端機已選取文字檔，等待上傳並插入路徑">

*左圖：工作階段清單，已開啟預設隱藏的任務輸入框。右圖：正在使用的終端機，已選好要上傳的檔案。*

### Nomi 適合我嗎？

- **切換工作不用重新連線。** 依照程式、目錄或標題找到工作階段，點一下就能接手。關掉分頁，程式仍在 Linux 主機上執行。
- **直接操作終端機。** 沿用已安裝的 OMP、Claude Code、Codex 等命令列工具。可以直接輸入斜線指令、回覆提示，不必向聊天機器人註冊指令。
- **從手邊的裝置傳檔。** 用手機拍照、在電腦貼上截圖或拖放檔案。Nomi 可以把上傳後的 Linux 路徑插入指令，確認後再按 Enter 執行。

**使用前先確認限制：** 清單只顯示從 Nomi 啟動的終端機，也可選擇加入[現有的 tmux 窗格](INSTALL.md#進階設定)。Nomi 無法接管任意 SSH 終端機，主機重新開機後也無法還原執行中的程式。獲准連線的人可以你的 Linux 帳號執行指令，只應開放給可信任的裝置。

### 開啟第一個終端機

在 Linux 上準備好原始碼、C 連結器，並用 [rustup](https://rustup.rs/) 安裝 Rust 穩定版（1.101 或更新版本）。進入剛下載的原始碼目錄，以一般帳號執行：

```sh
cargo +stable build --release --locked
./serve.sh
```

在**同一台電腦**開啟視窗顯示的完整連結，請勿分享 `#` 後面的密鑰。按「開啟終端機」並執行 `pwd`。關掉分頁，再次開啟原本的完整連結，點選同一個工作階段，就能看到剛才的輸出。

**使用 VPS 或其他裝置？** 不必開啟本機連結。請設定 [Tailscale Serve](INSTALL.md#使用-tailscale-serve) 或[自訂私人 HTTPS 代理](INSTALL.md#自訂-https-代理)，再把私人 HTTPS 網址加入書籤。不要直接對外開放 HTTP 連接埠。

### 為什麼我的首頁沒有任務輸入框？

「開啟終端機」不需要 AI 助理。要使用截圖中的「開始任務」，請先[設定相容的助理](INSTALL.md#從首頁開始任務)。上傳的檔案存放在你的 Linux 主機，執行的程式仍可能把資料傳給各自的服務供應商。

[安裝包](INSTALL.md#使用安裝包) · [管理工作階段](INSTALL.md#管理工作階段) · [檔案限制與保留期限](INSTALL.md#檔案與任務) · [打包發行版本](INSTALL.md#打包發行版本)

[MIT license](LICENSE) · [Third-party notices / 第三方授權聲明](THIRD-PARTY-NOTICES.txt)
