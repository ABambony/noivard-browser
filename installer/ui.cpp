// Native Unicode NSIS plug-in. NSIS owns all file and registry operations.
// Only the UI thread touches controls, GDI+ objects or the message loop.
#include <windows.h>
#include <commctrl.h>
#include <objidl.h>
#include <gdiplus.h>
#include <shlwapi.h>
#include <shellapi.h>
#include <strsafe.h>
#include <algorithm>
#include <cmath>
#include <cwchar>

using namespace Gdiplus;
namespace {
constexpr int Width = 864, Height = 536, Divide = 390, Left = 432, Span = 390;
constexpr wchar_t Class[] = L"NOIVARDSetup";
constexpr UINT Stage = WM_APP + 1, Result = WM_APP + 2;
enum ButtonId {
    Primary = 101,
    Secondary,
    Shortcut,
    Close,
    Minimize,
    Graphite,
    Ice,
    Ember,
    Runtime,
    CopyFolder
};
enum Mode { Install, Update, Repair, Remove };
enum Page { Welcome, Working, Done, Failed };
struct Box {
    int x, y, w, h;
};
struct Control {
    int id;
    Box area;
};
constexpr Control Controls[] = {
    {Primary, {Left, 405, Span, 52}},    {Secondary, {Left, 464, Span, 42}},
    {CopyFolder, {Left, 205, Span, 59}}, {Shortcut, {Left, 277, Span, 54}},
    {Runtime, {Left, 334, Span, 36}},    {Graphite, {232, 464, 42, 44}},
    {Ice, {274, 464, 42, 44}},           {Ember, {316, 464, 42, 44}},
    {Minimize, {782, 6, 36, 36}},        {Close, {820, 6, 36, 36}},
};
constexpr const wchar_t *Titles[] = {L"Установка", L"Обновление", L"Восстановление", L"Удаление"};
constexpr const wchar_t *Actions[] = {L"Установить", L"Обновить", L"Восстановить", L"Удалить"};
constexpr const wchar_t *Themes[] = {L"Графит", L"Лёд", L"Огонь"};
constexpr const wchar_t *Keys[] = {L"mono", L"ice", L"ember"};

HINSTANCE instance;
struct Session {
    wchar_t version[48], old[48], folder[1024];
    Mode mode;
    bool shortcut, chooseTheme;
    int theme;
    HANDLE confirmed, thread;
    HWND window;
    bool canceled, launch;
} job;

// Keep the stream alive as required by GDI+.
struct Picture {
    IStream *stream = nullptr;
    Image *image = nullptr;
    bool read(int id) {
        HRSRC info = FindResource(instance, MAKEINTRESOURCE(id), RT_RCDATA);
        if (!info)
            return false;
        auto bytes = static_cast<const BYTE *>(LockResource(LoadResource(instance, info)));
        if (!bytes)
            return false;
        stream = SHCreateMemStream(bytes, SizeofResource(instance, info));
        if (stream)
            image = Image::FromStream(stream);
        return image && image->GetLastStatus() == Ok;
    }
    ~Picture() {
        delete image;
        if (stream)
            stream->Release();
    }
};

// Share a fully painted frame between the parent and its child buttons.
// Repainting a child must not erase or render the entire window again.
struct Surface {
    HDC dc = nullptr;
    HBITMAP bitmap = nullptr;
    HGDIOBJ original = nullptr;
    bool create(HDC target, int width, int height) {
        dc = CreateCompatibleDC(target);
        bitmap = CreateCompatibleBitmap(target, width, height);
        if (!dc || !bitmap) {
            reset();
            return false;
        }
        original = SelectObject(dc, bitmap);
        if (!original) {
            reset();
            return false;
        }
        return true;
    }
    void reset() {
        if (original)
            SelectObject(dc, original);
        if (bitmap)
            DeleteObject(bitmap);
        if (dc)
            DeleteDC(dc);
        original = nullptr;
        bitmap = nullptr;
        dc = nullptr;
    }
    ~Surface() { reset(); }
};
struct Window {
    Page page = Welcome;
    unsigned closeChecks = 0;
    bool blocked = false, keyboard = false, runtime = false, dirty = true;
    int copied = 0;
    int step = 0, hot = 0, down = 0;
    float scale = 1;
    Picture mark, word;
    Surface art, frame;
    int px(int n) const { return static_cast<int>(std::lround(scale * n)); }
};
Window *ui; // UI thread only
#include "paint.h"

void paint(HWND h, HDC dc, int control = 0) {
    int width = ui->px(Width), height = ui->px(Height);
    auto &art = ui->art;
    auto &frame = ui->frame;
    if (!art.dc) {
        if (!art.create(dc, ui->px(Divide), height))
            return;
        Graphics g(art.dc);
        prepare(g);
        artwork(g);
        ui->dirty = true;
    }
    if (!frame.dc && !frame.create(dc, width, height))
        return;
    if (ui->dirty) {
        BitBlt(frame.dc, 0, 0, ui->px(Divide), height, art.dc, 0, 0, SRCCOPY);
        Graphics g(frame.dc);
        prepare(g);
        content(h, g);
        g.Flush(FlushIntentionSync);
        ui->dirty = false;
    }
    Box box = {0, 0, Width, Height};
    for (auto &c : Controls)
        if (c.id == control)
            box = c.area;
    BitBlt(dc, 0, 0, ui->px(box.x + box.w) - ui->px(box.x), ui->px(box.y + box.h) - ui->px(box.y), frame.dc,
           ui->px(box.x), ui->px(box.y), SRCCOPY);
}
void redraw() {
    ui->dirty = true;
    InvalidateRect(job.window, nullptr, FALSE);
}
void layout(HWND h) {
    for (const auto &c : Controls) {
        auto r = c.area;
        SetWindowPos(GetDlgItem(h, c.id), nullptr, ui->px(r.x), ui->px(r.y),
                     ui->px(r.x + r.w) - ui->px(r.x), ui->px(r.y + r.h) - ui->px(r.y),
                     SWP_NOZORDER | SWP_NOACTIVATE);
    }
    // A rounded region also works without Windows 11 DWM corner support.
    int radius = ui->px(32);
    auto region = CreateRoundRectRgn(0, 0, ui->px(Width) + 1, ui->px(Height) + 1, radius, radius);
    if (!SetWindowRgn(h, region, TRUE))
        DeleteObject(region);
    ui->art.reset();
    ui->frame.reset();
    redraw();
}
void refresh(HWND h) {
    ui->dirty = true;
    wchar_t title[128];
    const auto state = ui->page;
    const auto caption = state == Done      ? L"Готово"
                         : state == Failed  ? L"Ошибка"
                         : state == Working ? L"В процессе"
                                            : Titles[job.mode];
    StringCchPrintf(title, 128, L"NOIVARD Browser — %s", caption);
    for (auto &c : Controls) {
        auto child = GetDlgItem(h, c.id);
        auto name = label(c.id);
        if (*name)
            SetWindowText(child, name);
        ShowWindow(child, *name ? SW_SHOWNA : SW_HIDE);
    }
    SetWindowText(h, title);
    redraw();
}
void focus(HWND h, int id) { SetFocus(GetDlgItem(h, id)); }
// Microsoft documents these two EdgeUpdate keys. The x86 NSIS process
// already sees the 32-bit HKLM view on 64-bit Windows.
bool hasRuntime() {
    constexpr auto key =
        L"Software\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    for (HKEY root : {HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE}) {
        wchar_t version[64] = {};
        DWORD size = sizeof(version);
        if (RegGetValue(root, key, L"pv", RRF_RT_REG_SZ, nullptr, version, &size) == ERROR_SUCCESS &&
            StrCmpLogicalW(version, L"0.0.0.0") > 0 && version[0] >= L'0' && version[0] <= L'9')
            return true;
    }
    return false;
}
bool copyFolder(HWND h) {
    size_t bytes = (wcslen(job.folder) + 1) * sizeof(wchar_t);
    HGLOBAL handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
    if (!handle)
        return false;
    void *ptr = GlobalLock(handle);
    bool ok = false;
    if (ptr) {
        CopyMemory(ptr, job.folder, bytes);
        GlobalUnlock(handle);
        if (OpenClipboard(h)) {
            ok = EmptyClipboard() && SetClipboardData(CF_UNICODETEXT, handle);
            CloseClipboard();
        }
    }
    if (!ok)
        GlobalFree(handle);
    return ok;
}
// Older browsers launch the interactive wizard. Request normal shutdown of
// this installation only. Browser confirmations (including downloads) still apply.
bool requestBrowserClose(HWND h) {
    wchar_t target[1200];
    if (FAILED(StringCchPrintfW(target, ARRAYSIZE(target), L"%s\\NOIVARD.exe", job.folder)))
        return false;
    if (MessageBoxW(h,
                    L"Закрыть окна NOIVARD и продолжить обновление?\n\n"
                    L"Сохраните введённый текст. Если восстановление вкладок было выключено, "
                    L"старая версия не сохранит открытые сайты. Приватные вкладки будут закрыты.",
                    L"NOIVARD", MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) != IDYES)
        return false;
    bool requested = false;
    HWND window = nullptr;
    while ((window = FindWindowExW(nullptr, window, L"NOIVARDWindow", nullptr)) != nullptr) {
        DWORD pid = 0;
        GetWindowThreadProcessId(window, &pid);
        HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
        if (!process)
            continue;
        wchar_t image[1200];
        DWORD size = ARRAYSIZE(image);
        if (QueryFullProcessImageNameW(process, 0, image, &size) && !_wcsicmp(target, image)) {
            if (PostMessageW(window, WM_CLOSE, 0, 0))
                requested = true;
        }
        CloseHandle(process);
    }
    return requested;
}

