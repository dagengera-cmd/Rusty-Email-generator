# Outlook Email Automator (Native Rust + WebView2 Edition)

A fast, single-binary Windows desktop application built in **Rust** (`tao` + `wry` WebView2 + native Win32 COM + streaming OOXML Excel parser) with persistent local memory (`%USERPROFILE%\.outlook_email_automator\profile.json`), Excel style/merge/conditional-formatting fidelity, `.EML`/`.ZIP` export, and 1-click Microsoft Outlook draft generation.

## How to Upload & Build the `.exe` via GitHub Actions

> Note: GitHub's browser **Upload files** box rejects dot-folders like `.github` with `This file is hidden.`. Use GitHub Desktop/Git to push everything at once, or follow the 2-step browser method below.

1. Open your GitHub repository and drag **only** `src`, `Cargo.toml`, and `README.md` into GitHub's **"Upload files"** page (do **not** drag `.github`), then click **Commit changes**.
2. Click **Add file → Create new file**, enter `.github/workflows/build.yml`, paste the contents of `.github/workflows/build.yml` from this folder, and click **Commit changes**.
3. Open the **Actions** tab, wait for **Build Windows Native EXE** to pass `cargo test` and `cargo build --release`, and download **`OutlookEmailAutomator-Windows-EXE`** under **Artifacts**.
