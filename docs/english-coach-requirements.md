# 面試英文教學模式（English Coach Mode）需求規格總表

* **分支**：`feat/english-coach`
* **核心定位**：保留 `CodeTrial` 現有全部演算法模擬面試功能，並新增可切換的「面試英文家教」模式。開啟後，AI 面試官 `Jim` 除了引導演算法解題外，也會即時糾正英文口說表達並帶練到會，課後產出可直接複製貼上的 Markdown 報告。

---

## 一、已確認的 5 大核心需求總表

| 編號 | 需求項目 | 已確認規格 | 影響範圍與主要檔案 |
| :--- | :--- | :--- | :--- |
| 1 | **模式啟動與相容性** | 在大廳新增 `English Coach` 勾選開關（預設關閉）。開啟時啟用英文糾正與報告訂正表；關閉時 100% 維持原本純模擬面試行為、公平性檢查與所有自動化測試。 | `web/index.html`、`web/app.js`、`src/web/token.rs`、`src/runtime.rs` |
| 2 | **當場糾正與放行規則** | 1. 疑似語音辨識誤聽時，`Jim` 必須先確認原意再糾正。<br>2. 遇到中式英文、錯誤技術搭配詞或影響理解的文法與發音時，`Jim` 當場示範 1 句道地工程師說法，並要求使用者完整重說。<br>3. 重說通過即回到演算法討論；若重說滿 **2 次**仍未全對，或使用者說 `skip`，系統先放行解題並將該句列入課後必練清單。<br>4. 不影響溝通的極小口誤（單複數或冠詞漏字）當下不打斷思路，統一收錄至課後報告。 | `src/agent/prompts/instructions.rs`、`src/agent/runtime_state.rs` |
| 3 | **卡詞求救與教學語言** | 當使用者忘記單字或不知道如何用英文描述演算法動作時，可以直接講中文求救；`Jim` 聽懂原音後，全程使用**簡單清楚的英文**示範道地句型，並請使用者用英文重說一遍。 | `src/agent/prompts/instructions.rs` |
| 4 | **畫面固定句型提示卡** | 當進入英文糾正或重說練習時，面試房間右側欄（`Live CC` 字幕列上方）固定顯示「句型提示卡」（目標英文句型）。使用者開口跟讀時，卡片文字持續保留，不會被自己的即時字幕覆蓋，直到重練完成或跳過才收起。 | `src/agent/coaching.rs`、`src/livekit/session/coaching.rs`、`src/gemini/setup.rs`、`web/interview.html`、`web/interview.js`、`web/styles.css` |
| 5 | **Markdown 課後報告與一鍵複製** | 1. 保留原報告所有演算法分數、溝通分數與 `REACTO` 檢核。<br>2. 新增獨立 `English Coaching Notes` 對照表（包含當場重練句與未打斷小口誤）。<br>3. 同步輸出至 `.md` 匯出格式，並在報告視窗與歷史紀錄視窗新增一鍵 **`Copy Markdown`** 按鈕（附可展開的純文字 Markdown 備援區塊），方便直接複製貼上至其他筆記軟體。 | `src/agent/prompts/assessment.rs`、`src/agent/report.rs`、`src/agent/report/english_coach.rs`、`web/render.js`、`web/interview.js`、`web/app.js` |

---

## 二、即時對話與「教到會」互動流程

1. **順暢表達時**：使用者英文語意自然且解題順利時，`Jim` 依照原版 `REACTO` 節奏引導演算法，不額外打斷。
2. **語音模糊時**：若語音轉文字出現不合上下文的字詞，`Jim` 先用 1 句簡短英文確認原意，不得直接判定為英文錯誤。
3. **觸發英文重練時**：
   * `Jim` 呼叫英文教學工具，將「原句問題摘要」與「建議重說的道地工程師句型」推播至前端句型提示卡，並寫入後端本場糾正紀錄。
   * `Jim` 口頭簡短肯定技術方向、唸出目標英文句型，並請使用者跟著重說一遍。
   * **通過**：使用者重說正確後，`Jim` 關閉畫面提示卡並接續演算法討論。
   * **第 2 次引導**：若第 1 次重說仍有明顯問題，`Jim` 點出關鍵詞再帶練第 2 次。
   * **逃生閥放行**：滿 2 次重練或使用者說 `skip` 時，`Jim` 關閉畫面提示卡、溫和放行回演算法解題，該句保留於課後複習表。
