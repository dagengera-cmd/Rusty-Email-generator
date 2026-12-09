pub const HTML_UI: &str = r####"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Rusty Email Generator</title>
    <style>
        *, *::before, *::after { box-sizing: border-box; }
        body {
            margin: 0;
            font-family: 'Segoe UI', system-ui, -apple-system, BlinkMacSystemFont, Arial, sans-serif;
            background-color: #f8fafc;
            color: #1e293b;
            min-height: 100vh;
            padding-bottom: 48px;
            -webkit-font-smoothing: antialiased;
        }
        .hidden { display: none !important; }
        button { font-family: inherit; cursor: pointer; }
        input, select { font-family: inherit; }

        .app-header {
            background: #ffffff;
            border-bottom: 1px solid #e2e8f0;
            position: sticky;
            top: 0;
            z-index: 20;
            box-shadow: 0 1px 2px rgba(15, 23, 42, 0.05);
        }
        .header-inner {
            max-width: 1280px;
            margin: 0 auto;
            padding: 12px 24px;
            display: flex;
            flex-wrap: wrap;
            justify-content: space-between;
            align-items: center;
            gap: 12px;
        }
        .brand-wrap { display: flex; align-items: center; gap: 12px; }
        .brand-icon {
            background: #4f46e5;
            color: #ffffff;
            padding: 8px;
            border-radius: 8px;
            display: flex;
            align-items: center;
            justify-content: center;
            box-shadow: 0 1px 2px rgba(79, 70, 229, 0.25);
        }
        .brand-icon svg { width: 22px; height: 22px; }
        .brand-title-row { display: flex; align-items: center; gap: 8px; }
        .brand-title { margin: 0; font-size: 17px; font-weight: 700; color: #0f172a; letter-spacing: -0.01em; }
        .badge-memory {
            font-size: 10px;
            font-weight: 600;
            padding: 2px 8px;
            border-radius: 9999px;
            background: #ecfdf5;
            color: #047857;
            border: 1px solid #a7f3d0;
        }
        .brand-sub { margin: 2px 0 0 0; font-size: 12px; color: #64748b; }

        .header-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
        .copy-feedback {
            color: #059669;
            background: #ecfdf5;
            border: 1px solid #a7f3d0;
            padding: 4px 12px;
            border-radius: 9999px;
            font-size: 12px;
            font-weight: 500;
            opacity: 0;
            transition: opacity 0.2s ease;
        }

        .btn {
            display: inline-flex;
            align-items: center;
            gap: 6px;
            border-radius: 8px;
            font-size: 12px;
            font-weight: 600;
            padding: 8px 12px;
            border: 1px solid transparent;
            transition: background-color 0.15s, border-color 0.15s, opacity 0.15s;
            box-shadow: 0 1px 2px rgba(15, 23, 42, 0.04);
        }
        .btn:disabled { opacity: 0.6; cursor: not-allowed; }
        .btn-white { background: #ffffff; border-color: #cbd5e1; color: #334155; }
        .btn-white:hover:not(:disabled) { background: #f8fafc; }
        .btn-indigo { background: #4f46e5; color: #ffffff; padding: 8px 14px; }
        .btn-indigo:hover:not(:disabled) { background: #4338ca; }
        .btn-emerald { background: #059669; color: #ffffff; padding: 8px 14px; }
        .btn-emerald:hover:not(:disabled) { background: #047857; }
        .btn-dark { background: #1e293b; color: #ffffff; }
        .btn-dark:hover:not(:disabled) { background: #0f172a; }
        .btn-slate { background: #334155; color: #ffffff; }
        .btn-slate:hover:not(:disabled) { background: #1e293b; }
        .btn-pill {
            border-radius: 9999px;
            padding: 5px 12px;
            font-size: 11px;
            font-weight: 600;
            border: 1px solid transparent;
        }
        .btn-pill-indigo { background: #4f46e5; color: #ffffff; }
        .btn-pill-indigo:hover:not(:disabled) { background: #4338ca; }
        .btn-pill-slate { background: #334155; color: #ffffff; }
        .btn-pill-slate:hover:not(:disabled) { background: #1e293b; }
        .btn-tab-indigo { background: #eef2ff; color: #4338ca; border-color: #c7d2fe; }
        .btn-tab-indigo:hover { background: #e0e7ff; }
        .btn-tab-slate { background: #f1f5f9; color: #334155; border-color: #e2e8f0; }
        .btn-tab-slate:hover { background: #e2e8f0; }

        .main-container {
            max-width: 1280px;
            margin: 24px auto 0 auto;
            padding: 0 24px;
        }
        .layout-grid {
            display: grid;
            grid-template-columns: 1fr;
            gap: 24px;
            align-items: start;
        }
        @media (min-width: 1024px) {
            .layout-grid { grid-template-columns: 5fr 7fr; }
        }
        .col-stack { display: flex; flex-direction: column; gap: 16px; min-width: 0; }

        .card {
            background: #ffffff;
            border-radius: 12px;
            border: 1px solid #e2e8f0;
            box-shadow: 0 1px 2px rgba(15, 23, 42, 0.04);
            padding: 16px;
        }
        .card-space > * + * { margin-top: 14px; }
        .card-space-sm > * + * { margin-top: 10px; }

        .section-title {
            font-size: 12px;
            font-weight: 700;
            color: #0f172a;
            text-transform: uppercase;
            letter-spacing: 0.05em;
            display: flex;
            align-items: center;
            gap: 6px;
            margin: 0;
        }
        .dot-indigo { width: 8px; height: 8px; border-radius: 9999px; background: #6366f1; display: inline-block; }

        .row-between { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px; }
        .row-gap-sm { display: flex; align-items: center; gap: 6px; }
        .row-gap-md { display: flex; align-items: center; gap: 8px; }

        .toast {
            border-radius: 8px;
            padding: 10px 12px;
            font-size: 12px;
            font-weight: 500;
            border: 1px solid;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 8px;
        }
        .toast-ok { background: #ecfdf5; color: #047857; border-color: #a7f3d0; }
        .toast-err { background: #fff1f2; color: #be123c; border-color: #fecdd3; }
        .toast-close { background: none; border: none; color: #94a3b8; font-weight: 700; padding: 0 4px; }
        .toast-close:hover { color: #475569; }

        .bubble-indigo {
            padding: 12px;
            background: rgba(238, 242, 255, 0.65);
            border: 1px solid #e0e7ff;
            border-radius: 8px;
        }
        .bubble-slate {
            padding: 12px;
            background: #f8fafc;
            border: 1px solid #e2e8f0;
            border-radius: 8px;
        }
        .bubble-indigo > * + *, .bubble-slate > * + * { margin-top: 8px; }
        .divider { border: 0; border-top: 1px solid #f1f5f9; margin: 12px 0; }

        .grid-3 { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 8px; }
        .grid-2 { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px 12px; }
        .field-label {
            display: block;
            font-size: 10px;
            font-weight: 600;
            color: #64748b;
            text-transform: uppercase;
            margin-bottom: 3px;
        }
        .input-ctrl {
            width: 100%;
            border: 1px solid #cbd5e1;
            border-radius: 6px;
            padding: 6px 8px;
            font-size: 12px;
            background: #ffffff;
            color: #1e293b;
        }
        .input-ctrl:focus { outline: none; border-color: #6366f1; box-shadow: 0 0 0 2px rgba(99, 102, 241, 0.25); }
        .check-label {
            display: inline-flex;
            align-items: center;
            gap: 6px;
            font-size: 11px;
            color: #334155;
            cursor: pointer;
        }
        .check-label input { width: 14px; height: 14px; accent-color: #4f46e5; cursor: pointer; }

        .vars-bar {
            display: flex;
            flex-wrap: wrap;
            gap: 6px;
            align-items: center;
            background: #f8fafc;
            padding: 6px;
            border-radius: 8px;
            border: 1px solid #e2e8f0;
        }
        .var-pill {
            cursor: pointer;
            user-select: none;
            font-size: 11px;
            font-family: Consolas, monospace;
            background: #ffffff;
            color: #4338ca;
            padding: 2px 8px;
            border-radius: 9999px;
            border: 1px solid #c7d2fe;
        }
        .var-pill:hover { background: #eef2ff; }
        .editor-toolbar {
            display: flex;
            flex-wrap: wrap;
            align-items: center;
            gap: 4px;
            background: #f1f5f9;
            border: 1px solid #cbd5e1;
            border-bottom: 0;
            border-radius: 8px 8px 0 0;
            padding: 4px 8px;
        }
        .tb-btn {
            background: transparent;
            border: none;
            padding: 2px 6px;
            border-radius: 4px;
            font-size: 11px;
            color: #1e293b;
        }
        .tb-btn:hover { background: #ffffff; }
        .tb-sep { height: 14px; width: 1px; background: #cbd5e1; margin: 0 2px; }
        .tb-dot {
            width: 14px;
            height: 14px;
            border-radius: 9999px;
            border: 1px solid #cbd5e1;
            padding: 0;
        }
        .tb-select {
            font-size: 11px;
            background: #ffffff;
            border: 1px solid #e2e8f0;
            border-radius: 4px;
            padding: 2px 4px;
            color: #334155;
        }
        .rich-box {
            width: 100%;
            min-height: 85px;
            border: 1px solid #cbd5e1;
            border-radius: 0 0 8px 8px;
            padding: 8px 10px;
            font-size: 12px;
            color: #1e293b;
            background: #ffffff;
            line-height: 1.55;
        }
        .rich-box:focus { outline: none; border-color: #6366f1; box-shadow: 0 0 0 2px rgba(99, 102, 241, 0.25); }
        .sig-box { min-height: 90px; max-height: 192px; overflow-y: auto; background: rgba(248, 250, 252, 0.5); font-size: 11px; }
        .sig-box:focus { background: #ffffff; }

        .preview-card {
            background: #ffffff;
            border-radius: 12px;
            border: 1px solid #e2e8f0;
            box-shadow: 0 1px 2px rgba(15, 23, 42, 0.04);
            overflow: hidden;
        }
        .preview-topbar {
            background: #1e293b;
            color: #e2e8f0;
            padding: 10px 16px;
            font-size: 12px;
            font-weight: 500;
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 8px;
        }
        .mac-dot { width: 10px; height: 10px; border-radius: 9999px; display: inline-block; }
        .preview-headers {
            background: rgba(248, 250, 252, 0.75);
            border-bottom: 1px solid #e2e8f0;
            padding: 14px 16px;
            font-size: 12px;
        }
        .preview-headers > * + * { margin-top: 8px; }
        .header-row { display: grid; grid-template-columns: 55px 1fr; align-items: center; }
        .header-lbl { color: #94a3b8; font-weight: 500; }
        .preview-body-wrap { padding: 24px 28px; background: #ffffff; overflow-x: auto; }
        .preview-cap-banner {
            display: flex;
            align-items: center;
            justify-content: space-between;
            gap: 12px;
            background: #eff6ff;
            border: 1px solid #bfdbfe;
            color: #1e40af;
            border-radius: 8px;
            padding: 8px 12px;
            margin-bottom: 12px;
            font-size: 11px;
        }

        .email-body {
            font-family: Calibri, Arial, sans-serif;
            font-size: 11pt;
            color: #000000;
        }
        .email-table {
            border-collapse: collapse;
            width: auto;
            border: 1px solid #000000;
            font-size: 10.5pt;
        }
        .email-table th {
            background-color: #e6005c;
            color: #ffffff;
            border: 1px solid #000000;
            padding: 5px 12px;
            text-align: center;
            font-weight: bold;
            white-space: nowrap;
        }
        .email-table td {
            border: 1px solid #000000;
            padding: 4px 10px;
            text-align: center;
            background-color: #fdf6e3;
            vertical-align: middle;
            white-space: nowrap;
        }
        .email-table.excel-retained { border: none; }
        .email-table.excel-retained th,
        .email-table.excel-retained td { border: 1px solid #d1d5db; }
        .email-table .totals-row td { background-color: #ffff00; font-weight: bold; }
        .email-table .note-row td { background-color: #ffff00; font-weight: bold; }
        .email-table .note-row td.note-value {
            background-color: #ffffff;
            color: #1f4e79;
            font-weight: normal;
            text-align: left;
            padding-left: 10px;
        }
        .text-green { color: #00b050 !important; font-weight: bold; }
        .text-red { color: #ff0000 !important; font-weight: bold; }
        .bg-red-row td { background-color: #ff0000 !important; color: #ffffff !important; font-weight: bold; }
        .bg-red-row td.text-green, .bg-red-row td.text-red { color: #ffffff !important; }
    </style>
</head>
<body>

    <header class="app-header">
        <div class="header-inner">
            <div class="brand-wrap">
                <div class="brand-icon">
                    <svg fill="none" stroke="currentColor" viewBox="0 0 24 24">
                        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M3 8l7.89 5.26a2 2 0 002.22 0L21 8M5 19h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z"></path>
                    </svg>
                </div>
                <div>
                    <div class="brand-title-row">
                        <h1 class="brand-title">Rusty Email Generator</h1>
                        <span id="memoryBadge" class="badge-memory">Native Rust Engine</span>
                    </div>
                    <p class="brand-sub">Auto-saving routing, templates, fonts, signature &amp; high-speed native Excel parser</p>
                </div>
            </div>

            <div class="header-actions">
                <span id="copyFeedback" class="copy-feedback">Copied</span>
                <button onclick="copyText('emailSubject')" class="btn btn-white">Copy Subject</button>
                <button onclick="copyRichText('emailBodyContent')" class="btn btn-white">Copy Body</button>
                <button onclick="openOutlookDraft()" class="btn btn-indigo">Open in Outlook</button>
                <button onclick="batchOutlookDrafts()" class="btn btn-emerald">Batch Outlook Drafts</button>
                <button onclick="exportEML()" class="btn btn-dark">.EML</button>
                <button onclick="batchExportZip()" class="btn btn-slate">.ZIP</button>
            </div>
        </div>
    </header>

    <main class="main-container">
        <div class="layout-grid">
            <div class="col-stack">
                <div id="statusToast" class="toast toast-ok hidden">
                    <span id="statusToastMsg"></span>
                    <button onclick="document.getElementById('statusToast').classList.add('hidden')" class="toast-close">x</button>
                </div>

                <div class="card card-space">
                    <div class="row-between">
                        <span class="section-title">
                            <span class="dot-indigo"></span>
                            1. Data Sources
                        </span>
                        <div class="row-gap-sm">
                            <button onclick="toggleBubble('tableUploadBubble')" id="btnTableBubble" class="btn-pill btn-tab-indigo">
                                <span id="tableBubbleText">Table (.xlsx)</span>
                            </button>
                            <button onclick="toggleBubble('routingUploadBubble')" id="btnRoutingBubble" class="btn-pill btn-tab-slate">
                                <span id="routingBubbleText">Routing (To/CC)</span>
                            </button>
                        </div>
                    </div>

                    <div id="tableUploadBubble" class="bubble-indigo">
                        <div class="row-between">
                            <span style="font-size:11px;font-weight:700;color:#1e1b4b;">Select Table Excel (.xlsx)</span>
                            <span style="font-size:10px;color:#4f46e5;font-weight:500;">Rust OOXML streaming engine</span>
                        </div>
                        <div class="row-gap-md">
                            <button type="button" id="btnPickExcel" onclick="pickExcelFile()" class="btn-pill btn-pill-indigo">
                                Choose Excel File
                            </button>
                            <span id="excelFileLabel" style="font-size:11px;color:#475569;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;">Using sample data</span>
                        </div>
                        <label class="check-label" style="font-size:10px;color:#4338ca;padding-top:2px;">
                            <input type="checkbox" id="useExcelComMode" style="width:12px;height:12px;">
                            <span>Use Excel COM DisplayFormat for small sheets (slower, captures formula CF)</span>
                        </label>
                        <div id="sheetSelectorRow" class="hidden row-between" style="padding-top:4px;">
                            <label for="sheetSelect" style="font-size:10px;font-weight:600;color:#312e81;text-transform:uppercase;">Active Sheet:</label>
                            <select id="sheetSelect" onchange="handleSheetChange()" class="input-ctrl" style="width:auto;padding:2px 8px;font-weight:600;"></select>
                        </div>
                    </div>

                    <div id="routingUploadBubble" class="bubble-slate hidden">
                        <div class="row-between">
                            <span style="font-size:11px;font-weight:700;color:#334155;">Select Routing (.xlsx)</span>
                            <button type="button" onclick="downloadDemoRouting()" style="font-size:10px;background:#fff;border:1px solid #e2e8f0;padding:2px 8px;border-radius:9999px;color:#4f46e5;font-weight:600;">
                                Get Demo File
                            </button>
                        </div>
                        <div class="row-gap-md">
                            <button type="button" id="btnPickRouting" onclick="pickRoutingFile()" class="btn-pill btn-pill-slate">
                                Choose Routing File
                            </button>
                            <span style="font-size:10px;color:#64748b;">Auto-remembered on Windows</span>
                        </div>
                    </div>

                    <hr class="divider">

                    <div class="card-space-sm">
                        <h2 class="section-title">
                            <span class="dot-indigo"></span>
                            2. Parameters &amp; Layout
                        </h2>
                        <div class="grid-3">
                            <div>
                                <label for="regionSelect" class="field-label">Region (RSE)</label>
                                <select id="regionSelect" class="input-ctrl" style="font-weight:600;" onchange="onRegionChange()">
                                    <option value="R4">R4</option>
                                    <option value="A2">A2</option>
                                    <option value="N4">N4</option>
                                </select>
                            </div>
                            <div>
                                <label for="shortDate" class="field-label">Short Date</label>
                                <input type="text" id="shortDate" class="input-ctrl" oninput="scheduleTextRender()">
                            </div>
                            <div>
                                <label for="longDate" class="field-label">Long Date</label>
                                <input type="text" id="longDate" class="input-ctrl" oninput="scheduleTextRender()">
                            </div>
                        </div>

                        <div class="grid-2" style="padding-top:4px;">
                            <label class="check-label">
                                <input type="checkbox" id="mergeGroupCells" checked onchange="onSettingChange()">
                                <span>Merge repeated cells</span>
                            </label>
                            <label class="check-label">
                                <input type="checkbox" id="showTotalRow" checked onchange="onSettingChange()">
                                <span>Show Total row</span>
                            </label>
                            <label class="check-label">
                                <input type="checkbox" id="includeNoteRows" checked onchange="onSettingChange()">
                                <span>Include bottom notes</span>
                            </label>
                            <label class="check-label" style="font-weight:500;color:#4338ca;">
                                <input type="checkbox" id="retainExcelDesign" checked onchange="onSettingChange()">
                                <span>Retain exact Excel format</span>
                            </label>
                        </div>

                        <div class="grid-3" style="padding-top:8px;border-top:1px solid #f1f5f9;">
                            <div>
                                <label for="globalFontFamily" class="field-label">Email Font</label>
                                <select id="globalFontFamily" onchange="onSettingChange()" class="input-ctrl" style="padding:4px 6px;">
                                    <option value="Calibri, Arial, sans-serif" selected>Calibri</option>
                                    <option value="Segoe UI, Arial, sans-serif">Segoe UI</option>
                                    <option value="Arial, Helvetica, sans-serif">Arial</option>
                                    <option value="Aptos, Calibri, sans-serif">Aptos</option>
                                    <option value="Verdana, Geneva, sans-serif">Verdana</option>
                                    <option value="Tahoma, Geneva, sans-serif">Tahoma</option>
                                    <option value="Times New Roman, Times, serif">Times New Roman</option>
                                </select>
                            </div>
                            <div>
                                <label for="bodyFontSize" class="field-label">Body &amp; Sig Size</label>
                                <select id="bodyFontSize" onchange="onSettingChange()" class="input-ctrl" style="padding:4px 6px;">
                                    <option value="9pt">9 pt</option>
                                    <option value="10pt">10 pt</option>
                                    <option value="10.5pt">10.5 pt</option>
                                    <option value="11pt" selected>11 pt</option>
                                    <option value="12pt">12 pt</option>
                                    <option value="13pt">13 pt</option>
                                    <option value="14pt">14 pt</option>
                                </select>
                            </div>
                            <div>
                                <label for="tableFontSize" class="field-label">Table Font Size</label>
                                <select id="tableFontSize" onchange="onSettingChange()" class="input-ctrl" style="padding:4px 6px;">
                                    <option value="excel" selected>Match Excel</option>
                                    <option value="8.5pt">8.5 pt</option>
                                    <option value="9pt">9 pt</option>
                                    <option value="9.5pt">9.5 pt</option>
                                    <option value="10pt">10 pt</option>
                                    <option value="10.5pt">10.5 pt</option>
                                    <option value="11pt">11 pt</option>
                                    <option value="12pt">12 pt</option>
                                </select>
                            </div>
                        </div>
                    </div>
                </div>

                <div class="card card-space-sm">
                    <div class="row-between">
                        <h2 class="section-title">
                            <span class="dot-indigo"></span>
                            3. Customize Template
                        </h2>
                        <span style="font-size:10px;color:#94a3b8;">Auto-saved to disk</span>
                    </div>
                    <div class="vars-bar">
                        <span style="font-size:10px;color:#64748b;font-weight:600;text-transform:uppercase;padding:0 4px;">Variables:</span>
                        <span draggable="true" ondragstart="handleDragStart(event, '{region}')" onclick="insertVariable('{region}')" class="var-pill">{region}</span>
                        <span draggable="true" ondragstart="handleDragStart(event, '{shortDate}')" onclick="insertVariable('{shortDate}')" class="var-pill">{shortDate}</span>
                        <span draggable="true" ondragstart="handleDragStart(event, '{longDate}')" onclick="insertVariable('{longDate}')" class="var-pill">{longDate}</span>
                    </div>
                    <div>
                        <label class="field-label">Subject Line</label>
                        <input type="text" id="subjectTemplate" onfocus="lastFocusedTarget = this" ondragover="allowDrop(event)" ondrop="handleDrop(event)" class="input-ctrl" value="RE: Shelving Status of Ventrax HFA Inhaler {shortDate} of {region}" oninput="scheduleTextRender(true)">
                    </div>
                    <div>
                        <label class="field-label">Opening Body Text</label>
                        <div class="editor-toolbar">
                            <button type="button" onmousedown="event.preventDefault(); execBodyCmd('bold')" class="tb-btn" style="font-weight:700;">B</button>
                            <button type="button" onmousedown="event.preventDefault(); execBodyCmd('italic')" class="tb-btn" style="font-style:italic;font-family:Georgia,serif;">I</button>
                            <button type="button" onmousedown="event.preventDefault(); execBodyCmd('underline')" class="tb-btn" style="text-decoration:underline;">U</button>
                            <span class="tb-sep"></span>
                            <button type="button" onmousedown="event.preventDefault(); changeRichFontSize('bodyEditor', -1)" class="tb-btn" style="font-weight:600;">A-</button>
                            <button type="button" onmousedown="event.preventDefault(); changeRichFontSize('bodyEditor', 1)" class="tb-btn" style="font-weight:600;">A+</button>
                            <select onchange="applyExactFontSize('bodyEditor', this.value); this.selectedIndex=0;" class="tb-select">
                                <option value="">Size</option>
                                <option value="9pt">9 pt</option>
                                <option value="10pt">10 pt</option>
                                <option value="11pt">11 pt</option>
                                <option value="12pt">12 pt</option>
                                <option value="14pt">14 pt</option>
                                <option value="16pt">16 pt</option>
                            </select>
                            <span class="tb-sep"></span>
                            <label style="display:inline-flex;align-items:center;gap:4px;padding:2px 6px;cursor:pointer;font-size:11px;font-weight:600;color:#334155;">
                                <span style="text-decoration:underline;text-decoration-thickness:2px;" id="colorIndicator">A</span>
                                <input type="color" value="#e6005c" onchange="applyBodyColor(this.value)" style="width:14px;height:14px;padding:0;border:0;background:transparent;cursor:pointer;">
                            </label>
                            <button type="button" onmousedown="event.preventDefault(); applyBodyColor('#000000')" class="tb-dot" style="background:#000;"></button>
                            <button type="button" onmousedown="event.preventDefault(); applyBodyColor('#1f4e79')" class="tb-dot" style="background:#1f4e79;"></button>
                            <button type="button" onmousedown="event.preventDefault(); applyBodyColor('#dc2626')" class="tb-dot" style="background:#dc2626;"></button>
                            <button type="button" onmousedown="event.preventDefault(); applyBodyColor('#16a34a')" class="tb-dot" style="background:#16a34a;"></button>
                            <button type="button" onmousedown="event.preventDefault(); execBodyCmd('hiliteColor', '#fef08a')" class="tb-btn" style="background:#fef08a;font-size:10px;font-weight:700;">H</button>
                            <button type="button" onmousedown="event.preventDefault(); execBodyCmd('removeFormat'); onSettingChange();" class="tb-btn" style="margin-left:auto;font-size:10px;color:#64748b;">Clear</button>
                        </div>
                        <div id="bodyEditor" contenteditable="true" onfocus="lastFocusedTarget = this" ondragover="allowDrop(event)" ondrop="handleDrop(event)" oninput="scheduleTextRender(true)" class="rich-box">Dear Vai,<br><br>Please find below the MPE-wise shelving status of Ventrax HFA Inhaler (VHI) as of {longDate}</div>
                    </div>
                </div>

                <div class="card">
                    <div class="row-between">
                        <label class="check-label">
                            <input type="checkbox" id="includeSignature" checked onchange="onSettingChange()">
                            <span class="section-title">4. Append Signature</span>
                        </label>
                        <button onclick="toggleBubble('signatureEditorDrawer')" style="font-size:11px;font-weight:600;color:#4f46e5;background:transparent;border:none;padding:3px 8px;border-radius:9999px;">
                            Edit Details
                        </button>
                    </div>

                    <div id="signatureEditorDrawer" style="margin-top:12px;padding-top:10px;border-top:1px solid #f1f5f9;" class="card-space-sm">
                        <div class="row-between">
                            <span class="field-label" style="margin:0;">Signature Editor (Auto-Saved)</span>
                            <div class="row-gap-md">
                                <label style="font-size:10px;color:#4f46e5;font-weight:600;cursor:pointer;">
                                    + Custom Logo
                                    <input type="file" accept="image/*" class="hidden" onchange="handleSigLogoUpload(event)">
                                </label>
                                <button onclick="resetDefaultSignature()" style="font-size:10px;color:#94a3b8;background:none;border:none;">Reset</button>
                            </div>
                        </div>

                        <div class="editor-toolbar">
                            <button type="button" onmousedown="event.preventDefault(); execSigCmd('bold')" class="tb-btn" style="font-weight:700;">B</button>
                            <button type="button" onmousedown="event.preventDefault(); execSigCmd('italic')" class="tb-btn" style="font-style:italic;font-family:Georgia,serif;">I</button>
                            <button type="button" onmousedown="event.preventDefault(); execSigCmd('underline')" class="tb-btn" style="text-decoration:underline;">U</button>
                            <span class="tb-sep"></span>
                            <button type="button" onmousedown="event.preventDefault(); changeRichFontSize('sigPasteBox', -1)" class="tb-btn">A-</button>
                            <button type="button" onmousedown="event.preventDefault(); changeRichFontSize('sigPasteBox', 1)" class="tb-btn">A+</button>
                            <select onchange="applyExactFontSize('sigPasteBox', this.value); this.selectedIndex=0;" class="tb-select" style="font-size:10px;">
                                <option value="">Size</option>
                                <option value="8pt">8 pt</option>
                                <option value="9pt">9 pt</option>
                                <option value="10pt">10 pt</option>
                                <option value="11pt">11 pt</option>
                                <option value="12pt">12 pt</option>
                                <option value="14pt">14 pt</option>
                            </select>
                            <span class="tb-sep"></span>
                            <input type="color" value="#1f4e79" onchange="applySigColor(this.value)" style="width:14px;height:14px;padding:0;border:0;background:transparent;cursor:pointer;">
                            <button type="button" onmousedown="event.preventDefault(); execSigCmd('removeFormat'); onSettingChange();" class="tb-btn" style="margin-left:auto;font-size:10px;color:#64748b;">Clear</button>
                        </div>

                        <div id="sigPasteBox" contenteditable="true" oninput="scheduleSigRender(true)" class="rich-box sig-box">
                            <p style="margin: 0 0 8px 0; color: #1f4e79; font-weight: bold;">Thanks and regards,</p>
                            <p style="margin: 0; color: #595959;">
                                <span style="color: #2e75b6; font-weight: bold;">S.M. Masrakul Islam Medha</span> | Brand Executive, Strategic Brand Management | Beximco Pharmaceuticals PLC. | 19 Dhanmondi R/A, Road #7, Dhaka 1205 | Bangladesh
                            </p>
                            <p style="margin: 3px 0 0 0; color: #595959;">
                                | <strong>Cell</strong> +88 <a href="tel:+8801760021915" style="color: #954f72; text-decoration: underline;">01760021915</a> | <strong>Fax</strong> <a href="tel:+880258613888" style="color: #954f72; text-decoration: underline;">+880 2 58613888</a> | <a href="mailto:mke@bpl.net" style="color: #0563c1; text-decoration: underline;">mke@bpl.net</a> | <a href="http://www.beximcopharma.com" style="color: #0563c1; text-decoration: underline;">www.beximcopharma.com</a>
                            </p>
                        </div>

                        <div class="row-between" style="font-size:10px;color:#64748b;background:#f8fafc;padding:6px 10px;border-radius:6px;border:1px solid #e2e8f0;">
                            <label class="check-label" style="font-size:10px;font-weight:500;color:#475569;">
                                <input type="checkbox" id="autoDetectLogo" checked onchange="onSettingChange()" style="width:12px;height:12px;">
                                Auto-show Beximco Pharma logo
                            </label>
                            <button id="clearCustomLogoBtn" onclick="clearCustomSigLogo()" class="hidden" style="color:#e11d48;font-weight:600;background:none;border:none;font-size:10px;">Remove Uploaded Logo</button>
                        </div>
                    </div>
                </div>
            </div>

            <div class="col-stack">
                <div class="preview-card">
                    <div class="preview-topbar">
                        <div class="row-gap-md">
                            <span class="mac-dot" style="background:#f43f5e;"></span>
                            <span class="mac-dot" style="background:#fbbf24;"></span>
                            <span class="mac-dot" style="background:#10b981;"></span>
                            <span style="margin-left:4px;color:#cbd5e1;font-weight:600;">Live Outlook Draft Preview</span>
                        </div>
                        <span style="font-size:11px;color:#94a3b8;">Edits to To/Cc are remembered per region</span>
                    </div>

                    <div class="preview-headers">
                        <div class="header-row">
                            <span class="header-lbl">From</span>
                            <span style="color:#334155;font-weight:500;padding:2px 8px;">SBM-(MKE)-S.M. Masrakul Islam Medha</span>
                        </div>
                        <div class="header-row">
                            <span class="header-lbl">To</span>
                            <input type="text" id="emailTo" oninput="saveCurrentRoutingEdit()" class="input-ctrl" value="">
                        </div>
                        <div class="header-row">
                            <span class="header-lbl">Cc</span>
                            <input type="text" id="emailCc" oninput="saveCurrentRoutingEdit()" class="input-ctrl" value="">
                        </div>
                        <div class="header-row" style="padding-top:6px;border-top:1px solid #e2e8f0;">
                            <span class="header-lbl">Subject</span>
                            <div style="color:#0f172a;font-weight:700;font-size:14px;padding:2px 8px;" id="emailSubject"></div>
                        </div>
                    </div>

                    <div class="preview-body-wrap">
                        <div id="previewTruncateBanner" class="preview-cap-banner hidden">
                            <span id="previewTruncateMsg"></span>
                            <button type="button" onclick="toggleShowAllPreview()" class="btn-pill btn-pill-indigo" style="padding:3px 10px;">Show All Rows</button>
                        </div>
                        <div class="email-body" id="emailBodyContent">
                            <div id="dynamicBodyText" style="color:#111827;"></div>
                            <div id="tableContainer"></div>
                            <div id="signatureContainer"></div>
                        </div>
                    </div>
                </div>
            </div>
        </div>
    </main>

    <script>
        let __ipcSeq = 0;
        const __ipcPending = new Map();

        window.__resolveIpc = function(id, payload) {
            const entry = __ipcPending.get(id);
            if (!entry) return;
            __ipcPending.delete(id);
            entry.resolve(payload);
        };

        window.__rejectIpc = function(id, errMsg) {
            const entry = __ipcPending.get(id);
            if (!entry) return;
            __ipcPending.delete(id);
            entry.reject(new Error(errMsg || 'Desktop IPC error'));
        };

        function callRust(cmd, args = {}) {
            return new Promise((resolve, reject) => {
                if (!(window.ipc && window.ipc.postMessage)) {
                    reject(new Error('Desktop IPC bridge is not available.'));
                    return;
                }
                const id = ++__ipcSeq;
                __ipcPending.set(id, { resolve, reject });
                window.ipc.postMessage(JSON.stringify({ id, cmd, args }));
            });
        }

        const PREVIEW_ROW_CAP = 250;
        let showAllPreviewRows = false;
        let hasBooted = false;
        let profileLoadedFromDesktop = false;
        let lastFocusedTarget = null;
        let customSigLogoData = null;
        let regionOrder = ["R4", "A2", "N4"];
        let regionNotes = {};
        let regionHeaders = {};
        let regionHeaderStyles = {};
        let regionHeaderRows = {};
        let regionColWidths = {};
        let regionExplicitMerges = {};
        let stylePalette = [];
        let saveTimer = null;
        let textRenderTimer = null;
        let sigRenderTimer = null;
        let lastSavedJson = "";
        let isBusy = false;

        const DEFAULT_LOGO_B64 = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAMgAAAAyCAYAAAC0Z5aCAAAAAXNSR0IArs4c6QAAAARnQU1BAACxjwv8YQUAAAAJcEhZcwAADsMAAA7DAcdvqGQAAAH1SURBVGhD7djbbsIwEAXQvjfpv//puzgldk2J7e7a8gVzTCCK1x7aFv8mXGZmZiY9k05E7X/v/z9cE0wKk70qjQWwZ2YvG1PZqj5r/T53m0r/jJtL7Lq9s6lX0zZtvP1W+1c3/GjX1cZ36Z6c3H3fHq3P+/4rNq2T3m9u78+J11bT80Jq207f2+zU/tA2vN4n3eZ/y0qVwG95O/b2m1695f3/v7uL2eF1+5/hV0451Xo/rZ83t/zL4u3P92f1F8F8M/N3p8r/0M1u34eX/3/Gf1Vj9+P19vN6tq6n7X/1u/v1vP/+T6Hn5t7+Xv72Lq3H2d+bTj8/7l0L/a9t/c+f31P6X//dvdv3f8n1f2n73e/gV2xP8Gk8vj4AAAAASUVORK5CYII=";

        let routingData = {
            "R4": { to: "PSL-(NAL)-Md. Nur-A- Alam", cc: "SBM-(ALM)-Mahabub Alam.; PSL-(KNH)-Kazi Nurul Hoque; PSL-(MDR)-Masud Rana khan; PSL-(ANL)-Ahsanul Kabir;" },
            "A2": { to: "PSL-(MZO)-Md. Zakir Hossain", cc: "SBM-(ALM)-Mahabub Alam.; PSL-(KNH)-Kazi Nurul Hoque; PSL-(MDR)-Masud Rana khan; PSL-(ANL)-Ahsanul Kabir;" },
            "N4": { to: "PSL-(KMO)-Kazi Md. Mostafa", cc: "SBM-(RML)-Noor-Ul Azam Khan Romel; SBM-(ALM)-Mahabub Alam.; PSL-(KNH)-Kazi Nurul Hoque;" }
        };

        let tableData = {
            "R4": [
                { "ASE": "R410", "T.Code": "R411", "Shelving Till 15": 1, "Shelving Till 19": 3, "Shelving Till 25": 14, "Shelving Till 28": 14, "New Shelving": 0, "Remarks": "" },
                { "ASE": "R410", "T.Code": "R412", "Shelving Till 15": 1, "Shelving Till 19": 7, "Shelving Till 25": 7, "Shelving Till 28": 9, "New Shelving": 2, "Remarks": "Increased but still below 10. Need more shelving." },
                { "ASE": "R420", "T.Code": "R421", "Shelving Till 15": 4, "Shelving Till 19": 4, "Shelving Till 25": 12, "Shelving Till 28": 12, "New Shelving": 0, "Remarks": "" },
                { "ASE": "R420", "T.Code": "R423", "Shelving Till 15": 4, "Shelving Till 19": 4, "Shelving Till 25": 5, "Shelving Till 28": 13, "New Shelving": 8, "Remarks": "" }
            ],
            "A2": [
                { "RSE": "A2", "ASE": "A210", "MPE": "A211", "Total PB": 3, "Remaining PB Selection": 2 },
                { "RSE": "A2", "ASE": "A220", "MPE": "A221", "Total PB": "No PB selected", "Remaining PB Selection": "No PB selected" },
                { "RSE": "A2", "ASE": "A220", "MPE": "A222", "Total PB": "No PB selected", "Remaining PB Selection": "No PB selected" },
                { "RSE": "A2", "ASE": "A220", "MPE": "A233", "Total PB": "No PB selected", "Remaining PB Selection": "No PB selected" },
                { "RSE": "A2", "ASE": "A250", "MPE": "A251", "Total PB": 1, "Remaining PB Selection": 4 }
            ],
            "N4": [
                { "ASE": "N410", "T.Code": "N411", "Shelving Till 15": 12, "Shelving Till 19": 18, "Shelving Till 25": 20, "Shelving Till 28": 22, "New Shelving": 2, "Remarks": "" },
                { "ASE": "N420", "T.Code": "N421", "Shelving Till 15": 4, "Shelving Till 19": 10, "Shelving Till 25": 14, "Shelving Till 28": 12, "New Shelving": -2, "Remarks": "" }
            ]
        };

        function sanitizeHeaderValue(val) {
            return String(val ?? '').replace(/[\r\n]+/g, ' ').trim();
        }

        function encodeMimeSubject(subject) {
            const clean = sanitizeHeaderValue(subject);
            if (!clean) return 'Email';
            if (/^[\x20-\x7E]*$/.test(clean)) return clean;
            const bytes = new TextEncoder().encode(clean);
            let bin = '';
            for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
            return `=?UTF-8?B?${btoa(bin)}?=`;
        }

        function applyTemplateVars(templateStr, region, dateShort, dateLong, htmlEscapeValues = false) {
            const rVal = htmlEscapeValues ? escapeHtml(region) : String(region ?? '');
            const sVal = htmlEscapeValues ? escapeHtml(dateShort) : String(dateShort ?? '');
            const lVal = htmlEscapeValues ? escapeHtml(dateLong) : String(dateLong ?? '');
            return String(templateStr ?? '')
                .replace(/\{region\}/gi, () => rVal)
                .replace(/\{shortDate\}/gi, () => sVal)
                .replace(/\{longDate\}/gi, () => lVal);
        }

        function escapeHtml(val) {
            return String(val ?? '')
                .replace(/&/g, '&amp;')
                .replace(/</g, '&lt;')
                .replace(/>/g, '&gt;')
                .replace(/"/g, '&quot;');
        }

        function yieldFrame() {
            return new Promise(resolve => setTimeout(resolve, 0));
        }

        function scheduleSaveMemory() {
            clearTimeout(saveTimer);
            saveTimer = setTimeout(saveMemoryToDisk, 800);
        }

        async function saveMemoryToDisk() {
            const payload = {
                routingData,
                subjectTemplate: document.getElementById('subjectTemplate').value,
                bodyHtml: document.getElementById('bodyEditor').innerHTML,
                sigHtml: document.getElementById('sigPasteBox').innerHTML,
                includeSignature: document.getElementById('includeSignature').checked,
                autoDetectLogo: document.getElementById('autoDetectLogo').checked,
                customSigLogoData,
                globalFontFamily: document.getElementById('globalFontFamily').value,
                bodyFontSize: document.getElementById('bodyFontSize').value,
                tableFontSize: document.getElementById('tableFontSize').value,
                mergeGroupCells: document.getElementById('mergeGroupCells').checked,
                showTotalRow: document.getElementById('showTotalRow').checked,
                includeNoteRows: document.getElementById('includeNoteRows').checked,
                retainExcelDesign: document.getElementById('retainExcelDesign').checked
            };
            const serialized = JSON.stringify(payload);
            if (serialized === lastSavedJson) return;
            lastSavedJson = serialized;
            try {
                if (window.ipc && window.ipc.postMessage) {
                    await callRust('save_profile', { json: serialized });
                } else {
                    localStorage.setItem('outlook_automator_profile', serialized);
                }
            } catch (e) { console.error("Memory save error:", e); }
        }

        async function loadMemoryFromDisk() {
            let raw = null;
            try {
                if (window.ipc && window.ipc.postMessage) {
                    const res = await callRust('load_profile');
                    raw = res && res.data ? res.data : "";
                } else {
                    raw = localStorage.getItem('outlook_automator_profile');
                }
            } catch (e) { console.error("Memory load error:", e); }

            if (!raw) return;
            lastSavedJson = raw;
            try {
                const p = JSON.parse(raw);
                if (p.routingData) routingData = p.routingData;
                if (p.subjectTemplate !== undefined) document.getElementById('subjectTemplate').value = p.subjectTemplate;
                if (p.bodyHtml !== undefined) document.getElementById('bodyEditor').innerHTML = p.bodyHtml;
                if (p.sigHtml !== undefined) document.getElementById('sigPasteBox').innerHTML = p.sigHtml;
                if (p.includeSignature !== undefined) document.getElementById('includeSignature').checked = p.includeSignature;
                if (p.autoDetectLogo !== undefined) document.getElementById('autoDetectLogo').checked = p.autoDetectLogo;
                if (p.customSigLogoData) {
                    customSigLogoData = p.customSigLogoData;
                    document.getElementById('clearCustomLogoBtn').classList.remove('hidden');
                }
                if (p.globalFontFamily) {
                    const fontSel = document.getElementById('globalFontFamily');
                    const cleanVal = p.globalFontFamily.replace(/['"]/g, '');
                    const matchOpt = Array.from(fontSel.options).find(o => o.value === p.globalFontFamily || o.value === cleanVal);
                    fontSel.value = matchOpt ? matchOpt.value : fontSel.options[0].value;
                }
                if (p.bodyFontSize) {
                    const bodySel = document.getElementById('bodyFontSize');
                    const matchOpt = Array.from(bodySel.options).find(o => o.value === p.bodyFontSize);
                    if (matchOpt) bodySel.value = matchOpt.value;
                }
                if (p.tableFontSize) {
                    const tblSel = document.getElementById('tableFontSize');
                    const matchOpt = Array.from(tblSel.options).find(o => o.value === p.tableFontSize);
                    if (matchOpt) tblSel.value = matchOpt.value;
                }
                if (p.mergeGroupCells !== undefined) document.getElementById('mergeGroupCells').checked = p.mergeGroupCells;
                if (p.showTotalRow !== undefined) document.getElementById('showTotalRow').checked = p.showTotalRow;
                if (p.includeNoteRows !== undefined) document.getElementById('includeNoteRows').checked = p.includeNoteRows;
                if (p.retainExcelDesign !== undefined) document.getElementById('retainExcelDesign').checked = p.retainExcelDesign;
                const rCount = Object.keys(routingData).length;
                if (rCount > 0) document.getElementById('routingBubbleText').innerText = `Routing (${rCount})`;
            } catch (e) { console.error("Profile parse error:", e); }
        }

        function onRegionChange() {
            showAllPreviewRows = false;
            renderEmail();
        }

        function toggleShowAllPreview() {
            showAllPreviewRows = !showAllPreviewRows;
            renderEmail();
        }

        function onSettingChange() {
            renderEmail();
            scheduleSaveMemory();
        }

        function scheduleTextRender(shouldSave = false) {
            clearTimeout(textRenderTimer);
            textRenderTimer = setTimeout(() => {
                updateSubjectAndBodyOnly();
                if (shouldSave) scheduleSaveMemory();
            }, 100);
        }

        function scheduleSigRender(shouldSave = false) {
            clearTimeout(sigRenderTimer);
            sigRenderTimer = setTimeout(() => {
                const fontFamily = document.getElementById('globalFontFamily')?.value || "Calibri, Arial, sans-serif";
                const bodyFontSize = document.getElementById('bodyFontSize')?.value || "11pt";
                document.getElementById('signatureContainer').innerHTML = generateSignatureHTML(fontFamily, bodyFontSize);
                if (shouldSave) scheduleSaveMemory();
            }, 120);
        }

        function saveCurrentRoutingEdit() {
            const region = document.getElementById('regionSelect').value;
            if (!region) return;
            if (!routingData[region]) routingData[region] = {};
            routingData[region].to = document.getElementById('emailTo').value;
            routingData[region].cc = document.getElementById('emailCc').value;
            scheduleSaveMemory();
        }

        function toggleBubble(drawerId) {
            const drawers = ['tableUploadBubble', 'routingUploadBubble', 'signatureEditorDrawer'];
            drawers.forEach(id => {
                const el = document.getElementById(id);
                if (!el) return;
                if (id === drawerId) el.classList.toggle('hidden');
                else if (drawerId !== 'signatureEditorDrawer' && id !== 'signatureEditorDrawer') el.classList.add('hidden');
            });
        }

        function showStatus(msg, isError = false) {
            const toast = document.getElementById('statusToast');
            const msgEl = document.getElementById('statusToastMsg');
            toast.className = `toast ${isError ? 'toast-err' : 'toast-ok'}`;
            msgEl.innerText = msg;
            toast.classList.remove('hidden');
            clearTimeout(toast._hideTimer);
            toast._hideTimer = setTimeout(() => { toast.classList.add('hidden'); }, 5000);
        }

        function execBodyCmd(cmd, val = null) {
            const editor = document.getElementById('bodyEditor');
            editor.focus();
            document.execCommand(cmd, false, val);
            scheduleTextRender(true);
        }
        function applyBodyColor(hex) {
            document.getElementById('colorIndicator').style.textDecorationColor = hex;
            execBodyCmd('foreColor', hex);
        }
        function execSigCmd(cmd, val = null) {
            const editor = document.getElementById('sigPasteBox');
            editor.focus();
            document.execCommand(cmd, false, val);
            scheduleSigRender(true);
        }
        function applySigColor(hex) { execSigCmd('foreColor', hex); }

        function applyExactFontSize(editorId, sizeStr) {
            if (!sizeStr) return;
            const editor = document.getElementById(editorId);
            editor.focus();
            const sel = window.getSelection();
            if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return;
            const range = sel.getRangeAt(0);
            const span = document.createElement('span');
            span.style.fontSize = sizeStr;
            span.appendChild(range.extractContents());
            range.insertNode(span);
            sel.removeAllRanges();
            const newRange = document.createRange();
            newRange.selectNodeContents(span);
            sel.addRange(newRange);
            if (editorId === 'bodyEditor') scheduleTextRender(true);
            else scheduleSigRender(true);
        }

        function changeRichFontSize(editorId, delta) {
            const editor = document.getElementById(editorId);
            editor.focus();
            const sel = window.getSelection();
            if (!sel || sel.rangeCount === 0 || sel.isCollapsed) return;
            let currentPt = parseFloat(document.getElementById('bodyFontSize').value) || 11;
            const anchorEl = sel.anchorNode.nodeType === 3 ? sel.anchorNode.parentElement : sel.anchorNode;
            if (anchorEl && editor.contains(anchorEl)) {
                const px = parseFloat(window.getComputedStyle(anchorEl).fontSize);
                if (!isNaN(px)) currentPt = Math.round(px * 0.75);
            }
            const nextPt = Math.max(8, Math.min(28, currentPt + delta));
            applyExactFontSize(editorId, `${nextPt}pt`);
        }

        function handleDragStart(e, variableText) {
            e.dataTransfer.setData('text/plain', variableText);
            e.dataTransfer.effectAllowed = 'copy';
        }
        function allowDrop(e) { e.preventDefault(); e.dataTransfer.dropEffect = 'copy'; }
        function handleDrop(e) {
            e.preventDefault();
            const variableText = e.dataTransfer.getData('text/plain');
            if (!variableText) return;
            insertIntoTarget(e.currentTarget, variableText);
        }
        function insertVariable(variableText) {
            const target = lastFocusedTarget || document.getElementById('bodyEditor');
            insertIntoTarget(target, variableText);
        }
        function insertIntoTarget(target, textToInsert) {
            target.focus();
            if (target.isContentEditable) {
                document.execCommand('insertText', false, textToInsert);
            } else {
                const start = target.selectionStart || 0;
                const end = target.selectionEnd || 0;
                target.value = target.value.substring(0, start) + textToInsert + target.value.substring(end);
                target.selectionStart = target.selectionEnd = start + textToInsert.length;
            }
            scheduleTextRender(true);
        }

        function handleSigLogoUpload(event) {
            const input = event.target;
            const file = input.files[0];
            if (!file) return;
            const reader = new FileReader();
            reader.onload = function(e) {
                customSigLogoData = e.target.result;
                document.getElementById('clearCustomLogoBtn').classList.remove('hidden');
                input.value = '';
                scheduleSigRender(true);
            };
            reader.readAsDataURL(file);
        }
        function clearCustomSigLogo() {
            customSigLogoData = null;
            document.getElementById('clearCustomLogoBtn').classList.add('hidden');
            scheduleSigRender(true);
        }
        function resetDefaultSignature() {
            customSigLogoData = null;
            document.getElementById('clearCustomLogoBtn').classList.add('hidden');
            document.getElementById('sigPasteBox').innerHTML = `
                <p style="margin: 0 0 8px 0; color: #1f4e79; font-weight: bold;">Thanks and regards,</p>
                <p style="margin: 0; color: #595959;">
                    <span style="color: #2e75b6; font-weight: bold;">S.M. Masrakul Islam Medha</span> | Brand Executive, Strategic Brand Management | Beximco Pharmaceuticals PLC. | 19 Dhanmondi R/A, Road #7, Dhaka 1205 | Bangladesh
                </p>
                <p style="margin: 3px 0 0 0; color: #595959;">
                    | <strong>Cell</strong> +88 <a href="tel:+8801760021915" style="color: #954f72; text-decoration: underline;">01760021915</a> | <strong>Fax</strong> <a href="tel:+880258613888" style="color: #954f72; text-decoration: underline;">+880 2 58613888</a> | <a href="mailto:mke@bpl.net" style="color: #0563c1; text-decoration: underline;">mke@bpl.net</a> | <a href="http://www.beximcopharma.com" style="color: #0563c1; text-decoration: underline;">www.beximcopharma.com</a>
                </p>
            `;
            scheduleSigRender(true);
        }
        function getAutoLogoHTML(pastedText) {
            if (customSigLogoData) return `<div style="margin-top: 8px;"><img src="${customSigLogoData}" alt="Signature Logo" style="max-height: 38px; width: auto; display: block;"></div>`;
            const autoDetect = document.getElementById('autoDetectLogo');
            if (!autoDetect || !autoDetect.checked) return '';
            const box = document.getElementById('sigPasteBox');
            if (box && box.querySelector('img')) return '';
            const lower = pastedText.toLowerCase();
            if (lower.includes('beximco') || lower.includes('bpl.net') || lower.includes('medha')) {
                return `<div style="margin-top: 8px;"><img src="${DEFAULT_LOGO_B64}" alt="Beximco Pharma Logo" style="height: 38px; width: auto; display: block;"></div>`;
            }
            return '';
        }
        function generateSignatureHTML(fontFamily, fontSize) {
            const include = document.getElementById('includeSignature');
            if (!include || !include.checked) return '';
            const box = document.getElementById('sigPasteBox');
            if (!box) return '';
            const rawHtml = box.innerHTML.trim();
            const plainText = box.innerText.trim();
            if (!plainText && !box.querySelector('img')) return '';
            return `<br><br><div style="font-family: ${fontFamily}; font-size: ${fontSize}; color: #595959; line-height: 1.45;">${rawHtml}${getAutoLogoHTML(plainText)}</div>`;
        }

        function setBusyState(busy, label = null) {
            isBusy = busy;
            const btnPick = document.getElementById('btnPickExcel');
            const btnRouting = document.getElementById('btnPickRouting');
            const sheetSel = document.getElementById('sheetSelect');
            if (btnPick) {
                btnPick.disabled = busy;
                btnPick.innerText = busy ? (label || "Loading...") : "Choose Excel File";
            }
            if (btnRouting) btnRouting.disabled = busy;
            if (sheetSel) sheetSel.disabled = busy;
        }

        async function applyParsedWorkbookResult(res) {
            if (!res || res.cancelled) return;
            if (!res.ok) {
                showStatus(res.error || "Failed to parse Excel file.", true);
                return;
            }
            if (res.fileName) {
                document.getElementById('excelFileLabel').innerText = res.fileName;
            }
            const sheetSelect = document.getElementById('sheetSelect');
            sheetSelect.innerHTML = '';
            (res.sheetNames || []).forEach(name => {
                const opt = document.createElement('option');
                opt.value = name;
                opt.text = name;
                if (name === res.activeSheet) opt.selected = true;
                sheetSelect.appendChild(opt);
            });
            document.getElementById('sheetSelectorRow').classList.toggle('hidden', (res.sheetNames || []).length <= 1);

            tableData = res.tableData || {};
            regionOrder = res.regionOrder || Object.keys(tableData);
            regionNotes = res.regionNotes || {};
            regionHeaders = res.regionHeaders || {};
            regionHeaderStyles = res.regionHeaderStyles || {};
            regionHeaderRows = res.regionHeaderRows || {};
            regionColWidths = res.regionColWidths || {};
            regionExplicitMerges = res.regionExplicitMerges || {};
            stylePalette = res.stylePalette || [];
            showAllPreviewRows = false;

            if (res.extractedRouting) {
                for (const reg in res.extractedRouting) {
                    if (!routingData[reg]) routingData[reg] = {};
                    if (res.extractedRouting[reg].to) routingData[reg].to = res.extractedRouting[reg].to;
                    if (res.extractedRouting[reg].cc) routingData[reg].cc = res.extractedRouting[reg].cc;
                }
            }

            const select = document.getElementById('regionSelect');
            select.innerHTML = '';
            regionOrder.forEach(region => {
                const option = document.createElement('option');
                option.value = region;
                option.text = region;
                select.appendChild(option);
            });

            if (regionOrder.length > 0) {
                const totalRows = regionOrder.reduce((acc, r) => acc + (tableData[r]?.length || 0), 0);
                renderEmail();
                scheduleSaveMemory();
                document.getElementById('tableBubbleText').innerText = `Table (${regionOrder.length} RSE)`;
                const eng = res.engineUsed ? ` via ${res.engineUsed}` : "";
                showStatus(`Loaded '${res.activeSheet}' (${regionOrder.length} regions, ${totalRows} rows)${eng}!`);
            } else {
                document.getElementById('tableBubbleText').innerText = "Table (0 RSE)";
                renderEmail();
                showStatus("No valid region rows found in this sheet.", true);
            }
        }

        async function pickExcelFile() {
            if (isBusy) return;
            setBusyState(true, "Reading Excel...");
            const useExcelCom = document.getElementById('useExcelComMode')?.checked || false;
            try {
                const res = await callRust('pick_and_parse_excel', { useExcelCom });
                await applyParsedWorkbookResult(res);
            } catch (err) {
                showStatus("Error reading Excel file: " + err.message, true);
            } finally {
                setBusyState(false);
            }
        }

        async function handleSheetChange() {
            if (isBusy) return;
            const sheetName = document.getElementById('sheetSelect').value;
            const useExcelCom = document.getElementById('useExcelComMode')?.checked || false;
            setBusyState(true, "Loading sheet...");
            showStatus(`Loading sheet '${sheetName}'...`);
            try {
                const res = await callRust('parse_current_sheet', { sheetName, useExcelCom });
                await applyParsedWorkbookResult(res);
            } catch (err) {
                showStatus("Error loading sheet: " + err.message, true);
            } finally {
                setBusyState(false);
            }
        }

        async function pickRoutingFile() {
            if (isBusy) return;
            setBusyState(true, "Loading...");
            try {
                const res = await callRust('pick_and_parse_routing');
                if (!res || res.cancelled) return;
                if (!res.ok) { showStatus(res.error || "Routing import failed.", true); return; }
                for (const reg in res.routing) {
                    if (!routingData[reg]) routingData[reg] = {};
                    if (res.routing[reg].to) routingData[reg].to = res.routing[reg].to;
                    if (res.routing[reg].cc) routingData[reg].cc = res.routing[reg].cc;
                }
                renderEmail();
                saveMemoryToDisk();
                if (res.count > 0) {
                    document.getElementById('routingBubbleText').innerText = `Routing (${res.count})`;
                    document.getElementById('routingUploadBubble').classList.add('hidden');
                    showStatus(`Saved routing (To/CC) for ${res.count} regions to Windows memory!`);
                } else {
                    showStatus("No routing rows found in that file.", true);
                }
            } catch (err) {
                showStatus("Error reading routing file: " + err.message, true);
            } finally {
                setBusyState(false);
            }
        }

        async function downloadDemoRouting() {
            if (isBusy) return;
            isBusy = true;
            try {
                const res = await callRust('save_demo_routing');
                if (res) showStatus("Saved Demo_Routing_Template.xlsx!");
            } catch (err) {
                showStatus("Error saving demo file: " + err.message, true);
            } finally {
                isBusy = false;
            }
        }

        function generateTableHTML(region, fontFamily, tableFontSize, maxRows = null) {
            const fullData = tableData[region];
            if (!fullData || fullData.length === 0) {
                return "<p style='color:#e11d48;font-style:italic;'>No data available for this region.</p>";
            }

            const excludeKeys = ['to', 'cc', 'isredrow', 'cc: zsi', 'fixed cc', '_styles', '_s', '_h', '_istotalrow'];
            const columns = regionHeaders[region] || Object.keys(fullData[0]).filter(key => !excludeKeys.includes(key.toLowerCase().trim()));
            const mergeEnabled = document.getElementById('mergeGroupCells')?.checked ?? true;
            const showTotalRow = document.getElementById('showTotalRow')?.checked ?? true;
            const includeNotes = document.getElementById('includeNoteRows')?.checked ?? true;
            const retainDesign = document.getElementById('retainExcelDesign')?.checked ?? false;

            const hasExcelTotalRow = fullData.some(r => r._isTotalRow);
            const allExplicitMerges = regionExplicitMerges[region] || [];
            const visibleIndices = [];
            for (let i = 0; i < fullData.length; i++) {
                if (!showTotalRow && fullData[i]._isTotalRow) continue;
                visibleIndices.push(i);
                if (maxRows && visibleIndices.length >= maxRows) break;
            }
            const data = visibleIndices.map(i => fullData[i]);
            const explicitMerges = visibleIndices.map(i => allExplicitMerges[i] || {});

            const notes = includeNotes ? (regionNotes[region] || []) : [];
            const flaggedCodes = new Set();
            notes.forEach(n => {
                String(n.detail || '').split(/[,;\s]+/).forEach(tok => { if (tok.trim()) flaggedCodes.add(tok.trim().toUpperCase()); });
            });

            const totals = {};
            const isColumnNumeric = {};
            columns.forEach(col => {
                totals[col] = 0;
                let hasNum = false;
                const isMetaCol = /code|ase|rse|mpe|territory|specialty|speciality|remarks/i.test(col);
                if (!isMetaCol) {
                    for (let i = 0; i < fullData.length; i++) {
                        if (fullData[i]._isTotalRow) continue;
                        const v = fullData[i][col];
                        const num = Number(v);
                        if (v !== undefined && v !== null && String(v).trim() !== '' && Number.isFinite(num)) {
                            totals[col] += num;
                            hasNum = true;
                        }
                    }
                }
                isColumnNumeric[col] = hasNum;
            });

            const cellMap = Array.from({ length: data.length }, () => {
                const obj = {};
                columns.forEach(col => { obj[col] = { rs: 1, cs: 1 }; });
                return obj;
            });

            if (mergeEnabled) {
                for (let r = 0; r < data.length; r++) {
                    const mRow = explicitMerges[r] || {};
                    for (let cIdx = 0; cIdx < columns.length; cIdx++) {
                        const col = columns[cIdx];
                        const info = mRow[col];
                        if (!info || info.covered) continue;
                        if (!cellMap[r][col]) continue;
                        const maxRs = Math.min(info.rs || 1, data.length - r);
                        const wantCs = info.cs || 1;
                        let actualCs = 1;
                        while (
                            actualCs < wantCs &&
                            cIdx + actualCs < columns.length &&
                            (mRow[columns[cIdx + actualCs]]?.covered)
                        ) {
                            actualCs++;
                        }
                        if (maxRs > 1 || actualCs > 1) {
                            cellMap[r][col] = { rs: maxRs, cs: actualCs };
                            for (let rr = r; rr < r + maxRs; rr++) {
                                for (let cc = cIdx; cc < cIdx + actualCs; cc++) {
                                    if (rr === r && cc === cIdx) continue;
                                    cellMap[rr][columns[cc]] = null;
                                }
                            }
                        }
                    }
                }

                if (!retainDesign) {
                    for (let r = 0; r < data.length; r++) {
                        let cIdx = 0;
                        while (cIdx < columns.length) {
                            const col = columns[cIdx];
                            if (!cellMap[r][col] || cellMap[r][col].cs > 1 || cellMap[r][col].rs > 1) { cIdx++; continue; }
                            const val = String(data[r][col] ?? '').trim();
                            const numCheck = val.replace(/[,%$\s]/g, '');
                            if (val === '' || (numCheck !== '' && !isNaN(numCheck)) || /code|ase|rse|mpe|remarks/i.test(col)) { cIdx++; continue; }

                            let cs = 1;
                            while (cIdx + cs < columns.length) {
                                const nextCol = columns[cIdx + cs];
                                if (!cellMap[r][nextCol] || cellMap[r][nextCol].cs > 1 || cellMap[r][nextCol].rs > 1) break;
                                const nextVal = String(data[r][nextCol] ?? '').trim();
                                if (nextVal === val) cs++;
                                else break;
                            }
                            if (cs > 1) {
                                cellMap[r][col].cs = cs;
                                for (let k = 1; k < cs; k++) cellMap[r][columns[cIdx + k]] = null;
                            }
                            cIdx += cs;
                        }
                    }
                }

                const hierarchyCols = new Set(['rse', 'region', 'ase', 'specialty', 'speciality', 'zone', 'territory']);
                columns.forEach((col, cIdx) => {
                    if (!hierarchyCols.has(col.toLowerCase())) return;
                    let r = 0;
                    while (r < data.length) {
                        const cellInfo = cellMap[r][col];
                        if (!cellInfo || cellInfo.rs > 1 || cellInfo.cs > 1 || data[r]._isTotalRow) { r++; continue; }
                        const val = String(data[r][col] ?? '').trim();
                        if (val === '') { r++; continue; }

                        const parentSig = columns.slice(0, cIdx).map(pCol => String(data[r][pCol] ?? '').trim()).join('|');
                        let span = 1;
                        while (r + span < data.length) {
                            const nextInfo = cellMap[r + span][col];
                            if (!nextInfo || nextInfo.rs > 1 || nextInfo.cs > 1 || data[r + span]._isTotalRow) break;
                            const nextVal = String(data[r + span][col] ?? '').trim();
                            const nextParentSig = columns.slice(0, cIdx).map(pCol => String(data[r + span][pCol] ?? '').trim()).join('|');
                            if (nextVal === val && nextParentSig === parentSig) span++;
                            else break;
                        }
                        if (span > 1) {
                            cellMap[r][col].rs = span;
                            for (let k = 1; k < span; k++) {
                                cellMap[r + k][col] = null;
                            }
                        }
                        r += span;
                    }
                });
            }

            const getCellStyle = (rowObj, colName) => {
                if (!rowObj) return {};
                if (rowObj._s && rowObj._s[colName] !== undefined) {
                    return stylePalette[rowObj._s[colName]] || {};
                }
                if (rowObj._styles && rowObj._styles[colName]) {
                    return rowObj._styles[colName];
                }
                return {};
            };

            const matchExcelFont = retainDesign && tableFontSize === "excel";
            const cssTableFontSize = tableFontSize === "excel" ? "10.5pt" : tableFontSize;
            const colWidths = regionColWidths[region] || {};

            const appendExcelStyleProps = (arr, st, isHeader, colWidthPx) => {
                if (!st) return;
                if (isHeader) {
                    if (st.bold === false) arr.push(`font-weight: normal`);
                } else {
                    if (st.bold) arr.push(`font-weight: bold`);
                }
                if (st.italic) arr.push(`font-style: italic`);
                if (st.underline && st.strike) arr.push(`text-decoration: underline line-through`);
                else if (st.underline) arr.push(`text-decoration: underline`);
                else if (st.strike) arr.push(`text-decoration: line-through`);
                if (matchExcelFont) {
                    if (st.fs) arr.push(`font-size: ${st.fs}`);
                    if (st.ff) {
                        const safeFf = String(st.ff).replace(/["'<>;&]/g, '');
                        if (safeFf) arr.push(`font-family: '${safeFf}', ${fontFamily}`);
                    }
                }
                if (st.va) arr.push(`vertical-align: ${st.va}`);
                if (st.wrap) {
                    arr.push(`white-space: normal`, `word-wrap: normal`, `overflow-wrap: normal`);
                    if (colWidthPx && colWidthPx >= 85) {
                        const padded = colWidthPx + 24;
                        arr.push(`max-width: ${padded}px`);
                    }
                }
            };

            const parts = [];
            const tableCls = retainDesign ? "email-table excel-retained" : "email-table";
            parts.push(`<table class="${tableCls}" style="font-family: ${fontFamily}; font-size: ${cssTableFontSize};"><thead>`);

            const multiHdrRows = (retainDesign && regionHeaderRows[region] && regionHeaderRows[region].length > 1)
                ? regionHeaderRows[region]
                : null;

            if (multiHdrRows) {
                multiHdrRows.forEach(hRow => {
                    parts.push(`<tr>`);
                    hRow.forEach(cell => {
                        const hs = cell.style || {};
                        const thParts = [
                            `background-color: ${hs.bg || "#ffffff"}`,
                            `color: ${hs.color || "#000000"}`,
                            `text-align: ${hs.align || "center"}`
                        ];
                        appendExcelStyleProps(thParts, hs, true, null);
                        if (hs.bt) thParts.push(`border-top: ${hs.bt}`);
                        if (hs.br) thParts.push(`border-right: ${hs.br}`);
                        if (hs.bb) thParts.push(`border-bottom: ${hs.bb}`);
                        if (hs.bl) thParts.push(`border-left: ${hs.bl}`);
                        const rsA = cell.rs && cell.rs > 1 ? ` rowspan="${cell.rs}"` : '';
                        const csA = cell.cs && cell.cs > 1 ? ` colspan="${cell.cs}"` : '';
                        const inner = cell.html ? cell.html : escapeHtml(cell.text || '').replace(/\n/g, '<br>');
                        parts.push(`<th${rsA}${csA} style="${thParts.join("; ")};">${inner}</th>`);
                    });
                    parts.push(`</tr>`);
                });
            } else {
                parts.push(`<tr>`);
                columns.forEach(col => {
                    let thStyle = "";
                    if (retainDesign) {
                        const hs = (regionHeaderStyles[region] && regionHeaderStyles[region][col]) ? regionHeaderStyles[region][col] : {};
                        const thParts = [
                            `background-color: ${hs.bg || "#ffffff"}`,
                            `color: ${hs.color || "#000000"}`,
                            `text-align: ${hs.align || "center"}`
                        ];
                        appendExcelStyleProps(thParts, hs, true, colWidths[col] || null);
                        if (hs.bt) thParts.push(`border-top: ${hs.bt}`);
                        if (hs.br) thParts.push(`border-right: ${hs.br}`);
                        if (hs.bb) thParts.push(`border-bottom: ${hs.bb}`);
                        if (hs.bl) thParts.push(`border-left: ${hs.bl}`);
                        thStyle = thParts.join("; ") + ";";
                    }
                    parts.push(`<th style="${thStyle}">${escapeHtml(col).replace(/\n/g, '<br>')}</th>`);
                });
                parts.push(`</tr>`);
            }
            parts.push(`</thead><tbody>`);

            for (let rIdx = 0; rIdx < data.length; rIdx++) {
                const row = data[rIdx];
                const rowClass = (!retainDesign && row.isRedRow) ? " class='bg-red-row'" : "";
                parts.push(`<tr${rowClass}>`);
                for (let cIdx = 0; cIdx < columns.length; cIdx++) {
                    const col = columns[cIdx];
                    const info = cellMap[rIdx][col];
                    if (mergeEnabled && info === null) continue;

                    const val = row[col] !== undefined ? row[col] : '';
                    const rsAttr = (mergeEnabled && info && info.rs > 1) ? ` rowspan="${info.rs}"` : '';
                    const csAttr = (mergeEnabled && info && info.cs > 1) ? ` colspan="${info.cs}"` : '';

                    let cellClass = "";
                    let inlineStyles = [];

                    if (retainDesign) {
                        const cs = getCellStyle(row, col);
                        inlineStyles.push(`background-color: ${cs.bg || '#ffffff'}`);
                        inlineStyles.push(`color: ${cs.color || '#000000'}`);
                        if (cs.align) inlineStyles.push(`text-align: ${cs.align}`);
                        const wPx = (!info || info.cs <= 1) ? (colWidths[col] || null) : null;
                        appendExcelStyleProps(inlineStyles, cs, false, wPx);
                        let bt = cs.bt;
                        let br = cs.br;
                        let bb = cs.bb;
                        let bl = cs.bl;
                        if (mergeEnabled && info && info.rs > 1) {
                            const botRow = data[Math.min(data.length - 1, rIdx + info.rs - 1)];
                            const botCs = getCellStyle(botRow, col);
                            if (botCs.bb) bb = botCs.bb;
                        }
                        if (mergeEnabled && info && info.cs > 1) {
                            const rightCol = columns[Math.min(columns.length - 1, cIdx + info.cs - 1)];
                            const rightCs = getCellStyle(row, rightCol);
                            if (rightCs.br) br = rightCs.br;
                        }
                        if (bt) inlineStyles.push(`border-top: ${bt}`);
                        if (br) inlineStyles.push(`border-right: ${br}`);
                        if (bb) inlineStyles.push(`border-bottom: ${bb}`);
                        if (bl) inlineStyles.push(`border-left: ${bl}`);
                    } else {
                        if (col.toLowerCase().includes('new shelving') || col.toLowerCase() === 'new') {
                            const num = parseFloat(val);
                            if (num > 0) cellClass = "text-green";
                            else if (num <= 0) cellClass = "text-red";
                        }
                        if (/no pb selected/i.test(String(val))) {
                            cellClass = "text-red";
                        }
                        if (/^(mpe|t\.?code)$/i.test(col) && flaggedCodes.has(String(val).trim().toUpperCase())) {
                            cellClass = "text-red";
                        }
                        if (col.toLowerCase() === 'remarks') {
                            inlineStyles.push('text-align: left', 'padding-left: 10px');
                        }
                    }

                    const clsAttr = cellClass ? ` class="${cellClass}"` : '';
                    const styleAttr = inlineStyles.length > 0 ? ` style="${inlineStyles.join('; ')};"` : '';
                    const innerHtml = (retainDesign && row._h && row._h[col])
                        ? row._h[col]
                        : escapeHtml(val).replace(/\n/g, '<br>');
                    parts.push(`<td${rsAttr}${csAttr}${clsAttr}${styleAttr}>${innerHtml}</td>`);
                }
                parts.push(`</tr>`);
            }

            if (showTotalRow && !hasExcelTotalRow) {
                parts.push(`<tr class="totals-row">`);
                columns.forEach((col, index) => {
                    if (index === 0) parts.push(`<td>${escapeHtml(region)} Total</td>`);
                    else if (isColumnNumeric[col]) parts.push(`<td>${Math.round(totals[col] * 10000) / 10000}</td>`);
                    else parts.push(`<td></td>`);
                });
                parts.push(`</tr>`);
            }

            if (notes.length > 0) {
                const labelSpan = Math.min(3, Math.max(1, Math.floor(columns.length / 2)));
                const detailSpan = Math.max(1, columns.length - labelSpan);
                notes.forEach(n => {
                    parts.push(`<tr class="note-row"><td colspan="${labelSpan}">${escapeHtml(n.label)}</td><td colspan="${detailSpan}" class="note-value">${escapeHtml(n.detail)}</td></tr>`);
                });
            }

            parts.push(`</tbody></table>`);
            return parts.join('');
        }

        function updateSubjectAndBodyOnly() {
            const region = document.getElementById('regionSelect').value || "N/A";
            const dateShort = document.getElementById('shortDate').value || "";
            const dateLong = document.getElementById('longDate').value || "";
            const fontFamily = document.getElementById('globalFontFamily')?.value || "Calibri, Arial, sans-serif";
            const bodyFontSize = document.getElementById('bodyFontSize')?.value || "11pt";

            const subjectTemplate = document.getElementById('subjectTemplate').value || "";
            const bodyTemplateHtml = document.getElementById('bodyEditor').innerHTML || "";

            const finalSubject = applyTemplateVars(subjectTemplate, region, dateShort, dateLong, false);
            const finalBody = applyTemplateVars(bodyTemplateHtml, region, dateShort, dateLong, true);

            document.getElementById('emailSubject').innerText = finalSubject;

            const emailBodyEl = document.getElementById('emailBodyContent');
            emailBodyEl.style.fontFamily = fontFamily;
            emailBodyEl.style.fontSize = bodyFontSize;

            const dynamicBodyEl = document.getElementById('dynamicBodyText');
            dynamicBodyEl.style.fontFamily = fontFamily;
            dynamicBodyEl.style.fontSize = bodyFontSize;
            dynamicBodyEl.innerHTML = finalBody + '<br><br>';
        }

        function renderEmail() {
            const region = document.getElementById('regionSelect').value || "N/A";
            const fontFamily = document.getElementById('globalFontFamily')?.value || "Calibri, Arial, sans-serif";
            const bodyFontSize = document.getElementById('bodyFontSize')?.value || "11pt";
            const tableFontSize = document.getElementById('tableFontSize')?.value || "10.5pt";

            updateSubjectAndBodyOnly();

            const routing = routingData[region] || { to: "", cc: "" };
            const toEl = document.getElementById('emailTo');
            const ccEl = document.getElementById('emailCc');
            if (document.activeElement !== toEl) toEl.value = routing.to || "";
            if (document.activeElement !== ccEl) ccEl.value = routing.cc || "";

            const rowsInRegion = (tableData[region] || []).length;
            const banner = document.getElementById('previewTruncateBanner');
            const bannerMsg = document.getElementById('previewTruncateMsg');
            const maxPreview = showAllPreviewRows ? null : PREVIEW_ROW_CAP;

            if (rowsInRegion > PREVIEW_ROW_CAP) {
                banner.classList.remove('hidden');
                const btn = banner.querySelector('button');
                if (showAllPreviewRows) {
                    bannerMsg.innerText = `Showing all ${rowsInRegion} rows in preview.`;
                    btn.innerText = `Cap Preview to ${PREVIEW_ROW_CAP} Rows`;
                } else {
                    bannerMsg.innerText = `Previewing first ${PREVIEW_ROW_CAP} of ${rowsInRegion} rows for fast speed. All ${rowsInRegion} rows are included in Outlook / .EML / .ZIP.`;
                    btn.innerText = `Show All ${rowsInRegion} Rows`;
                }
            } else {
                banner.classList.add('hidden');
            }

            document.getElementById('tableContainer').innerHTML = generateTableHTML(region, fontFamily, tableFontSize, maxPreview);
            document.getElementById('signatureContainer').innerHTML = generateSignatureHTML(fontFamily, bodyFontSize);
        }

        function buildFullEmailBodyForRegion(region) {
            const dateShort = document.getElementById('shortDate').value || "";
            const dateLong = document.getElementById('longDate').value || "";
            const bodyTemplateHtml = document.getElementById('bodyEditor').innerHTML || "";
            const fontFamily = document.getElementById('globalFontFamily')?.value || "Calibri, Arial, sans-serif";
            const bodyFontSize = document.getElementById('bodyFontSize')?.value || "11pt";
            const tableFontSize = document.getElementById('tableFontSize')?.value || "10.5pt";
            const finalBody = applyTemplateVars(bodyTemplateHtml, region, dateShort, dateLong, true);
            const tableHtml = generateTableHTML(region, fontFamily, tableFontSize, null);
            const sigHtml = generateSignatureHTML(fontFamily, bodyFontSize);
            return `<div style="font-family: ${fontFamily}; font-size: ${bodyFontSize};">${finalBody}<br><br>${tableHtml}${sigHtml}</div>`;
        }

        function buildEmailStyles(fontFamily, bodyFontSize, tableFontSize) {
            const safeTableFontSize = tableFontSize === "excel" ? "10.5pt" : tableFontSize;
            return `
                <style>
                    body { font-family: ${fontFamily}; font-size: ${bodyFontSize}; color: #000000; }
                    table { border-collapse: collapse; width: auto; border: 1px solid #000000; font-family: ${fontFamily}; font-size: ${safeTableFontSize}; }
                    th { background-color: #e6005c; color: #ffffff; border: 1px solid #000000; padding: 5px 12px; text-align: center; font-weight: bold; white-space: nowrap; }
                    td { border: 1px solid #000000; padding: 4px 10px; text-align: center; background-color: #fdf6e3; vertical-align: middle; white-space: nowrap; }
                    table.excel-retained { border: none; }
                    table.excel-retained th, table.excel-retained td { border: 1px solid #d1d5db; }
                    .totals-row td { background-color: #ffff00; font-weight: bold; }
                    .note-row td { background-color: #ffff00; font-weight: bold; }
                    .note-row td.note-value { background-color: #ffffff; color: #1f4e79; font-weight: normal; text-align: left; padding-left: 10px; }
                    .text-green { color: #00b050 !important; font-weight: bold; }
                    .text-red { color: #ff0000 !important; font-weight: bold; }
                    .bg-red-row td { background-color: #ff0000 !important; color: #ffffff !important; font-weight: bold; }
                    .bg-red-row td.text-green, .bg-red-row td.text-red { color: #ffffff !important; }
                </style>
            `;
        }

        async function openOutlookDraft() {
            if (isBusy) return;
            const region = document.getElementById('regionSelect').value || "N/A";
            const to = document.getElementById('emailTo').value || '';
            const cc = document.getElementById('emailCc').value || '';
            const subject = document.getElementById('emailSubject').innerText || 'Email';
            const fontFamily = document.getElementById('globalFontFamily')?.value || "Calibri, Arial, sans-serif";
            const bodyFontSize = document.getElementById('bodyFontSize')?.value || "11pt";
            const tableFontSize = document.getElementById('tableFontSize')?.value || "10.5pt";
            const fullBody = buildFullEmailBodyForRegion(region);
            const fullHtml = `<!DOCTYPE html><html><head><meta charset="utf-8">${buildEmailStyles(fontFamily, bodyFontSize, tableFontSize)}</head><body>${fullBody}</body></html>`;

            isBusy = true;
            showStatus("Opening draft in Microsoft Outlook...");
            try {
                const res = await callRust('open_outlook_draft', { to, cc, subject, html: fullHtml });
                if (res === "OK") showStatus("Opened draft directly in Microsoft Outlook!");
                else showStatus(res, true);
            } catch (err) {
                showStatus("Outlook error: " + err.message, true);
            } finally {
                isBusy = false;
            }
        }

        async function batchOutlookDrafts() {
            if (isBusy) return;
            const regions = regionOrder.length ? regionOrder : Object.keys(tableData);
            if (regions.length === 0) { showStatus("No data available.", true); return; }

            isBusy = true;
            showStatus(`Preparing ${regions.length} drafts in Microsoft Outlook...`);
            try {
                const dateShort = document.getElementById('shortDate').value || "";
                const dateLong = document.getElementById('longDate').value || "";
                const subjectTemplate = document.getElementById('subjectTemplate').value || "";
                const fontFamily = document.getElementById('globalFontFamily')?.value || "Calibri, Arial, sans-serif";
                const bodyFontSize = document.getElementById('bodyFontSize')?.value || "11pt";
                const tableFontSize = document.getElementById('tableFontSize')?.value || "10.5pt";
                const styles = buildEmailStyles(fontFamily, bodyFontSize, tableFontSize);

                const drafts = [];
                for (let i = 0; i < regions.length; i++) {
                    const region = regions[i];
                    if (!tableData[region] || tableData[region].length === 0) continue;
                    const routing = routingData[region] || { to: "", cc: "" };
                    const finalSubject = applyTemplateVars(subjectTemplate, region, dateShort, dateLong, false);
                    const fullBody = buildFullEmailBodyForRegion(region);
                    const fullHtml = `<!DOCTYPE html><html><head><meta charset="utf-8">${styles}</head><body>${fullBody}</body></html>`;
                    drafts.push({ to: routing.to || "", cc: routing.cc || "", subject: finalSubject, html: fullHtml });
                    if (i % 5 === 4) await yieldFrame();
                }
                if (drafts.length === 0) {
                    showStatus("No rows available for Outlook drafts.", true);
                    return;
                }
                const res = await callRust('batch_outlook_drafts', { drafts });
                if (typeof res === 'string' && res.startsWith("OK:")) showStatus(res.slice(3));
                else showStatus(String(res), true);
            } catch (err) {
                showStatus("Outlook batch error: " + err.message, true);
            } finally {
                isBusy = false;
            }
        }

        function showFeedback() {
            const feedback = document.getElementById('copyFeedback');
            feedback.style.opacity = '1';
            setTimeout(() => { feedback.style.opacity = '0'; }, 2000);
        }
        function copyText(elementId) {
            const text = document.getElementById(elementId).innerText;
            const ta = document.createElement("textarea");
            ta.value = text;
            document.body.appendChild(ta);
            ta.select();
            document.execCommand('copy');
            document.body.removeChild(ta);
            showFeedback();
        }
        function copyRichText(elementId) {
            const region = document.getElementById('regionSelect').value || "N/A";
            const fullData = tableData[region] || [];
            let targetEl = document.getElementById(elementId);
            let tempEl = null;

            if (fullData.length > PREVIEW_ROW_CAP && !showAllPreviewRows) {
                tempEl = document.createElement('div');
                tempEl.className = 'email-body';
                tempEl.style.position = 'fixed';
                tempEl.style.left = '-99999px';
                tempEl.style.top = '0';
                tempEl.innerHTML = buildFullEmailBodyForRegion(region);
                document.body.appendChild(tempEl);
                targetEl = tempEl;
            }

            try {
                const sel = window.getSelection();
                const range = document.createRange();
                range.selectNodeContents(targetEl);
                sel.removeAllRanges();
                sel.addRange(range);
                document.execCommand('copy');
                sel.removeAllRanges();
                if (tempEl) {
                    showStatus(`Copied full email body (all ${fullData.length} rows)!`);
                }
                showFeedback();
            } finally {
                if (tempEl && tempEl.parentNode) {
                    tempEl.parentNode.removeChild(tempEl);
                }
            }
        }

        async function exportEML() {
            if (isBusy) return;
            const region = document.getElementById('regionSelect').value || "N/A";
            const to = sanitizeHeaderValue(document.getElementById('emailTo').value || '');
            const cc = sanitizeHeaderValue(document.getElementById('emailCc').value || '');
            const subject = sanitizeHeaderValue(document.getElementById('emailSubject').innerText || 'Email') || 'Email';
            const fontFamily = document.getElementById('globalFontFamily')?.value || "Calibri, Arial, sans-serif";
            const bodyFontSize = document.getElementById('bodyFontSize')?.value || "11pt";
            const tableFontSize = document.getElementById('tableFontSize')?.value || "10.5pt";
            const fullBody = buildFullEmailBodyForRegion(region);
            const fullHtml = `<!DOCTYPE html><html><head><meta charset="utf-8">${buildEmailStyles(fontFamily, bodyFontSize, tableFontSize)}</head><body>${fullBody}</body></html>`;
            const emlContent = [`To: ${to}`, `Cc: ${cc}`, `Subject: ${encodeMimeSubject(subject)}`, `X-Unsent: 1`, `Content-Type: text/html; charset="utf-8"`, ``, fullHtml].join('\r\n');
            const filename = `${subject.replace(/[^a-z0-9]/gi, '_').substring(0, 150) || 'email'}.eml`;

            isBusy = true;
            try {
                const res = await callRust('save_text_file', { defaultName: filename, content: emlContent });
                if (res) showStatus("Saved .EML file!");
            } catch (err) {
                showStatus("Save .EML error: " + err.message, true);
            } finally {
                isBusy = false;
            }
        }

        async function batchExportZip() {
            if (isBusy) return;
            const regions = regionOrder.length ? regionOrder : Object.keys(tableData);
            if (regions.length === 0) { showStatus("No data available to export.", true); return; }

            isBusy = true;
            try {
                const dateShort = document.getElementById('shortDate').value || "";
                const dateLong = document.getElementById('longDate').value || "";
                const subjectTemplate = document.getElementById('subjectTemplate').value || "";
                const fontFamily = document.getElementById('globalFontFamily')?.value || "Calibri, Arial, sans-serif";
                const bodyFontSize = document.getElementById('bodyFontSize')?.value || "11pt";
                const tableFontSize = document.getElementById('tableFontSize')?.value || "10.5pt";
                const emailStyles = buildEmailStyles(fontFamily, bodyFontSize, tableFontSize);

                const items = [];
                for (let i = 0; i < regions.length; i++) {
                    const region = regions[i];
                    const data = tableData[region];
                    if (!data || data.length === 0) continue;
                    const routing = routingData[region] || { to: "", cc: "" };
                    const finalSubject = applyTemplateVars(subjectTemplate, region, dateShort, dateLong, false);
                    const fullBody = buildFullEmailBodyForRegion(region);
                    const fullHtml = `<!DOCTYPE html><html><head><meta charset="utf-8">${emailStyles}</head><body>${fullBody}</body></html>`;
                    const cleanTo = sanitizeHeaderValue(routing.to || '');
                    const cleanCc = sanitizeHeaderValue(routing.cc || '');
                    const emlContent = [`To: ${cleanTo}`, `Cc: ${cleanCc}`, `Subject: ${encodeMimeSubject(finalSubject)}`, `X-Unsent: 1`, `Content-Type: text/html; charset="utf-8"`, ``, fullHtml].join('\r\n');
                    const safeReg = region.replace(/[^a-z0-9_-]/gi, '_');
                    const safeSubj = sanitizeHeaderValue(finalSubject).replace(/[^a-z0-9]/gi, '_').substring(0, 150) || 'email';
                    items.push({
                        name: `${safeSubj}_${safeReg}.eml`,
                        content: emlContent
                    });
                    if (i % 5 === 4) await yieldFrame();
                }
                if (items.length === 0) {
                    showStatus("No rows available to export.", true);
                    return;
                }

                const zipName = `Batch_Emails_${dateShort.replace(/\./g, '_')}.zip`;
                const res = await callRust('save_batch_zip', { defaultName: zipName, items });
                if (res && res.ok) showStatus(`Saved Batch ZIP (${res.count} emails)!`);
            } catch (err) {
                showStatus("Save .ZIP error: " + err.message, true);
            } finally {
                isBusy = false;
            }
        }

        function initializeDates() {
            const today = new Date();
            const dd = String(today.getDate()).padStart(2, '0');
            const mm = String(today.getMonth() + 1).padStart(2, '0');
            const yy = String(today.getFullYear()).slice(-2);
            document.getElementById('shortDate').value = `${dd}.${mm}.${yy}`;
            const months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
            document.getElementById('longDate').value = `${today.getDate()} ${months[today.getMonth()]} ${today.getFullYear()}`;
        }

        async function syncDesktopProfile() {
            if (profileLoadedFromDesktop) return;
            if (window.ipc && window.ipc.postMessage) {
                profileLoadedFromDesktop = true;
                const badge = document.getElementById('memoryBadge');
                if (badge) badge.innerText = "Windows Memory Active";
                await loadMemoryFromDisk();
                renderEmail();
            }
        }

        function bootUiImmediately() {
            if (!hasBooted) {
                hasBooted = true;
                initializeDates();
                renderEmail();
            }
            syncDesktopProfile();
        }

        window.addEventListener('DOMContentLoaded', bootUiImmediately);
        setTimeout(bootUiImmediately, 50);
    </script>
</body>
</html>
"####;
