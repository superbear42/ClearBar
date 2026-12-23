# 透明工作列（ClearBar）

**繁體中文** | [English](README.en.md)

讓 Windows 11 的工作列完全透明、直接看到桌布，往右側狀態列（時間、網路、音量）逐漸變成模糊的玻璃，
沒有邊框，字也看得清楚。
如果有用 [Argus](https://github.com/Ray-lea/Argus) 在工作列顯示 CPU、記憶體、網速，會一起包含在模糊範圍裡。

介面有中文和英文，跟著 Windows 的顯示語言自動切換。

- `ClearBar 1.3.exe`（約 42 KB）：把 dll 掛進檔案總管，之後就在等待，不耗 CPU。檔案總管重開時會自動重掛。
- `ClearBar 1.3.dll`（約 72 KB）：在檔案總管裡實際修改外觀。工作列變動時才被通知，另外每秒看一次 Argus 的位置。

兩個檔案必須放在同一個資料夾，而且檔名要相同（只有副檔名不一樣）。

## 使用

1. 先結束 TranslucentTB，並關掉它的開機自動啟動（兩個不能同時用）。
2. 打開 `ClearBar 1.3.exe`。如果剛用過 TranslucentTB 或舊版，會詢問要不要重新啟動檔案總管，選「是」。
3. **再打開一次** 會出現選單：玻璃濃度、開機自動啟動、還原並結束。

移除：從選單選「還原工作列並結束」，重新開機後刪掉整個資料夾。
設定存在登錄檔 `HKEY_CURRENT_USER\Software\ClearBar`，刪不刪都不影響系統。

## 安全設計

- 套用後一分鐘內檔案總管如果重新啟動，程式會自動停止，不會反覆重掛。
- 不連網、不需要系統管理員權限、不修改系統檔案。

## 程式怎麼運作

Windows 11 的工作列是 XAML 畫的，外部程式改不到，所以：

1. `exe/src/main.rs`：用 `SetWindowsHookEx` 把 dll 載入檔案總管，另外負責選單和中英文介面文字。
2. `dll/src/tap.rs`：用系統內建的 XAML 診斷介面（`InitializeXamlDiagnosticsEx`）取得元件清單。
3. `dll/src/bar.rs`：把 `BackgroundFill`、`BackgroundStroke` 換成透明筆刷。
4. `dll/src/glass.rs`：在工作列最底層放一片玻璃，寬度跟著 `SystemTrayFrameGrid` 和 Argus 的視窗走。
5. `dll/src/fade.rs`：玻璃的樣子。用系統的畫面合成器疊三層由輕到重的模糊，各自配一張漸層遮罩，
   最後疊一層同樣漸層的淡底色。想調整模糊程度、淡出範圍，改檔案開頭的數字就好。
   - `effect.rs`：描述「模糊＋遮罩」這個特效。
   - `png.rs`：在記憶體裡產生遮罩圖。

系統不支援漸層模糊時，會依序退回圓角玻璃、單色底。

元件名稱是 Windows 內部的，微軟更新後可能改名，到時就要跟著改。

做法參考了 [TranslucentTB](https://github.com/TranslucentTB/TranslucentTB) 與
[Windhawk Taskbar Styler](https://github.com/ramensoftware/windhawk-mods) 公開的原始碼，這裡的程式是用 Rust 重新寫的。

## 自己編譯

不使用標準函式庫，所以要用 nightly 版 Rust 和 MinGW：

```
rustup toolchain install nightly --component rust-src
rustup target add x86_64-pc-windows-gnu --toolchain nightly
set RUSTFLAGS=-Zfunction-sections=yes
cargo +nightly build --release --target x86_64-pc-windows-gnu -Zbuild-std=core,alloc,panic_abort -Zbuild-std-features=compiler-builtins-mem
```

編譯出來的兩個檔案都叫 `ClearBar`，要改名時兩個一起改成一樣的。

`bindings.rs` 是從 Windows 官方中繼資料產生的，想增加 API 時修改 `tools/bindgen` 再執行 `cargo run`。

## 版本

- **1.3**：介面和說明加上英文。外觀和 1.2 相同。
- **1.2**：改成沒有邊框、逐漸模糊的玻璃。可以直接從舊版升級。
- **1.1**：右側改成玻璃底板，並且包含 Argus。
- **1.0**：工作列透明，右側狀態列單色底。