void act(HWND h, int id) {
    if (id == Minimize) {
        ShowWindow(h, SW_MINIMIZE);
        return;
    }
    if (ui->page == Working)
        return;
    if (id == Secondary || id == Close || (id == Primary && ui->page != Welcome)) {
        job.canceled = ui->page == Welcome;
        job.launch = ui->page == Done && job.mode != Remove && id == Primary;
        DestroyWindow(h);
        return;
    }
    if (ui->page != Welcome)
        return;
    if (id == Primary) {
        if (FindWindow(L"NOIVARDWindow", nullptr)) {
            if (ui->closeChecks)
                return;
            if (job.mode == Update && requestBrowserClose(h) && SetTimer(h, 2, 200, nullptr))
                ui->closeChecks = 150;
            ui->blocked = true;
            refresh(h);
            focus(h, Primary);
            return;
        }
        ui->page = Working;
        ui->hot = ui->down = 0;
        refresh(h);
        SetFocus(h);
        UpdateWindow(h);
        SetEvent(job.confirmed);
    } else if (id == Shortcut && job.mode != Remove) {
        job.shortcut = !job.shortcut;
        SetWindowText(GetDlgItem(h, id), label(id));
        redraw();
    } else if (id >= Graphite && id <= Ember && job.chooseTheme) {
        job.theme = id - Graphite;
        ui->art.reset();
        refresh(h);
    } else if (id == CopyFolder) {
        ui->copied = copyFolder(h) ? 1 : -1;
        SetTimer(h, 1, 2200, nullptr);
        redraw();
    } else if (id == Runtime && !ui->runtime) {
        ShellExecute(h, L"open", L"https://developer.microsoft.com/microsoft-edge/webview2/", nullptr,
                     nullptr, SW_SHOWNORMAL);
    }
}
LRESULT CALLBACK buttonProc(HWND h, UINT m, WPARAM w, LPARAM l, UINT_PTR id, DWORD_PTR) {
    switch (m) {
    case WM_ERASEBKGND:
        return 1;
    case WM_PRINT:
    case WM_PRINTCLIENT:
        paint(job.window, reinterpret_cast<HDC>(w), id);
        return 0;
    case WM_PAINT: {
        PAINTSTRUCT ps;
        HDC dc = BeginPaint(h, &ps);
        paint(job.window, dc, id);
        EndPaint(h, &ps);
        return 0;
    }
    case WM_MOUSEMOVE:
        if (ui->hot != int(id)) {
            ui->hot = int(id);
            TRACKMOUSEEVENT t = {sizeof(t), TME_LEAVE, h, 0};
            TrackMouseEvent(&t);
            redraw();
        }
        break;
    case WM_MOUSELEAVE:
        if (ui->hot == int(id)) {
            ui->hot = 0;
            redraw();
        }
        break;
    case WM_LBUTTONDOWN:
        ui->keyboard = false;
        ui->down = int(id);
        redraw();
        break;
    case WM_CAPTURECHANGED:
    case WM_LBUTTONUP:
        ui->down = 0;
        redraw();
        break;
    case WM_SETFOCUS:
    case WM_KILLFOCUS:
        redraw();
        break;
    case WM_SETCURSOR:
        SetCursor(LoadCursor(nullptr, IDC_HAND));
        return TRUE;
    case WM_NCDESTROY:
        RemoveWindowSubclass(h, buttonProc, id);
        break;
    }
    return DefSubclassProc(h, m, w, l);
}
float fit(UINT dpi, const RECT &area) {
    return std::min(
        {dpi / 96.f, (area.right - area.left - 16.f) / Width, (area.bottom - area.top - 16.f) / Height});
}
LRESULT CALLBACK proc(HWND h, UINT m, WPARAM w, LPARAM l) {
    switch (m) {
    case WM_PRINT:
    case WM_PRINTCLIENT:
        paint(h, reinterpret_cast<HDC>(w));
        return 0;
    case WM_PAINT: {
        PAINTSTRUCT ps;
        HDC dc = BeginPaint(h, &ps);
        paint(h, dc);
        EndPaint(h, &ps);
        return 0;
    }
    case WM_CTLCOLORBTN:
        return reinterpret_cast<LRESULT>(GetStockObject(NULL_BRUSH));
    case WM_DRAWITEM: {
        auto item = reinterpret_cast<DRAWITEMSTRUCT *>(l);
        paint(h, item->hDC, item->CtlID);
        return TRUE;
    }
    case WM_ERASEBKGND:
        return 1;
    case WM_LBUTTONDOWN:
        if (HIWORD(l) < ui->px(55) || LOWORD(l) < ui->px(Divide)) {
            ReleaseCapture();
            SendMessage(h, WM_NCLBUTTONDOWN, HTCAPTION, 0);
        }
        return 0;
    case WM_TIMER:
        if (w == 2 && ui->closeChecks) {
            const bool closed = FindWindow(L"NOIVARDWindow", nullptr) == nullptr;
            if (--ui->closeChecks == 0 || closed) {
                KillTimer(h, 2);
                ui->closeChecks = 0;
                refresh(h);
                if (closed && ui->page == Welcome)
                    act(h, Primary);
            }
        }
        if (w == 1) {
            KillTimer(h, 1);
            ui->copied = 0;
            redraw();
        }
        return 0;
    case WM_ACTIVATE:
        if (LOWORD(w) != WA_INACTIVE && h == job.window && !ui->runtime && hasRuntime()) {
            ui->runtime = true;
            ShowWindow(GetDlgItem(h, Runtime), SW_HIDE);
            redraw();
        }
        break;
    case WM_COMMAND:
        if (HIWORD(w) == BN_CLICKED && l && GetDlgItem(h, LOWORD(w)) == reinterpret_cast<HWND>(l))
            act(h, LOWORD(w));
        return 0;
    case WM_DPICHANGED: {
        RECT r = *reinterpret_cast<RECT *>(l);
        MONITORINFO monitor = {};
        monitor.cbSize = sizeof(monitor);
        if (GetMonitorInfo(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &monitor)) {
            ui->scale = fit(LOWORD(w), monitor.rcWork);
            SetWindowPos(h, nullptr, r.left, r.top, ui->px(Width), ui->px(Height),
                         SWP_NOZORDER | SWP_NOACTIVATE);
            layout(h);
        }
        return 0;
    }
    case Stage:
        ui->step = int(w);
        redraw();
        UpdateWindow(h);
        return 0;
    case Result:
        ui->page = w ? Done : Failed;
        refresh(h);
        focus(h, Primary);
        return 0;
    case WM_CLOSE:
        act(h, Close);
        return 0;
    case WM_DESTROY:
        PostQuitMessage(0);
        return 0;
    }
    return DefWindowProc(h, m, w, l);
}