4. **中文求救時**：使用者直接用中文說出想表達的意思 → `Jim` 用簡單英文給出對應技術句型並顯示於句型提示卡 → 使用者用英文重說一遍 → 回到演算法解題。

---

## 三、課後報告 Markdown 輸出結構範例

除了原有的分數摘要、`REACTO` 階段檢核、程式碼優缺點與最終程式碼外，開啟 `English Coach` 的報告在匯出與複製 Markdown 時將包含以下區塊：

```markdown
## English Coaching Notes

| What you said / asked | Natural interview phrasing | Coaching note | Status |
| --- | --- | --- | --- |
| open a hash map to count number | Let's initialize a hash map to count the frequency of each value. | Use "initialize" or "create" instead of "open" for data structures, and "frequency" for counts. | Practiced live |
| (Asked in Mandarin: 把右指標往右移一格) | Next, I advance the right pointer by one step to expand the window. | Use "advance the pointer" or "move the right pointer forward" when describing sliding windows. | Practiced live |
| time complexity is O of n square | The time complexity is O of n squared. | Say "n squared" (with -ed) rather than "n square". | Minor slip (post-session note) |
```

---

## 四、實作假設與專案規範邊界

1. **單輪句數上限微調**：開啟 `English Coach` 時，`Jim` 單輪口語回覆上限由原本 3 句放寬為 **4 句**，確保能同時回應演算法邏輯並完成句型示範。
2. **公平性檢查器範圍隔離**：原本 `docs/observable-delivery-policy.md` 禁止評論口說與英文表達的檢查規則，在未開啟 `English Coach` 時維持 100% 嚴格執行；僅在 `English Coach` 模式下允許輸出英文表達修正建議。
3. **程式碼與介面全英文規範**：遵循 `CONTRIBUTING.md` 與 `scripts/check-cjk.py` 規則，`src/`、`web/` 與 `tests/` 內不得包含任何中文字元，所有按鈕與介面文字均以英文呈現（例如 `English Coach`、`Copy Markdown`）。
4. **評分不變**：英文錯誤與中文求救不影響溝通分數與 `HIRE` / `NO_HIRE` 判定。公平性檢查器只對 `English Coaching Notes` 欄位放行。
5. **小口誤來源**：由報告模型在課後從逐字稿整理。通話中 `Jim` 不為小口誤呼叫工具。
6. **語音轉錄維持 `en-US`**：`Jim` 呼叫英文教學工具時寫入使用者的中文原意，報告的 `(Asked in Mandarin: ...)` 取自這筆紀錄。

---

## 五、分階段實作與驗證清單

1. **串接大廳與權杖的 `englishCoach` 開關**
   * 驗證：單元測試確認開關參數由大廳正確傳入 LiveKit token 與 agent `RuntimeOptions`。
2. **新增英文教學工具與畫面固定「句型提示卡」**
   * 驗證：協定與前端測試確認提示卡在跟讀時固定顯示、不被 `Live CC` 覆蓋，並於完成或跳過時收起。
3. **擴充 `Jim` 英文教學提示詞與中文求救引導規則**
   * 驗證：提示詞測試確認關閉開關時與既有 golden 基準完全一致，開啟時正確載入英文教學規則。
4. **擴充課後報告 `English Coaching Notes` 與一鍵 `Copy Markdown` 按鈕**
   * 驗證：報告結構驗證測試、Markdown 匯出測試與 `./scripts/test.sh` 測試閘門通過。

---

## 六、手動驗收步驟

以下步驟以實際面試一場來驗收，每一項都要由真人開口操作。

1. **開關**：在大廳勾選 `English Coach`，重新整理頁面後仍維持勾選；關閉時面試流程與原版完全相同。
2. **誤聽**：故意講得含糊一點，`Jim` 須先確認你的意思，不可直接糾正。
3. **糾正**：講一句中式英文（例如 `open a hash map`），`Jim` 示範一句並請你重說，右側出現句型提示卡。
4. **提示卡**：跟讀時提示卡不被 `Live CC` 字幕蓋住，說對後自動收起。
5. **放行**：連續說錯 2 次或說 `skip`，`Jim` 回到解題，該句列入課後清單。
6. **中文求救**：直接用中文講你想說的話，`Jim` 用簡單英文示範，提示卡顯示該句。
7. **報告**：面試結束後有 `English Coaching Notes` 表格，分數不受英文表現影響；`Copy Markdown` 貼得出完整表格，歷史紀錄裡也看得到。
