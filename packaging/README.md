# Package Nomi TerMan · 製作 Nomi TerMan 發行包

[English](#english) · [繁體中文](#繁體中文) · [Install Nomi / 安裝 Nomi](../INSTALL.md)

## English

Use this guide to build distribution archives, not to run Nomi locally. Run all commands from the source root, where `Cargo.toml` lives.

### Prepare the release toolchain

Use Linux with rustup, a C linker, Python 3.11 or newer, GNU tar, and gzip. The release checks require **Rust 1.101.0** because the runtime license review covers that toolchain's bundled objects. This restriction applies to packaging, not to running the downloaded binary.

1. Run `rustc +stable --version`. If it does not report `1.101.0`, stop. Use an isolated release environment with the reviewed stable toolchain. Do not bypass the version check.
2. Install the target and cache the locked dependencies while online:

```sh
rustup target add --toolchain stable x86_64-unknown-linux-musl
cargo +stable fetch --locked
```

Use the same Cargo cache when packaging. If `target/cargo-home` exists and `CARGO_HOME` is unset, the script uses that directory.

### Build and check the archives

```sh
./packaging/release.sh
(cd target/dist && sha256sum -c nomi-0.1.0-linux-x86_64.tar.gz.sha256 && sha256sum -c nomi-0.1.0-source.tar.gz.sha256)
```

The script builds offline from the staged source, not from a previously built executable. It writes a Linux x86-64 kit, a source archive, and their SHA-256 files to `target/dist/`. The filenames use the version in `Cargo.toml`. The script does not commit, tag, push, or publish.

If a check fails, review the affected files before changing any expected hash:

- `.env` must contain only public comments and blank lines. Check screenshots for private content and metadata.
- For a toolchain or dependency change, review the objects and licenses in [notices.py](notices.py). Compare `python3 -I packaging/notices.py` output with [the bundled notices](../THIRD-PARTY-NOTICES.txt). Resolve differences before packaging.

Inspect both archives and test the extracted kit in a clean directory. Distribute only the reviewed archives and checksums. Never distribute your working directory, `.env.local`, or Git history.

## 繁體中文

本頁說明如何製作發行包。只要執行 Nomi 的使用者請看[安裝指引](../INSTALL.md#繁體中文)。以下指令都要在包含 `Cargo.toml` 的原始碼根目錄執行。

### 準備打包環境

在 Linux 上準備 rustup、C 連結器、Python 3.11 或更新版本、GNU tar 和 gzip。打包時必須使用 **Rust 1.101.0**，因為執行階段的授權審查只涵蓋這個版本隨附的物件檔。執行下載的安裝包不需要 Rust。

1. 執行 `rustc +stable --version`。如果不是 `1.101.0`，請停止並改用已配置該穩定版工具鏈的獨立打包環境，不要略過版本檢查。
2. 連上網路，安裝目標平台並快取鎖定版本的依賴套件：

```sh
rustup target add --toolchain stable x86_64-unknown-linux-musl
cargo +stable fetch --locked
```

打包時請使用同一份 Cargo 快取。若未設定 `CARGO_HOME` 且已有 `target/cargo-home` 目錄，腳本會使用該目錄。

### 建置及檢查發行包

```sh
./packaging/release.sh
(cd target/dist && sha256sum -c nomi-0.1.0-linux-x86_64.tar.gz.sha256 && sha256sum -c nomi-0.1.0-source.tar.gz.sha256)
```

腳本會使用準備打包的原始碼離線建置，不會沿用現有的執行檔。`target/dist/` 會包含 Linux x86-64 安裝包、原始碼壓縮檔及兩份 SHA-256 校驗檔。檔名採用 `Cargo.toml` 的版本號。腳本不會提交、建立標籤、推送或發布。

如果檢查失敗，先審查相關檔案，再決定是否更新預期的雜湊值：

- `.env` 只能包含可公開的註解和空行。檢查截圖內容和圖片中繼資料，確認沒有私人資訊。
- 更新工具鏈或依賴套件時，請檢查 [notices.py](notices.py) 所列的物件檔及授權。將 `python3 -I packaging/notices.py` 的輸出與[隨附的授權聲明](../THIRD-PARTY-NOTICES.txt)比對，確認差異後再打包。

檢查兩個壓縮檔的內容，並在乾淨的目錄解壓縮及試用安裝包。只分發已審查的壓縮檔和校驗檔。不要分發工作目錄、`.env.local` 或 Git 歷史。