void run() {
    Window state;
    ui = &state;
    ui->runtime = hasRuntime();
    if (!ui->word.read(12) || !ui->mark.read(11))
        return;
    RECT area = {};
    if (!SystemParametersInfo(SPI_GETWORKAREA, 0, &area, 0))
        return;
    ui->scale = fit(GetDpiForSystem(), area);
    auto width = ui->px(Width), height = ui->px(Height);
    HWND h =
        CreateWindowEx(WS_EX_APPWINDOW, Class, L"NOIVARD Browser", WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX,
                       (area.left + area.right - width) / 2, (area.top + area.bottom - height) / 2, width,
                       height, nullptr, nullptr, instance, nullptr);
    if (!h)
        return;
    job.window = h;
    for (const auto &c : Controls) {
        HWND child = CreateWindowEx(0, L"BUTTON", L"", WS_CHILD | WS_TABSTOP | BS_OWNERDRAW, 0, 0, 0, 0, h,
                                    reinterpret_cast<HMENU>(c.id), instance, nullptr);
        if (!child || !SetWindowSubclass(child, buttonProc, c.id, 0)) {
            DestroyWindow(h);
            return;
        }
    }
    layout(h);
    refresh(h);
    ShowWindow(h, SW_SHOW);
    SetForegroundWindow(h);
    focus(h, job.mode == Remove ? Secondary : Primary);
    MSG msg;
    while (GetMessage(&msg, nullptr, 0, 0) > 0) {
        if (msg.message == WM_KEYDOWN) {
            ui->keyboard = true;
            switch (msg.wParam) {
            case VK_TAB:
                SetFocus(GetNextDlgTabItem(h, GetFocus() == h ? nullptr : GetFocus(),
                                           GetKeyState(VK_SHIFT) < 0));
                redraw();
                continue;
            case VK_ESCAPE:
                act(h, Close);
                continue;
            case VK_RETURN:
                if (!(msg.lParam & (1L << 30)) && GetFocus() != h)
                    act(h, GetDlgCtrlID(GetFocus()));
                continue;
            }
        }
        TranslateMessage(&msg);
        DispatchMessage(&msg);
    }
}
DWORD WINAPI uiThread(void *) {
    auto com = CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED);
    ULONG_PTR token;
    GdiplusStartupInput input;
    input.SuppressExternalCodecs = TRUE;
    if (GdiplusStartup(&token, &input, nullptr) == Ok) {
        WNDCLASS wc = {};
        wc.lpfnWndProc = proc;
        wc.hInstance = instance;
        wc.lpszClassName = Class;
        wc.hIcon = LoadIcon(instance, MAKEINTRESOURCE(1));
        wc.hCursor = LoadCursor(nullptr, IDC_ARROW);
        if (RegisterClass(&wc)) {
            run();
            UnregisterClass(Class, instance);
        }
        GdiplusShutdown(token);
    }
    if (SUCCEEDED(com))
        CoUninitialize();
    return 0;
}

