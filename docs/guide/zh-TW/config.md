---
title: "設定、備份與更新"
description: "查詢設定和日誌，匯出、還原與重設設定，了解即時載入、自動檢查更新、一鍵更新和解除安裝方法。"
order: 11
---

# 設定、備份與更新

## 檔案位置

| 檔案 | Windows | Mac |
|---|---|---|
| 設定 | `%APPDATA%\mousetroke\config.json` | `~/Library/Application Support/mousetroke/config.json` |
| 執行日誌 | `%APPDATA%\mousetroke\mousetroke.log` | `~/Library/Logs/mousetroke/mousetroke.log` |

日誌超過 1 MB 後輪替為 `mousetroke.log.old`。「關於 → 檔案位置」顯示實際路徑，「開啟資料夾」開啟設定目錄，「開啟日誌」開啟執行日誌，「匯出診斷資訊」把版本、系統、設定摘要和最近的日誌存成一個檔案放在日誌旁邊，並複製到剪貼簿，供回報問題時附上。「匯入與匯出」中，Windows 的「在資源管理器中顯示」或 Mac 的「在 Finder 中顯示」可定位設定。

## 可攜版（Windows）

想讓程式和資料放在一起（例如放在隨身碟或同步資料夾裡，或者不想寫入 `%APPDATA%`），下載 [`mousetroke-portable.zip`](https://github.com/eiaao/mousetroke/releases/latest/download/mousetroke-portable.zip)，解壓縮到一個可寫入的資料夾即可。壓縮檔裡除了 `mousetroke.exe`，還有一個範本 `mousetroke.ini.sample`。第一次啟動時，程式會把它複製為 `mousetroke.ini`：

```ini
[mousetroke]
edition=portable
data=data
```

`mousetroke.ini` 與 `mousetroke.exe` 在同一個資料夾並寫有 `edition=portable` 時，設定、統計、執行日誌、更新狀態和設定視窗的快取都儲存在 exe 旁的 `data` 資料夾。`data=` 可以改成相對於 exe 所在目錄的路徑，或絕對路徑（例如 `D:\Sync\mousetroke`）。「關於」頁的版本號後顯示「可攜版」，「檔案位置」顯示實際路徑。

- 自動更新只會取代 `mousetroke.exe`，`mousetroke.ini` 和資料不受影響。手動解壓縮新版壓縮檔覆蓋時，只會覆蓋範本，不會沖掉改過的 `mousetroke.ini`。要改設定請改 `mousetroke.ini`，不要改範本。
- 程式所在的資料夾需要可寫入。放在 `C:\Program Files` 等受保護的目錄時，資料寫不進去，自動更新也會失敗。
- 開啟「開機時自動啟用手勢」仍會在登錄檔寫入啟動項；第一次彈出系統通知時會登記通知所需的應用程式名稱。兩者都在目前使用者之下，不需要系統管理員權限。
- 從一般版換成可攜版：先從系統匣「結束」Mousetroke 並關閉設定，再把 `%APPDATA%\mousetroke` 裡的檔案複製到 `data` 資料夾；也可以啟動可攜版後用「匯入與匯出」。同時刪除 `mousetroke.ini` 和 `mousetroke.ini.sample` 即回到一般版（只刪 `mousetroke.ini` 時，下次啟動會由範本重新產生）。修改或刪除 `mousetroke.ini` 後，要結束 Mousetroke、關閉設定再重新啟動才會生效。
- 可攜版資料夾要在多台電腦之間同步（例如用 Syncthing）時，在 `mousetroke.ini` 裡再加一行 `local=%LOCALAPPDATA%\mousetroke`。這樣統計、執行日誌、更新狀態和設定視窗的快取都留在各台電腦本機，只同步 `mousetroke.exe`、`mousetroke.ini` 和 `config.json`。換到新電腦時，直接執行同步資料夾裡的 `mousetroke.exe` 即可。`%變數%` 會被展開；變數不存在時會忽略 `local=`。設定仍然一次只在一台電腦上修改。
- 不要讓兩台電腦上的 Mousetroke 同時使用同一份資料（例如同步碟裡的同一個 `data`），後儲存的設定會覆蓋先儲存的。

## 全螢幕暫停設定

`settings.pause_on_fullscreen` 為布林值，預設為 `true`。程式作用域的 `fullscreen_policy` 可取 `"inherit"`（預設，跟隨全域）、`"allow"`（全螢幕保持啟用）或 `"pause"`（全螢幕暫停）。這兩個設定同時作用於滑鼠手勢和觸發角，舊設定缺欄位時保持原來的全螢幕暫停行為。

`settings.scribble_bomb` 為布林值，預設為 `true`：手勢超過 50 段被取消時，在游標處丟一顆炸彈（30 秒內最多一次，前景為全螢幕程式時不丟）。

## 匯出、匯入與還原

「匯入與匯出 → Mousetroke 設定檔案」中點「匯出…」，儲存 JSON 備份。「從檔案匯入…」讀取 Mousetroke 設定 JSON，替換包含偏好設定的整份目前設定，不會將檔案中的綁定合併進來。這個流程沒有原生設定合併選項。設定視窗仍開啟時，可用 Windows 的 Ctrl+Z 或 Mac 的 ⌘+Z 復原匯入。

手改 JSON 前先匯出備份。直接還原檔案時，結束引擎並關閉設定，用備份替換 `config.json`，再開啟 Mousetroke。還原期間保持設定關閉，避免自動儲存覆蓋剛還原的檔案。

## 從 StrokesPlus.net 匯入

「匯入與匯出 → 從 StrokesPlus.net 匯入」中點「選擇檔案並預覽…」，選擇 StrokesPlus.net 的設定檔案 `StrokesPlus.net.json`。預覽按程式列出每個動作的畫法、轉換後的動作、在 StrokesPlus.net 裡用過的次數和狀態，點「原內容」可以看原來的步驟或指令碼。

- 「可匯入」：能完整轉換。預設勾選在 StrokesPlus.net 裡啟用並且用過的。
- 「需確認」：能轉換，但和原來可能不完全一樣，例如點擊改在滑鼠目前位置。匯入後是停用的，名稱後有「（需確認）」，檢查後再啟用。
- 「不支援」：不會匯入，並寫明原因。包括改過或自己寫的 JavaScript 指令碼（只有 StrokesPlus.net 內建、沒改過的指令碼能轉換）、一個動作裡視窗或程式操作和其他步驟混在一起、獨立快速鍵、文字展開、巨集、事件動作、按螢幕區域觸發、按視窗類別名稱或標題比對的程式規則等。

「隱藏未使用過的」預設開啟，關閉後可以看到並勾選從沒用過的動作。手勢形狀加入手勢庫，可在其他程式裡重複使用。程式規則轉成程式；用 `|` 列出多個程式名稱的規則轉成一個群組；StrokesPlus.net 內建的桌面規則轉成「桌面」；忽略的程式轉成停用手勢的程式。

選「合併到現有設定」時加到現有設定裡，和已有手勢畫法相同的以停用狀態匯入；選「替換現有手勢」時先清空現有手勢和手勢庫，偏好設定不變。設定視窗仍開啟時可以用 Ctrl+Z 復原匯入。

## 即時載入與重設

引擎根據檔案時間戳記偵測設定變更。Windows 約每秒檢查一次，Mac 在每兩秒排程的維護分支中檢查。畫手勢過程中收到的修改，會在手勢擷取結束後套用。JSON 無效時保留此前生效的設定，並在日誌記錄錯誤。

目前設定介面沒有還原預設值的按鈕。需要重新使用內建設定時，結束 Mousetroke 並關閉設定，備份後移除或重新命名 `config.json`，再開啟。檔案不存在才會從統一預設設定初始化，預置動作按目前平台執行。損毀的檔案會原樣保留：啟動時僅在記憶體使用預設值，設定程式拒絕覆蓋它。還原或重新命名該檔案後才能繼續儲存。

現有版本 1 的設定仍可讀取，啟動時不會自動改寫。儲存含預置動作的設定時版本升為 2；首次用版本 2 覆蓋版本 1 檔案之前，會在旁邊建立 `config.v1.bak.json`，保留原始位元組，現有備份不會被覆蓋。儲存含[程式群組](per-app.md#程式群組)的設定時版本升為 3，首次覆蓋版本 2 檔案之前同樣會建立 `config.v2.bak.json`；0.3.10 及更早的版本讀不了版本 3，請不要降級。不認識的動作型別或預置 ID 在儲存時保留，執行時跳過。

## 更新

「偏好設定 → 自動檢查更新」預設開啟，每天向 GitHub 檢查一次。關閉即可停止自動檢查。也可在「關於 → 檢查更新」手動檢查，用「更新內容」檢視說明。選單中的新版本入口同樣會開啟關於頁面。

Windows 點「立即更新」後下載程式，驗證 SHA-256，替換並重啟。也可用「開啟下載頁」手動安裝。

Mac 點「立即更新」後下載 DMG，驗證 SHA-256、應用程式身分、版本和簽署要求，替換應用程式並重啟。關閉後舊副本進入垃圾桶，替換或重啟交接失敗會還原舊副本。目錄不可寫或更新失敗時可用「手動下載」。在應用程式內更新避免再次觸發瀏覽器下載的隔離提示，並保留權限對應的安裝身分。重新用瀏覽器下載可能需要再點「仍要打開」。

## 解除安裝

Windows：在偏好設定關閉「開機時自動啟用手勢」，從系統匣「結束」，關閉設定，再刪除程式檔案；不再需要設定和日誌時也可刪除 `%APPDATA%\mousetroke`。可攜版關閉開機啟動後，直接刪除整個資料夾即可；`data=` 指向其他位置時，那個資料夾也要另外刪除。

Mac：從選單列「結束」，關閉設定，刪除 `Mousetroke.app`。需要清理資料時，刪除 `~/Library/Application Support/mousetroke` 和 `~/Library/Logs/mousetroke`，並從系統設定登入項中移除 Mousetroke。可能重新安裝時請保留匯出備份。

設定出現錯誤或找不到日誌時，見[常見問題](troubleshooting.md)。
