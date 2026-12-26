# Install and use Nomi TerMan · 安裝與使用 Nomi TerMan

[English](#english) · [繁體中文](#繁體中文) · [README](README.md)

## English

### Start here

Install Nomi on **the Linux machine that runs your programs**. Android and Windows are browser clients. There's no Nomi app to install on them.

If you already unpacked the kit or built Nomi, [choose how to connect](#choose-how-to-connect). Otherwise, start with the kit below or [build from source](#build-from-source).

### Binary kit

1. On the Linux host, run `uname -m`. This kit requires `x86_64`.
2. Download the [v0.1.0 Linux kit](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz) and its [SHA-256 checksum](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz.sha256) from the [official release](https://github.com/TeaBay/NomiTerMan/releases/tag/v0.1.0). Save both files in a new folder on the host. Don't use GitHub's automatic **Source code** archives for these steps.
3. Open a terminal in that folder. Run these commands as a regular user:

```sh
sha256sum -c nomi-0.1.0-linux-x86_64.tar.gz.sha256 &&
tar -xzf nomi-0.1.0-linux-x86_64.tar.gz &&
cd nomi-0.1.0-linux-x86_64
```

Look for `OK` next to the archive name. If verification or extraction fails, stop. The checksum detects file changes but doesn't establish who published the file.

### Choose how to connect

Run `./serve.sh` from the Nomi folder when instructed. It starts Nomi with your settings, not Tailscale. Never run Nomi with `sudo`.

- [Same Linux computer](#local-access): open the link Nomi prints. No Tailscale or proxy needed.
- [Phone, Windows PC, or a VPS without a desktop](#tailscale-serve): set up Tailscale Serve first, then bookmark the private address.
- [Custom HTTPS proxy](#custom-https-proxy): use this instead of Tailscale if you manage your own private access.

[Sessions](#manage-sessions) · [Tasks](#start-tasks-from-the-home-page) · [Uploads](#files-and-tasks) · [Settings](#settings) · [Troubleshooting](#troubleshooting) · [Upgrades](#upgrading)

### Local access

With a fresh install, leave `NOMI_ORIGIN` unset. Run `./serve.sh` and keep its window open. Nomi listens on `127.0.0.1:8453`. Open the full printed link on the **same computer**, including `#` and the key. Choose **Open terminal**, run `pwd`, and return to the list. Select the same session to see your output again.

**Why the key?** Another account on this computer could reach the same port. The key lets your browser control the terminal. Nomi removes it from the address bar but may keep it in the tab's session storage. Reloading does not sign you out. Restart Nomi to invalidate the local key. Don't share the link in screenshots, clipboards, or messages.

### Private HTTPS

Choose **one** method. Setting `NOMI_ORIGIN` tells Nomi to rely on the proxy for access control instead of the local `#` key. Installing Tailscale alone does not switch modes. **Anyone allowed through can run commands as your Linux user.** Never expose Nomi's HTTP port to the internet.

#### Tailscale Serve

Recommended for your own devices. [Serve](https://tailscale.com/docs/features/tailscale-serve) gives you a private address to bookmark. **Do not use Funnel.** It makes the site public.

1. **Connect the Linux host.** Follow the [Linux installation guide](https://tailscale.com/docs/install/linux) for your distribution. Run `sudo tailscale up` and open the sign-in link. Skip this step if already connected.
2. **Connect your other device.** Install Tailscale on [Android](https://tailscale.com/docs/install/android) or [Windows](https://tailscale.com/docs/install/windows). Sign in to the same Tailscale network. On Android, allow the VPN connection. Run `tailscale status` on Linux to check that both devices appear.
3. **Check who can connect.** On a shared network, [restrict access](https://tailscale.com/docs/features/access-control) to TCP port `8453` on this host to your trusted devices before continuing. Check shared devices too. A [public certificate log](https://tailscale.com/docs/how-to/set-up-https-certificates) will show the host's full DNS name, not your terminal contents. Rename the device first if the name is sensitive.
4. **Check port `8453`.** Tailscale Serve and Nomi use the same port number on different addresses. If you started Nomi, stop it with Ctrl+C in its window. Check `sudo tailscale serve status` for an existing route on `8453` and `ss -ltn 'sport = :8453'` for a local listener. If either is in use, stop here to avoid forwarding another service or overwriting its route.
5. **Create the private address.** Run the commands below on Linux. If prompted, follow the link to enable HTTPS for Serve. Check that the output says `Available within your tailnet`.

```sh
sudo tailscale serve --bg --https=8453 http://127.0.0.1:8453
sudo tailscale serve status
```

**6. Save the private URL in `.env.local`.** In the folder containing `serve.sh`, run `install -m 600 .env .env.local` **only if `.env.local` does not exist**. Edit `.env.local` as your regular user. Replace the commented `NOMI_ORIGIN` line with your browser URL, without a leading `#`. Copy it from Serve, not the `127.0.0.1` address. Keep `:8453` and remove the final `/`.

```dotenv
NOMI_ORIGIN=https://my-pc.example.ts.net:8453
```

**7. Start Nomi.** Run `./serve.sh` without `sudo` and leave it running. On your connected phone or computer, open the HTTPS address, choose **Open terminal** and run `pwd`. Bookmark this address. Next time, connect to Tailscale and open the bookmark.

**Turn off remote access:** Run `sudo tailscale serve --bg --https=8453 off` on Linux. Check `sudo tailscale serve status` to confirm the route is gone. The `--bg` route otherwise survives a reboot, but it does not start Nomi. To return to local use, stop Nomi, put `#` before `NOMI_ORIGIN` in `.env.local`, then run `./serve.sh` and open the new local link.

#### Custom HTTPS proxy

Advanced alternative to Tailscale. [Create `.env.local`](#settings) before you start. Use a dedicated private HTTPS site with authentication and authorization on **every** request, including `/api` and `/upload`.

- Forward `/` to `http://127.0.0.1:8453` on the same host. The proxy connection must come from UID 0; run Nomi TerMan as a regular user.
- For `NOMI_ORIGIN=https://terminal.example.org:8453`, bind the proxy to its private address, not all interfaces. Reject unexpected incoming hosts, overwrite `X-Forwarded-Host` with `terminal.example.org:8453`, and set `Host` to that value or `127.0.0.1:8453`. Adjust ports as needed. Preserve `Origin`, `X-Nomi`, and `X-Nomi-Ext`. Remove `Forwarded`. Omit `X-Forwarded-Proto` or set it once to `https`. Do not log keys, input or output.
- In `.env.local`, enter the exact HTTPS origin, lowercase host, no path, trailing slash or default `:443`. Restart `./serve.sh` and open the private site.

### Manage sessions

Use a trusted browser. Extensions can read terminal output and keystrokes.

1. Choose English or 繁體中文. Leave the folder blank to use the launch directory or choose an existing absolute path, relative folder or `~`. Open a terminal, type `pwd` and press Enter.
2. Return to the list with the back arrow. Select a row to resume. If the folder is already in use, you can resume or open another session. If tmux is unavailable, check existing work yourself. Nomi cannot warn you about duplicate work in panes it did not find.
3. A task summary comes from the program's window title or tmux pane title when available. Use the edit control in the terminal bar to override it in this browser only. Clear the edit to restore the automatic title. Avoid sensitive text: local labels persist in browser storage until removed. A title is not proof of the program's identity.

Closing the tab or going back to the list leaves sessions running. To exit normally, quit the program or type `exit` at the shell prompt.

To force a terminal to close, save your work first. Choose **⋮** on its row, then **End session**. Check the identifier and folder before choosing **Confirm end**. **Cancel** leaves the terminal running. Closing affects all devices viewing that terminal. For tmux, this removes the selected pane, including any linked views. Removing the last pane closes its window. Programs that run independently of the terminal may continue.

Ctrl+C in the server window stops the web listener. Restart with the same Linux user, runtime directory and port. For local access, open the new link. For private HTTPS, keep the same address and manage access through the proxy. Rebooting Linux ends terminal processes. Only live sessions are listed, not saved chat transcripts.

### Start tasks from the home page

**Open terminal** starts your shell or the program set by `NOMI_AGENT`. **Start task** appears only when `NOMI_TASK_AGENT` is set. Leave `NOMI_AGENT` unset to keep a normal shell alongside the task box.

For example, if you already have `omp` installed, uncomment `NOMI_TASK_AGENT=omp` in [your private settings](#settings) and restart `./serve.sh`. Other interactive tools must accept an `@/absolute/file.md` argument to use this button. You can still run tools that don't support it in a terminal.

### Files and tasks

Use **+** to choose files, select photos or take a photo on a supported phone. You can also drop files or paste a screenshot with Ctrl+V. Select a card to see image previews or file details. Remove unwanted items before uploading. Limit: 8 files per selection, 25 MiB each.

- In a terminal with pending attachments, **Upload & insert paths** or Enter uploads the files and inserts their paths at the cursor. Remove unwanted files before pressing Enter. Check the line, then press Enter again to submit it. A remote shell or container needs access to the same files.
- With `NOMI_TASK_AGENT` set, type a task on the home page, optionally attach files and choose **Start task**. Enter sends; Shift+Enter adds a line. The folder field applies to both buttons. **Open terminal** still launches the normal program. Resuming another session does not send it your draft.
- The private task file contains your text and uploaded paths, not the original file contents. The worker removes the task file when the session ends normally. For `omp`, the launcher requests a fresh session ID.
- Uploads go to `/upload` on the same private site. Nomi sends the original bytes, including embedded metadata such as photo locations. On the home page, uploads finish before the folder conflict prompt. Protect it like `/api`; allow a 25 MiB body and up to 180 seconds per file. Nomi uses a private `/tmp/nomi-uploads-<uid>/` directory with random names. The next upload removes eligible files older than 24 hours. Storage is limited to 512 files and 512 MiB per Linux user. Completed transfers remain even if you cancel a launch. Move files you need to keep. Nomi has no download endpoint. The agent you run may send data to its own provider.

### Settings

[See examples for every option in `.env`](.env). Keep that template unchanged. In the folder containing `serve.sh`, create your private file **only if it does not exist**:

```sh
install -m 600 .env .env.local
```

Uncomment only the lines you need in `.env.local`. Stop Nomi and restart with `./serve.sh`. If you build from source, the script finds `./target/release/nomi`. In the binary kit it uses `./nomi`.

Set one `KEY=value` per line. Do not use quotes, `~`, variable expansion, duplicate keys, unknown keys, or symlinks. Keep the file private, owned by your account with mode `600`. These are file settings, not exported environment variables.

`./nomi` uses built-in defaults unless given `--config PATH`. `./serve.sh` selects `--config PATH` first, then `.env.local` beside the script, then `.env`. Files are not merged. Errors do not cause fallback. With no file, built-in defaults apply. Each port has a separate native session list. If you change the local port, update the proxy target too.

| Key | Default | Meaning |
|---|---|---|
| `NOMI_PORT` | `8453` | 1–65535. `--port` wins. |
| `NOMI_WORKSPACE` | Launch directory | Existing absolute path; not a sandbox. |
| `NOMI_SHELL` | `$SHELL`, then `/bin/sh` | Executable name or absolute path, no arguments. |
| `NOMI_AGENT` | None | Program to launch instead of the shell. A command after `--` overrides both, e.g. `./serve.sh -- bash -i`. |
| `NOMI_TASK_AGENT` | None | Home task launcher, e.g. `omp`. Independent of the ordinary terminal. |
| `NOMI_SCROLLBACK` | `10000` | History lines, 0–10000. Zero disables retrieval. New native workers use the configured buffer; existing programs keep their own history. |
| `NOMI_TMUX` | `false` | Set `true` to include existing local tmux panes alongside native sessions. |
| `NOMI_ORIGIN` | None | Private HTTPS proxy only. Do not combine with `--proxy-origin`. |

**tmux is optional.** Only enable it if every permitted browser can be trusted with **all panes on your account's default tmux server**. The server must be reachable by the user running Nomi TerMan. This does not create a tmux session for new terminals or attach arbitrary SSH terminals. Closing the browser does not stop tmux. Existing panes retain their own size. If input is refused after a program changes, reconnect and check the screen before typing again; do not blindly resend commands.

### Troubleshooting

- **The page is blank or the controls don't respond.** Try an up-to-date Chrome, Edge, or Firefox with JavaScript enabled. The browser needs `Intl.Segmenter` and `AbortSignal.any`.
- **Access denied on this computer.** In local mode, open the full link printed at the last start, not the address left in the browser after it loads. The original link includes the key after `#`.
- **Can't connect from another device.** Check that Tailscale is connected, then run `sudo tailscale serve status` on Linux. Compare the HTTPS address with `NOMI_ORIGIN` in `.env.local`, including the port. Check access rules for that device. Don't use the local `127.0.0.1` address on a phone.
- **No task box.** [Set up a compatible agent](#start-tasks-from-the-home-page), then restart Nomi with `./serve.sh`.

### Upgrading

Save your work before upgrading. Unpack the new kit into a separate folder. If you use `.env.local`, copy it into the new folder with mode `600` and review it against the new template. Stop the old web listener before starting the new one. Use the same Linux user, runtime directory, and port to find live sessions. Refresh open tabs to load the new interface.

If **End session** doesn't work for a terminal started by an older worker, quit the program in that terminal or type `exit` at the shell prompt. Restarting Linux ends running sessions.

### Build from source

Skip this step if you downloaded the Linux kit. Install a C linker. Install stable Rust 1.101 or newer with [rustup](https://rustup.rs/). In the source directory containing `Cargo.toml`, run:

```sh
cargo +stable build --release --locked
```

Continue with [Choose how to connect](#choose-how-to-connect). To create distribution archives, see `packaging/README.md` in the source tree.

## 繁體中文

### 開始使用

把 Nomi 安裝在**實際執行程式的 Linux 主機**。Android 手機和 Windows 電腦只用來開啟網頁，不需要安裝 Nomi 應用程式。

已解壓縮或建置完成，請直接[選擇連線方式](#選擇連線方式)。第一次使用建議下載下方安裝包，也可以[從原始碼建置](#從原始碼建置)。

### 使用安裝包

1. 在 Linux 主機執行 `uname -m`。這個安裝包適用於 `x86_64`。
2. 從[正式發行頁面](https://github.com/TeaBay/NomiTerMan/releases/tag/v0.1.0)下載 [v0.1.0 Linux 安裝包](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz)和 [SHA-256 校驗檔](https://github.com/TeaBay/NomiTerMan/releases/download/v0.1.0/nomi-0.1.0-linux-x86_64.tar.gz.sha256)，存放在主機上的同一個新目錄。這裡用的是安裝包，不是 GitHub 自動產生的 **Source code** 壓縮檔。
3. 在該目錄開啟終端機，以一般帳號執行：

```sh
sha256sum -c nomi-0.1.0-linux-x86_64.tar.gz.sha256 &&
tar -xzf nomi-0.1.0-linux-x86_64.tar.gz &&
cd nomi-0.1.0-linux-x86_64
```

確認檔名旁顯示 `OK` 或校驗成功。若校驗或解壓縮失敗，請停止。校驗碼能檢查檔案有沒有變動，不能證明發布者的身分。

### 選擇連線方式

依照下方指引，在 Nomi 目錄執行 `./serve.sh`。這個腳本會讀取設定並啟動 Nomi，不會啟動 Tailscale。請用一般帳號執行 Nomi，不要加 `sudo`。

- [同一台 Linux 電腦](#本機使用)：開啟 Nomi 顯示的連結，不需要 Tailscale 或代理。
- [手機、Windows 電腦或沒有桌面的 VPS](#使用-tailscale-serve)：先設定 Tailscale Serve，再把私人網址加入書籤。
- [自訂 HTTPS 代理](#自訂-https-代理)：適合自行管理存取權限的使用者，不需要再裝 Tailscale。

[工作階段](#管理工作階段) · [任務](#從首頁開始任務) · [上傳檔案](#檔案與任務) · [設定](#進階設定) · [疑難排解](#疑難排解) · [升級](#升級指引)

### 本機使用

第一次使用時，不要設定 `NOMI_ORIGIN`。執行 `./serve.sh`，保留這個視窗。Nomi 會監聽 `127.0.0.1:8453`。在**同一台電腦**開啟畫面顯示的完整連結，包含 `#` 和後面的密鑰。按「開啟終端機」，執行 `pwd`，返回清單後再點選原本的工作階段，就能看到剛才的輸出。

**為什麼需要密鑰？** 同一台電腦上的其他帳號也能連到這個連接埠，所以瀏覽器需要密鑰才能操作終端機。網頁會從網址列移除密鑰，但可能在分頁的工作階段儲存空間保留一份。重新整理不代表登出。若要讓本機密鑰失效，請重新啟動 Nomi。不要透過截圖、共享剪貼簿或訊息分享連結。

### 私人 HTTPS 連線

跨裝置使用時，以下兩種方式擇一即可。設定 `NOMI_ORIGIN` 後，Nomi 就會改由代理控制存取，不再使用本機的 `#` 密鑰。只安裝 Tailscale 不會自動切換模式。**獲准連線的人可以你的 Linux 帳號執行指令。** 不要直接對外開放 Nomi 的 HTTP 連接埠。

#### 使用 Tailscale Serve

自己的手機或電腦建議用 [Tailscale Serve](https://tailscale.com/docs/features/tailscale-serve)。設定一次後，把私人網址加入書籤即可。**不要使用 Funnel，否則網站會對外公開。**

1. **讓 Linux 主機連上 Tailscale。** 依照[官方 Linux 安裝指引](https://tailscale.com/docs/install/linux)選擇適合的安裝方式。執行 `sudo tailscale up`，開啟顯示的連結並登入。已連線可跳過。
2. **連接手機或電腦。** 在 [Android](https://tailscale.com/docs/install/android) 或 [Windows](https://tailscale.com/docs/install/windows) 安裝 Tailscale，登入同一個 Tailscale 網路。Android 會要求允許 VPN 連線。在 Linux 執行 `tailscale status`，確認清單上有兩台裝置。
3. **確認誰能連線。** 如果與其他人共用網路，請先[設定存取權限](https://tailscale.com/docs/features/access-control)，只允許可信任的裝置連上這台主機的 TCP `8453`，也要檢查裝置分享設定。申請 HTTPS 憑證時，主機的完整網域名稱會列入[公開憑證紀錄](https://tailscale.com/docs/how-to/set-up-https-certificates)，終端機內容不會。如果裝置名稱含有私人資訊，請先改名。
4. **檢查連接埠 `8453`。** Tailscale Serve 和 Nomi 使用不同的位址，所以可以用同一個連接埠號碼。如果已啟動 Nomi，請在該視窗按 Ctrl+C 停止網頁服務。執行 `sudo tailscale serve status` 確認 `8453` 沒有轉送設定，再用 `ss -ltn 'sport = :8453'` 確認本機沒有程式正在監聽這個連接埠。如果已在使用，請先停在這一步，避免轉送其他服務或覆蓋現有設定。
5. **建立私人網址。** 在 Linux 執行以下指令。如果出現提示，請開啟連結，為 Serve 啟用 HTTPS。確認畫面顯示 `Available within your tailnet`。

```sh
sudo tailscale serve --bg --https=8453 http://127.0.0.1:8453
sudo tailscale serve status
```

**6. 把私人網址填入 `.env.local`。** 進入 `serve.sh` 所在目錄。**只有在 `.env.local` 不存在時**才執行 `install -m 600 .env .env.local`。以一般帳號編輯 `.env.local`，移除 `NOMI_ORIGIN` 前面的 `#`，填入你會在瀏覽器開啟的網址。請複製 Serve 顯示的 HTTPS 網址，不要填 `127.0.0.1`。保留 `:8453`，移除結尾的 `/`。`NOMI_ORIGIN` 只設定一次。

```dotenv
NOMI_ORIGIN=https://my-pc.example.ts.net:8453
```

**7. 啟動 Nomi。** 以一般帳號執行 `./serve.sh`，不要加 `sudo`，並保留視窗。在已連線的手機或電腦開啟私人 HTTPS 網址，按「開啟終端機」，執行 `pwd`。把網址加入書籤，下次連上 Tailscale 後直接開啟即可。

**停止跨裝置存取**：在 Linux 執行 `sudo tailscale serve --bg --https=8453 off`，再用 `sudo tailscale serve status` 確認轉送設定已移除。未關閉前，`--bg` 會讓轉送設定在重新開機後恢復，但不會替你啟動 Nomi。若要改回本機模式，請停止 Nomi，在 `.env.local` 的 `NOMI_ORIGIN` 行首加上 `#`，再執行 `./serve.sh`，開啟新的本機連結。

#### 自訂 HTTPS 代理

這是不用 Tailscale 的進階方式。請先[建立 `.env.local`](#進階設定)。請使用獨立的私人 HTTPS 網站，驗證每個請求的身分和權限，包括 `/api` 和 `/upload`。

- 在同一台主機上將 `/` 轉送到 `http://127.0.0.1:8453`。連入的代理程序必須是 UID 0，Nomi TerMan 本身請以一般帳號執行。
- 以 `NOMI_ORIGIN=https://terminal.example.org:8453` 為例，代理只應監聽自己的私人位址，不要監聽所有網路介面。拒絕不符的主機名稱，將 `X-Forwarded-Host` 覆寫為 `terminal.example.org:8453`。`Host` 必須等於該值或 `127.0.0.1:8453`。請自行調整連接埠。保留 `Origin`、`X-Nomi` 及 `X-Nomi-Ext`，移除 `Forwarded`，省略 `X-Forwarded-Proto` 或只設一次 `https`。不要記錄密鑰或終端機輸出入。
- 在 `.env.local` 填寫完整 HTTPS 來源。主機名稱使用小寫，不加路徑、結尾斜線或預設的 `:443`。用 `./serve.sh` 重新啟動，再開啟私人網站。

### 管理工作階段

請使用可信任的瀏覽器。擴充功能可能讀取終端機內容和按鍵。

1. 選擇繁體中文或 English。起始目錄留空，或輸入現有的絕對路徑、相對目錄或 `~`。開啟終端機，輸入 `pwd` 並按 Enter。
2. 用返回箭頭回到清單，點選一列即可接手。若目錄已有工作階段，可選擇接手或另開。無法連線到 tmux 時，Nomi 不會針對未列出的窗格提醒你重複開啟。清單不完整時，請先確認是否已有相同的工作。
3. 工作摘要取自程式的視窗標題或 tmux 窗格標題。若沒有合適的標題，可透過終端機上方的編輯按鈕自行填寫。清空即可恢復自動摘要。手動摘要只保存在這個瀏覽器，直到自行刪除。請勿填寫敏感資料，也不要把標題當作程式身分的證明。

關閉分頁或返回清單不會結束工作。要正常退出，請使用程式的離開指令，或在 shell 提示符號後輸入 `exit`。

要強制關閉單一終端機，請先儲存工作。按該列的「⋮」，選擇「結束工作階段」，核對編號與目錄後再按「確認結束」。按「取消」會保留工作階段。這個終端機會在所有裝置上關閉。若是 tmux，會移除選定的窗格，包含其他地方連結的同一個窗格。移除最後一個窗格時，該視窗也會關閉。獨立於終端機執行的程式可能繼續運作。

在啟動服務的視窗按 Ctrl+C 只會停止網頁服務。以相同帳號、執行階段目錄和連接埠重新啟動後，本機使用者請開啟新連結。私人 HTTPS 網址不變，存取權限仍由代理管理。重新啟動 Linux 會結束終端機程序。首頁只列出仍在執行的工作階段，不是過去的對話紀錄。

### 從首頁開始任務

「開啟終端機」會啟動一般 shell，或你用 `NOMI_AGENT` 指定的程式。「開始任務」只在設定 `NOMI_TASK_AGENT` 後才會出現。想保留一般終端機並啟用任務輸入框，只要設定後者。

例如，已經安裝 `omp` 的話，在[私人設定檔](#進階設定)中移除 `NOMI_TASK_AGENT=omp` 前面的 `#`，再用 `./serve.sh` 重新啟動。其他互動式工具需支援 `@/絕對路徑/檔名.md` 引數才能使用這個按鈕。不支援的工具仍可從終端機直接啟動。

### 檔案與任務

按 **＋** 選檔、從相簿選圖或使用手機拍照。也可拖放檔案或按 Ctrl+V 貼上截圖。點選附件可預覽圖片或查看檔案資訊，送出前可以移除。每次最多 8 個檔案，每個上限 25 MiB。

- 終端機有待傳附件時，按「上傳並插入路徑」或 Enter 就會上傳檔案並將路徑貼到游標位置。請先移除不想上傳的檔案。確認指令後，再按一次 Enter 才會執行。遠端主機或容器必須能存取這些檔案。
- 設定 `NOMI_TASK_AGENT` 後，可在首頁輸入任務、選擇附件，再按「開始任務」。Enter 送出，Shift+Enter 換行。兩個按鈕都使用下方的起始目錄。「開啟終端機」仍會啟動一般程式。接手其他工作階段不會自動送出草稿。
- 私人任務檔包含文字和附件路徑，不含附件本身，工作階段正常結束時會刪除。使用 `omp` 時會指定新的工作階段識別碼。
- 附件只上傳至同一個網站的 `/upload`。Nomi 會傳送原始檔案，保留相片定位等內嵌資訊。從首頁開始任務時，附件會在出現目錄衝突提示前上傳。請比照 `/api` 設定存取控制，允許單檔 25 MiB 及最長 180 秒。檔案以隨機名稱存入私人目錄 `/tmp/nomi-uploads-<uid>/`，下次上傳時會清除符合條件且已超過 24 小時的檔案。每個 Linux 帳號上限 512 個檔案、共 512 MiB。取消啟動不會刪除已上傳的附件，需要長期保留請另存。Nomi 不提供下載端點。你啟動的 Agent 可能將資料傳給自己的服務供應商。

### 進階設定

[查看 `.env` 的所有設定範例](.env)。保留這份範本原樣。進入 `serve.sh` 所在目錄，**只有在 `.env.local` 不存在時**才執行以下指令，避免覆蓋私人設定：

```sh
install -m 600 .env .env.local
```

編輯 `.env.local`，只移除需要的設定前面的 `#`。停止 Nomi 後用 `./serve.sh` 重新啟動。腳本會在原始碼目錄使用 `./target/release/nomi`，在安裝包目錄使用 `./nomi`。

每行一組 `KEY=value`，不支援引號、`~`、變數展開、重複或未知欄位。檔案必須由你擁有、權限設為 `600`，不能是符號連結。這些欄位寫在檔案內，不是要匯出的環境變數。

`./nomi` 使用內建預設值，除非明確指定 `--config PATH`。`./serve.sh` 依序選用 `--config PATH`、腳本所在目錄的 `.env.local`、`.env`，都沒有才使用內建預設值。設定檔不合併，內容有誤會停止啟動。不同連接埠的原生工作階段清單各自獨立。如果更改本機連接埠，也要更新代理的轉送目標。

| 欄位 | 預設 | 用途 |
|---|---|---|
| `NOMI_PORT` | `8453` | 1–65535，`--port` 優先。 |
| `NOMI_WORKSPACE` | 啟動目錄 | 現有目錄的絕對路徑，不是沙箱。 |
| `NOMI_SHELL` | `$SHELL`，否則 `/bin/sh` | 執行檔名稱或絕對路徑，不加參數。 |
| `NOMI_AGENT` | 無 | 新工作階段直接啟動此程式，優先於 shell。命令列 `--` 後的程式優先於兩者，例如 `./serve.sh -- bash -i`。 |
| `NOMI_TASK_AGENT` | 無 | 首頁任務啟動程式，例如 `omp`，不影響一般終端機。 |
| `NOMI_SCROLLBACK` | `10000` | 可讀取的歷史行數，範圍 0–10000。0 表示不提供歷史。調整原生緩衝區只對新工作階段生效，不清除既有程式的紀錄。 |
| `NOMI_TMUX` | `false` | 設為 `true` 後，清單會同時列出現有 tmux 窗格及原生終端機。 |
| `NOMI_ORIGIN` | 無 | 僅適用於私人 HTTPS 代理。不能與 `--proxy-origin` 同時指定。 |

**tmux 不是必要條件。** 開啟後，獲准連線的人都能操作該 Linux 帳號預設 tmux 伺服器上的所有可用窗格。服務帳號必須能連到該伺服器。新工作階段仍使用原生終端機，不會建立 tmux 工作階段，也不會直接接手其他 SSH 終端機。關閉瀏覽器不會停止 tmux，原窗格保留原有尺寸。若切換前景程式後無法輸入，請重新連線並檢查畫面，避免重複送出指令。

### 疑難排解

- **頁面空白或按鈕沒有反應**：請改用最新版 Chrome、Edge 或 Firefox，並啟用 JavaScript。瀏覽器需支援 `Intl.Segmenter` 和 `AbortSignal.any`。
- **在本機看到「拒絕存取」**：請重新開啟最近一次啟動 Nomi 時顯示的完整連結，包含 `#` 和後面的密鑰。不要複製網頁載入後網址列留下的位址。
- **其他裝置無法連線**：確認 Tailscale 已連線，在 Linux 執行 `sudo tailscale serve status`。核對顯示的 HTTPS 網址與 `.env.local` 內的 `NOMI_ORIGIN`，包括連接埠。檢查該裝置的存取權限。不要在手機輸入主機的 `127.0.0.1` 位址。
- **首頁沒有任務輸入框**：請先[設定相容的助理](#從首頁開始任務)，再用 `./serve.sh` 重新啟動 Nomi。

### 升級指引

先儲存工作，再將新安裝包解壓縮到另一個目錄。若有私人設定檔 `.env.local`，請複製到新目錄，將權限設為 `600`，並對照新版範本檢查設定。停止舊版網頁服務，再啟動新版。使用相同的 Linux 帳號、執行階段目錄和連接埠，才能找到仍在執行的工作階段。重新整理已開啟的分頁以載入新版介面。

如果舊版背景程序不支援「結束工作階段」，請在該終端機內退出程式，或在 shell 提示符號後輸入 `exit`。重新啟動 Linux 會結束執行中的工作階段。

### 從原始碼建置

已下載 Linux 安裝包的使用者可以跳過。安裝 C 連結器，並用 [rustup](https://rustup.rs/) 安裝 Rust 穩定版（1.101 或更新版本）。進入包含 `Cargo.toml` 的原始碼目錄，執行：

```sh
cargo +stable build --release --locked
```

接著[選擇連線方式](#選擇連線方式)。若要製作發行包，請參閱原始碼目錄中的 `packaging/README.md`。