// NSIS Unicode plug-in ABI. The installer owns stack nodes via GlobalAlloc.
struct Node {
    Node *next;
    wchar_t text[1];
};
struct Stack {
    int size;
    Node **top;
    template <size_t N> void pop(wchar_t (&value)[N]) {
        Node *node = *top;
        if (!node) {
            value[0] = 0;
            return;
        }
        StringCchCopy(value, N, node->text);
        *top = node->next;
        GlobalFree(node);
    }
    void push(const wchar_t *value) {
        auto node = static_cast<Node *>(GlobalAlloc(GPTR, sizeof(Node) + size * sizeof(wchar_t)));
        if (!node)
            return;
        StringCchCopy(node->text, size, value);
        node->next = *top;
        *top = node;
    }
};
void cleanup() {
    if (job.thread)
        CloseHandle(job.thread);
    if (job.confirmed)
        CloseHandle(job.confirmed);
    job.thread = job.confirmed = nullptr;
}
} // namespace

BOOL WINAPI DllMain(HINSTANCE dll, DWORD reason, LPVOID) {
    if (reason == DLL_PROCESS_ATTACH)
        instance = dll;
    return TRUE;
}
#define ENTRY(name)                                                                                        \
    extern "C" __declspec(dllexport) void __cdecl name(HWND, int size, wchar_t *, Node **top, void *)
