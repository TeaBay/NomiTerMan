# Install and use Nomi TerMan · 安裝與使用 Nomi TerMan

[English](#english) · [繁體中文](#繁體中文) · [README](README.md)

## English

### 1. Verify and start

Run `uname -m` on the Linux host. This kit requires `x86_64`. Use a current Chrome, Edge or Firefox with JavaScript, `Intl.Segmenter` and `AbortSignal.any`. Android and Windows are browser clients, not server targets.

Put both files from a trusted source in a new writable folder `~/nomi-kit`. Run the following as your regular user, without `sudo`. Stop if the checksum does not say `OK`. A checksum detects changes but does not authenticate the publisher.

```sh
cd ~/nomi-kit
sha256sum -c nomi-0.1.0-linux-x86_64.tar.gz.sha256
tar -xzf nomi-0.1.0-linux-x86_64.tar.gz
cd nomi-0.1.0-linux-x86_64
./nomi
```

Keep this window open. The server listens only on `127.0.0.1:8453` by default. If busy, use `./nomi --port 8454`. Each port has its own native session list.

### 2. Open a terminal

1. Copy the entire printed local link, including `#` and everything after it, into a trusted browser on the same computer. Keep this secret out of screenshots, shared clipboards and messages. The page removes the key from the address bar but keeps it in the tab's session storage when available. Reloading the page does not sign you out. Restart the listener to revoke the key. Browser extensions can read terminal output and keystrokes.
2. Choose English or 繁體中文. Leave the folder blank to use the launch directory or choose an existing absolute path, relative folder or `~`. Open a terminal, type `pwd` and press Enter.
3. Return to the list with the back arrow. Select a row to resume. If the folder is already in use, you can resume or open another session. If tmux is unavailable, check existing work yourself. Nomi cannot warn you about duplicate work in panes it did not find.
4. A task summary comes from the program's window title or tmux pane title when available. Use the edit control in the terminal bar to override it in this browser only. Clear the edit to restore the automatic title. Avoid sensitive text: local labels persist in browser storage until removed. A title is not proof of the program's identity.

Closing the tab or going back to the list leaves sessions running. To exit normally, quit the program or type `exit` at the shell prompt.

To force a terminal to close, save your work first. Choose **⋮** on its row, then **End session**. Check the identifier and folder before choosing **Confirm end**. **Cancel** leaves the terminal running. Closing affects all devices viewing that terminal. For tmux, this removes the selected pane, including any linked views. Removing the last pane closes its window. Programs that run independently of the terminal may continue. If an older native worker does not support this action, quit the program from its terminal.

Ctrl+C in the server window stops the web listener. Restart with the same Linux user, runtime directory and port, then open the new link. The previous key expires. Rebooting Linux ends terminal processes. Only live sessions are listed, not saved chat transcripts.

### Files and tasks

Use **+** to choose files, select photos or take a photo on a supported phone. You can also drop files or paste a screenshot with Ctrl+V. Select a card to see image previews or file details. Remove unwanted items before uploading. Limit: 8 files per selection, 25 MiB each.

- In a terminal with pending attachments, **Upload & insert paths** or Enter uploads the files and inserts their paths at the cursor. Remove unwanted files before pressing Enter. Check the line, then press Enter again to submit it. A remote shell or container needs access to the same files.
- With `NOMI_TASK_AGENT` set, type a task on the home page, optionally attach files and choose **Start task**. Enter sends; Shift+Enter adds a line. The folder field applies to both buttons. **Open terminal** still launches the normal program. Resuming another session does not send it your draft.
- Use an interactive program that reads an initial `@/absolute/file.md` argument. The private task file contains your text and uploaded paths, not the original file contents. The worker removes the task file when the session ends normally. For `omp`, the launcher requests a fresh session ID.
- Uploads go to `/upload` on the same private site. Nomi sends the original bytes, including embedded metadata such as photo locations. On the home page, uploads finish before the folder conflict prompt. Protect it like `/api`; allow a 25 MiB body and up to 180 seconds per file. Nomi uses a private `/tmp/nomi-uploads-<uid>/` directory with random names. The next upload removes eligible files older than 24 hours. Storage is limited to 512 files and 512 MiB per Linux user. Completed transfers remain even if you cancel a launch. Move files you need to keep. Nomi has no download endpoint. The agent you run may send data to its own provider.

### 3. Optional settings

`./nomi` uses built-in defaults unless given `--config PATH`. `./serve.sh` selects `--config PATH` first, then `.env.local` beside the script, then `.env`. Files are not merged. Errors do not cause fallback. With no file, built-in defaults apply.

Leave `.env` as a public template. If you have no `.env.local`, run `install -m 600 .env .env.local`. Edit `.env.local`, uncomment the settings you need, then restart with `./serve.sh`. Use one `KEY=value` per line without quotes, `~` or variable expansion. No duplicates, symlinks or unknown keys. The file must belong to you and have private permissions. These are file keys, not exported environment variables.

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

### Private HTTPS

Skip for local use. Never expose the HTTP port directly. Use a dedicated private HTTPS site with authentication and authorization on **every** request, including `/api` and `/upload`. Proxy mode replaces the launch key with proxy access control: anyone admitted can control your Linux account and sessions.

- Forward `/` to `http://127.0.0.1:8453` on the same host. The proxy connection must come from UID 0; run Nomi TerMan as a regular user.
- For `NOMI_ORIGIN=https://terminal.example.org:8443`, reject unexpected incoming hosts, overwrite `X-Forwarded-Host` with `terminal.example.org:8443`, and set `Host` to that value or `127.0.0.1:8453`. Adjust ports as needed. Preserve `Origin`, `X-Nomi`, and `X-Nomi-Ext`. Remove `Forwarded`. Omit `X-Forwarded-Proto` or set it once to `https`. Do not log keys, input or output.
- In `.env.local`, enter the exact HTTPS origin, lowercase host, no path, trailing slash or default `:443`. Restart `./serve.sh` and open the private site. If upgrading, refresh old browser tabs to load the new client.

## 繁體中文

### 1. 驗證及啟動

在 Linux 主機執行 `uname -m`，確認結果為 `x86_64`。請使用已更新的 Chrome、Edge 或 Firefox，並啟用 JavaScript。瀏覽器需支援 `Intl.Segmenter` 和 `AbortSignal.any`。Android 和 Windows 用於瀏覽，不是伺服器的安裝平台。

建立 `~/nomi-kit` 資料夾，放入來自可信任來源的安裝包及校驗檔。以一般帳號逐行執行，不要使用 `sudo`。若校驗結果不是 `OK` 或核對成功，請停止。校驗碼只能檢查內容是否相符，不能證明發布者身分。

```sh
cd ~/nomi-kit
sha256sum -c nomi-0.1.0-linux-x86_64.tar.gz.sha256
tar -xzf nomi-0.1.0-linux-x86_64.tar.gz
cd nomi-0.1.0-linux-x86_64
./nomi
```

保留這個視窗。預設只監聽 `127.0.0.1:8453`。若連接埠已被使用，可執行 `./nomi --port 8454`。不同連接埠的原生工作階段清單各自獨立。

### 2. 開啟終端機

1. 在同一台電腦使用可信任的瀏覽器開啟完整連結，包含 `#` 及其後的密鑰。網頁會從網址列移除密鑰，但瀏覽器允許時仍會將它存放在分頁的工作階段儲存空間。重新整理不代表登出。若要讓舊密鑰失效，請重新啟動網頁服務。不要透過截圖、共享剪貼簿或訊息分享。瀏覽器擴充功能可能讀取終端機內容及按鍵。
2. 選擇繁體中文或 English。起始目錄留空，或輸入現有的絕對路徑、相對目錄或 `~`。開啟終端機，輸入 `pwd` 並按 Enter。
3. 用返回箭頭回到清單，點選一列即可接手。若目錄已有工作階段，可選擇接手或另開。無法連線到 tmux 時，Nomi 不會針對未列出的窗格提醒你重複開啟。清單不完整時，請先確認是否已有相同的工作。
4. 工作摘要取自程式的視窗標題或 tmux 窗格標題。若沒有合適的標題，可透過終端機上方的編輯按鈕自行填寫。清空即可恢復自動摘要。手動摘要只保存在這個瀏覽器，直到自行刪除。請勿填寫敏感資料，也不要把標題當作程式身分的證明。

關閉分頁或返回清單不會結束工作。要正常退出，請使用程式的離開指令，或在 shell 提示符號後輸入 `exit`。

要強制關閉單一終端機，請先儲存工作。按該列的「⋮」，選擇「結束工作階段」，核對編號與目錄後再按「確認結束」。按「取消」會保留工作階段。這個終端機會在所有裝置上關閉。若是 tmux，會移除選定的窗格，包含其他地方連結的同一個窗格。移除最後一個窗格時，該視窗也會關閉。獨立於終端機執行的程式可能繼續運作。若舊版原生工作階段不支援此操作，請回到終端機內退出程式。

在啟動服務的視窗按 Ctrl+C 只會停止網頁服務。以相同帳號、執行階段目錄和連接埠重新啟動後，請開啟新連結，舊密鑰會失效。重新啟動 Linux 會結束終端機程序。首頁只列出仍在執行的工作階段，不是過去的對話紀錄。

### 檔案與任務

按 **＋** 選檔、從相簿選圖或使用手機拍照。也可拖放檔案或按 Ctrl+V 貼上截圖。點選附件可預覽圖片或查看檔案資訊，送出前可以移除。每次最多 8 個檔案，每個上限 25 MiB。

- 終端機有待傳附件時，按「上傳並插入路徑」或 Enter 就會上傳檔案並將路徑貼到游標位置。請先移除不想上傳的檔案。確認指令後，再按一次 Enter 才會執行。遠端主機或容器必須能存取這些檔案。
- 設定 `NOMI_TASK_AGENT` 後，可在首頁輸入任務、選擇附件，再按「開始任務」。Enter 送出，Shift+Enter 換行。兩個按鈕都使用下方的起始目錄。「開啟終端機」仍會啟動一般程式。接手其他工作階段不會自動送出草稿。
- 程式需能讀取 `@/絕對路徑/檔名.md` 作為初始任務。私人任務檔包含文字和附件路徑，不含附件本身，工作階段正常結束時會刪除。使用 `omp` 時會指定新的工作階段識別碼。
- 附件只上傳至同一個網站的 `/upload`。Nomi 會傳送原始檔案，保留相片定位等內嵌資訊。從首頁開始任務時，附件會在出現目錄衝突提示前上傳。請比照 `/api` 設定存取控制，允許單檔 25 MiB 及最長 180 秒。檔案以隨機名稱存入私人目錄 `/tmp/nomi-uploads-<uid>/`，下次上傳時會清除符合條件且已超過 24 小時的檔案。每個 Linux 帳號上限 512 個檔案、共 512 MiB。取消啟動不會刪除已上傳的附件，需要長期保留請另存。Nomi 不提供下載端點。你啟動的 Agent 可能將資料傳給自己的服務供應商。

### 3. 選用設定

`./nomi` 使用內建預設值，除非明確指定 `--config PATH`。`./serve.sh` 依序選用 `--config PATH`、腳本所在目錄的 `.env.local`、`.env`，都沒有才使用內建預設值。設定檔不合併，內容有誤會停止啟動。

請保留公開範本 `.env` 原樣。如果沒有 `.env.local`，執行 `install -m 600 .env .env.local`。編輯 `.env.local`，移除所需設定前的 `#`，再用 `./serve.sh` 啟動。每行一組 `KEY=value`，不支援引號、`~`、變數展開、重複或未知欄位。私人設定檔必須由你擁有、權限設為 `600`，不能是符號連結。以下是檔案欄位，不是要匯出的環境變數。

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

### 私人 HTTPS 連線

只在本機使用可跳過。不要直接將 HTTP 連接埠對外開放。請使用獨立的私人 HTTPS 網站，驗證每個請求的身分和權限，包括 `/api` 和 `/upload`。代理模式由代理負責存取控制，不再使用啟動密鑰。獲准連線的人可操作你的 Linux 帳號及工作階段。

- 在同一台主機上將 `/` 轉送到 `http://127.0.0.1:8453`。連入的代理程序必須是 UID 0，Nomi TerMan 本身請以一般帳號執行。
- 以 `NOMI_ORIGIN=https://terminal.example.org:8443` 為例，拒絕不符的主機名稱，將 `X-Forwarded-Host` 覆寫為 `terminal.example.org:8443`。`Host` 必須等於該值或 `127.0.0.1:8453`。請自行調整連接埠。保留 `Origin`、`X-Nomi` 及 `X-Nomi-Ext`，移除 `Forwarded`，省略 `X-Forwarded-Proto` 或只設一次 `https`。不要記錄密鑰或終端機輸出入。
- 在 `.env.local` 填寫完整 HTTPS 來源。主機名稱使用小寫，不加路徑、結尾斜線或預設的 `:443`。用 `./serve.sh` 重新啟動，再開啟私人網站。升級後請重新整理原有分頁。