ENTRY(Begin) {
    Stack args{size, top};
    wchar_t mode[16], link[4], theme[4];
    args.pop(mode);
    args.pop(job.version);
    args.pop(job.old);
    args.pop(link);
    args.pop(job.folder);
    args.pop(theme);
    job.mode = !wcscmp(mode, L"remove")        ? Remove
               : !job.old[0]                   ? Install
               : !wcscmp(job.old, job.version) ? Repair
                                               : Update;
    job.shortcut = link[0] == L'1';
    job.chooseTheme = theme[0] == L'1' && job.mode == Install;
    job.confirmed = CreateEvent(nullptr, TRUE, FALSE, nullptr);
    if (job.confirmed)
        job.thread = CreateThread(nullptr, 0, uiThread, nullptr, 0, nullptr);
    if (job.thread) {
        HANDLE handles[] = {job.confirmed, job.thread};
        if (WaitForMultipleObjects(2, handles, FALSE, INFINITE) == WAIT_OBJECT_0) {
            args.push(job.chooseTheme ? Keys[job.theme] : L"-");
            args.push(job.shortcut ? L"1" : L"0");
            return;
        }
    }
    cleanup();
    args.push(L"-");
    args.push(job.canceled ? L"cancel" : L"error");
}
ENTRY(Step) {
    Stack args{size, top};
    wchar_t s[4];
    args.pop(s);
    if (job.thread && s[0] >= L'1' && s[0] <= L'3')
        PostMessage(job.window, Stage, s[0] - L'0', 0);
}
ENTRY(Finish) {
    Stack args{size, top};
    wchar_t result[16];
    args.pop(result);
    if (job.thread) {
        PostMessage(job.window, Result, !wcscmp(result, L"ok"), 0);
        WaitForSingleObject(job.thread, INFINITE);
        cleanup();
    }
    args.push(job.launch ? L"1" : L"0");
}
