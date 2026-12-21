// Logical coordinates. Original transparent chrome artwork at up to 1200 px,
// custom vector linework for each of the browser's three wave themes.
constexpr ARGB White = 0xfff6f6f9, Muted = 0xffb7b7c1, Ink = 0xff151518, Line = 0xff35353b;
constexpr ARGB Tint[] = {0xffd8d9e4, 0xffa7d9ff, 0xffffae81};
constexpr ARGB Glow[] = {0xff34343e, 0xff154775, 0xff7c2a18};
constexpr ARGB Base[] = {0xff141419, 0xff0b1829, 0xff23120f};
constexpr ARGB Dark[] = {0xff09090c, 0xff060b13, 0xff100909};

const wchar_t *label(int id) {
    bool welcome = ui->page == Welcome, remove = job.mode == Remove;
    switch (id) {
    case Close:
        return ui->page == Working ? L"" : L"Закрыть окно";
    case Minimize:
        return L"Свернуть";
    case Primary:
        if (welcome)
            return ui->closeChecks ? L"Ожидание…" : ui->blocked ? L"Повторить" : Actions[job.mode];
        if (ui->page == Working)
            return L"";
        if (ui->page == Failed || remove)
            return L"Закрыть";
        return L"Запустить браузер";
    case Secondary:
        if (welcome)
            return L"Отмена";
        if (ui->page == Done && !remove)
            return L"Закрыть";
        break;
    case Shortcut:
        if (welcome && !remove)
            return job.shortcut ? L"Ярлык на рабочем столе включён" : L"Ярлык на рабочем столе выключен";
        break;
    case CopyFolder:
        return welcome ? L"Копировать путь к папке установки" : L"";
    case Runtime:
        if (welcome && !remove && !ui->blocked && !ui->runtime)
            return L"Скачать WebView2 у Microsoft";
        break;
    case Graphite:
    case Ice:
    case Ember:
        if (welcome && job.chooseTheme) {
            static constexpr const wchar_t *current[] = {L"Графит выбран", L"Лёд выбран", L"Огонь выбран"};
            return id - Graphite == job.theme ? current[job.theme] : Themes[id - Graphite];
        }
        break;
    }
    return L"";
}

void prepare(Graphics &g) {
    g.ScaleTransform(ui->scale, ui->scale);
    g.SetSmoothingMode(SmoothingModeAntiAlias);
    g.SetTextRenderingHint(TextRenderingHintAntiAliasGridFit);
    g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
}
void text(Graphics &g, Box b, const wchar_t *s, int size = 15, ARGB color = White, bool bold = false,
          StringAlignment align = StringAlignmentNear, bool path = false) {
    Font font(bold ? L"Segoe UI Semibold" : L"Segoe UI", float(size), FontStyleRegular, UnitPixel);
    StringFormat fmt(StringFormat::GenericTypographic());
    fmt.SetFormatFlags(StringFormatFlagsNoWrap);
    fmt.SetTrimming(path ? StringTrimmingEllipsisPath : StringTrimmingEllipsisCharacter);
    fmt.SetAlignment(align);
    fmt.SetLineAlignment(StringAlignmentCenter);
    SolidBrush brush(color);
    g.DrawString(s, -1, &font, RectF(float(b.x), float(b.y), float(b.w), float(b.h)), &fmt, &brush);
}
void center(Graphics &g, Box b, const wchar_t *s, int size, ARGB color, bool bold = true) {
    text(g, b, s, size, color, bold, StringAlignmentCenter);
}
void roundPath(GraphicsPath &p, Box b, int r) {
    int d = r * 2;
    p.AddArc(b.x, b.y, d, d, 180, 90);
    p.AddArc(b.x + b.w - d, b.y, d, d, 270, 90);
    p.AddArc(b.x + b.w - d, b.y + b.h - d, d, d, 0, 90);
    p.AddArc(b.x, b.y + b.h - d, d, d, 90, 90);
    p.CloseFigure();
}
void panel(Graphics &g, Box b, int r, ARGB color) {
    GraphicsPath p;
    roundPath(p, b, r);
    SolidBrush fill(color);
    g.FillPath(&fill, &p);
}
void stroke(Graphics &g, Box b, int r, ARGB color, float width = 1.f) {
    GraphicsPath p;
    roundPath(p, b, r);
    Pen pen(color, width);
    g.DrawPath(&pen, &p);
}
void line(Graphics &g, int x, int y, int x2, int y2, ARGB color, float w = 1.5f) {
    Pen p(color, w);
    p.SetLineCap(LineCapRound, LineCapRound, DashCapRound);
    g.DrawLine(&p, x, y, x2, y2);
}
void circle(Graphics &g, int x, int y, int r, ARGB color) {
    SolidBrush fill(color);
    g.FillEllipse(&fill, x - r, y - r, 2 * r, 2 * r);
}
void check(Graphics &g, int x, int y, int r, ARGB color) {
    line(g, x - r, y, x - r / 4, y + r * 2 / 3, color, 2);
    line(g, x - r / 4, y + r * 2 / 3, x + r, y - r * 2 / 3, color, 2);
}

void artwork(Graphics &g) {
    int t = job.theme;
    LinearGradientBrush bg(Point(0, 0), Point(0, Height), Dark[t], Base[t]);
    g.FillRectangle(&bg, 0, 0, Divide + 1, Height + 1);
    GraphicsPath ellipse;
    ellipse.AddEllipse(-270, -74, 949, 780);
    PathGradientBrush aura(&ellipse);
    aura.SetCenterColor(Glow[t]);
    Color edge(0, 0, 0, 0);
    INT count = 1;
    aura.SetSurroundColors(&edge, &count);
    g.FillPath(&aura, &ellipse);

    // Two ribbons cross at different angles. Increasing spacing toward their
    // tails leaves the wordmark unobscured at all display scales.
    for (int i = 0; i < 48; i++) {
        float v = i / 47.f;
        Color strand((Tint[t] & 0xffffff) | (DWORD(36 + 87 * v) << 24));
        Pen pen(strand, 0.83f);
        g.DrawBezier(&pen, -12.f, 282.f + v * 123, 151.f, 442.f + v * 42, 249.f, 159.f + v * 192, 404.f,
                     307.f + v * 103);
    }
    for (int i = 0; i < 38; i++) {
        float v = i / 37.f;
        Color strand((Tint[t] & 0xffffff) | (DWORD(118 - 91 * v) << 24));
        Pen pen(strand, 0.93f);
        g.DrawBezier(&pen, -12.f, 377.f - v * 27, 150.f, 216.f + v * 135, 223.f, 485.f - v * 165, 404.f,
                     335.f + v * 69);
    }
    LinearGradientBrush shade(Point(0, 337), Point(0, Height), 0x0007080b, Dark[t]);
    g.FillRectangle(&shade, 0, 338, Divide + 1, Height - 338);
    g.DrawImage(ui->mark.image, 30, 28, 26, 23);
    text(g, {66, 26, 290, 28}, L"N O I V A R D   S T U D I O", 11, 0xffdedee5, true);
    g.DrawImage(ui->word.image, 36, 124, 318, 106);
    center(g, {0, 219, Divide, 28}, L"B   R   O   W   S   E   R", 13, 0xffe6e6ef);
}

void themeChoices(Graphics &g) {
    text(g, {34, 457, 190, 26}, L"Фон новой вкладки", 15, White, true);
    text(g, {34, 482, 190, 24}, Themes[job.theme], 14, Tint[job.theme]);
    for (int i = 0; i < 3; i++) {
        int x = 253 + i * 42;
        LinearGradientBrush shade(Point(x - 10, 472), Point(x + 10, 499), Tint[i], Glow[i]);
        g.FillEllipse(&shade, x - 13, 473, 26, 26);
        if (i == job.theme || ui->hot == Graphite + i) {
            Pen border(i == job.theme ? White : Muted, 1.6f);
            g.DrawEllipse(&border, x - 17, 469, 34, 34);
        }
        if (i == job.theme)
            check(g, x, 486, 5, White);
    }
}
void windowsVersion(Graphics &g) {
    SolidBrush b(0xffc2c2ca);
    for (int j = 0; j < 2; j++)
        for (int i = 0; i < 2; i++)
            g.FillRectangle(&b, Left + 9 * i, 70 + 9 * j, 7, 7);
    wchar_t v[136];
    if (job.mode == Update && ui->page == Welcome)
        StringCchPrintf(v, 136, L"Windows x64    /    %s  →  %s", job.old, job.version);
    else
        StringCchPrintf(v, 136, L"Windows x64    /    %s", job.version);
    text(g, {Left + 28, 62, Span - 28, 31}, v, 14, Muted, true);
}
void folder(Graphics &g) {
    auto x = Left + 2;
    Point p[] = {{x, 229},      {x, 215},      {x + 7, 215}, {x + 10, 218},
                 {x + 20, 218}, {x + 20, 231}, {x, 231},     {x, 229}};
    Pen outline(0xffd0d0d9, 1.7f);
    outline.SetLineJoin(LineJoinRound);
    g.DrawLines(&outline, p, 8);
    auto heading = ui->copied > 0   ? L"Путь скопирован"
                   : ui->copied < 0 ? L"Не удалось скопировать путь"
                                    : L"Папка установки";
    text(g, {Left + 38, 210, Span - 38, 26}, heading, 16, White, true);
    auto color = ui->hot == CopyFolder ? White : Muted;
    text(g, {Left + 38, 236, Span - 38, 24}, L"%LOCALAPPDATA%\\Programs\\NOIVARD Browser", 13, color);
    int cx = Left + Span - 19;
    if (ui->copied > 0)
        check(g, cx, 224, 7, Tint[job.theme]);
    else {
        stroke(g, {cx - 8, 215, 11, 12}, 2, color, 1.5f);
        panel(g, {cx - 3, 220, 11, 12}, 2, Ink);
        stroke(g, {cx - 3, 220, 11, 12}, 2, color, 1.5f);
    }
}
void welcome(Graphics &g) {
    const wchar_t *heading[] = {L"Установка NOIVARD", L"Обновление NOIVARD", L"Восстановление",
                                L"Удаление NOIVARD"};
    const wchar_t *desc[] = {L"Браузер появится в меню «Пуск».", L"Новая версия заменит текущую.",
                             L"Файлы браузера будут установлены заново.",
                             L"Браузер и его ярлыки будут удалены."};
    const wchar_t *detail[] = {
        L"Права администратора не нужны.", L"Закладки, настройки и история сохранятся.",
        L"Настройки, закладки и история сохранятся.", L"Профиль и скачанные файлы останутся."};
    text(g, {Left, 99, Span, 45}, heading[job.mode], 32, White, true);
    text(g, {Left, 150, Span, 24}, desc[job.mode], 15, Muted);
    text(g, {Left, 173, Span, 24}, detail[job.mode], 15, Muted);
    folder(g);
    if (job.mode != Remove) {
        line(g, Left, 271, Left + Span, 271, Line, 1);
        stroke(g, {Left + 2, 295, 20, 14}, 2, 0xffd0d0d9, 1.6f);
        line(g, Left + 12, 309, Left + 12, 313, Muted);
        line(g, Left + 7, 313, Left + 17, 313, Muted);
        text(g, {Left + 38, 277, Span - 89, 54}, L"Ярлык на рабочем столе", 16, White, true);
        bool hover = ui->hot == Shortcut;
        panel(g, {Left + Span - 43, 292, 42, 24}, 12,
              job.shortcut ? Tint[job.theme]
              : hover      ? 0xff656571
                           : 0xff494950);
        circle(g, Left + Span - (job.shortcut ? 13 : 31), 304, 9, job.shortcut ? Ink : White);
        if (!ui->blocked && ui->runtime) {
            check(g, Left + 12, 352, 6, 0xff99d7b9);
            text(g, {Left + 38, 334, Span - 38, 36}, L"Microsoft WebView2 установлен", 14, Muted);
        } else if (!ui->blocked) {
            auto color = ui->hot == Runtime ? White : Tint[job.theme];
            text(g, {Left + 38, 334, Span - 38, 36}, label(Runtime), 15, color, true);
            line(g, Left + 7, 357, Left + 17, 347, color);
            line(g, Left + 9, 347, Left + 17, 347, color);
            line(g, Left + 17, 347, Left + 17, 355, color);
        }
    } else {
        line(g, Left, 279, Left + Span, 279, Line, 1);
        if (!ui->blocked)
            text(g, {Left, 298, Span, 27}, L"Закройте все окна браузера перед удалением.", 15, Muted);
    }
    if (ui->blocked)
        text(g, {Left, job.mode == Remove ? 300 : 334, Span, 36},
             ui->closeChecks ? L"Ожидаем закрытия окон NOIVARD…" : L"Закройте окна NOIVARD и нажмите «Повторить».", 15, 0xffffba91, true);
}

void working(Graphics &g) {
    bool remove = job.mode == Remove;
    const wchar_t *tasks[] = {L"Копируем файлы браузера", L"Регистрируем браузер в Windows",
                              L"Создаём ярлыки"};
    const wchar_t *deleting[] = {L"Удаляем файлы браузера", L"Убираем регистрацию в Windows",
                                 L"Удаляем ярлыки"};
    text(g, {Left, 108, Span, 44}, Titles[job.mode], 32, White, true);
    text(g, {Left, 161, Span, 27}, L"Дождитесь завершения операции.", 15, Muted);
    for (int i = 0; i < 3; i++) {
        int y = 240 + 46 * i;
        bool complete = i + 1 < ui->step, current = i + 1 == ui->step;
        if (complete)
            check(g, Left + 10, y, 7, Tint[job.theme]);
        else {
            Pen outline(current ? Tint[job.theme] : 0xff676773, 1.6f);
            g.DrawEllipse(&outline, Left + 3, y - 7, 14, 14);
            if (current)
                circle(g, Left + 10, y, 3, White);
        }
        text(g, {Left + 35, y - 16, Span - 35, 32}, remove ? deleting[i] : tasks[i], 16,
             current ? White : Muted, current);
    }
    panel(g, {Left, 422, Span, 6}, 3, Line);
    if (ui->step)
        panel(g, {Left, 422, Span * (ui->step * 2 - 1) / 6, 6}, 3, Tint[job.theme]);
}
void outcome(Graphics &g) {
    auto failed = ui->page == Failed, remove = job.mode == Remove;
    ARGB color = failed ? 0xffff9d90 : Tint[job.theme];
    Pen border(color, 2.2f);
    g.DrawEllipse(&border, Left + 1, 104, 50, 50);
    if (failed) {
        line(g, Left + 26, 117, Left + 26, 132, color, 3);
        circle(g, Left + 26, 140, 2, color);
        text(g, {Left, 172, Span, 48}, L"Операция прервана", 31, White, true);
        text(g, {Left, 234, Span, 30}, L"Закройте браузер, проверьте свободное место", 15, Muted);
        text(g, {Left, 258, Span, 30}, L"и доступ к папке. Затем повторите попытку.", 15, Muted);
        text(g, {Left, 300, Span, 30}, job.folder, 14, White, false, StringAlignmentNear, true);
        return;
    }
    check(g, Left + 26, 129, 12, color);
    const wchar_t *headings[] = {L"Браузер установлен", L"Браузер обновлён", L"Браузер восстановлен",
                                 L"Браузер удалён"};
    text(g, {Left, 172, Span, 48}, headings[job.mode], 31, White, true);
    if (remove) {
        text(g, {Left, 230, Span, 30}, L"Профиль и скачанные файлы сохранены.", 16, Muted);
        return;
    }
    text(g, {Left, 223, Span, 31}, L"Открыть NOIVARD можно из меню «Пуск».", 15, Muted);
    const wchar_t *tips[] = {L"Открыть два сайта рядом", L"Перенести вкладки на боковую панель"};
    for (int i = 0; i < 2; i++) {
        Box key = {Left, 284 + i * 42, 38, 26};
        panel(g, key, 7, 0xff2a2a31);
        stroke(g, key, 7, 0xff44444c);
        center(g, key, i ? L"F9" : L"F8", 14, White);
        text(g, {Left + 51, key.y, Span - 51, key.h}, tips[i], 15, 0xffd1d1dc);
    }
}
void content(HWND h, Graphics &g) {
    SolidBrush bg(Ink);
    g.FillRectangle(&bg, Divide, 0, Width - Divide + 1, Height + 1);
    line(g, Divide, 0, Divide, Height, Line, 1);
    if (job.chooseTheme && ui->page == Welcome)
        themeChoices(g);
    else {
        text(g, {34, 466, 320, 33}, L"NOIVARD Browser", 15, White, true);
        text(g, {34, 493, 320, 20}, job.version, 13, Muted);
    }
    windowsVersion(g);
    switch (ui->page) {
    case Welcome:
        welcome(g);
        break;
    case Working:
        working(g);
        break;
    case Done:
    case Failed:
        outcome(g);
        break;
    }
    if (*label(Primary)) {
        bool danger = job.mode == Remove && ui->page == Welcome;
        ARGB bgColor = danger ? 0xffffaaa2 : 0xffeeeeF3;
        if (ui->hot == Primary)
            bgColor = danger ? 0xffffbeb9 : 0xffffffff;
        if (ui->down == Primary)
            bgColor = danger ? 0xffff9388 : 0xffccccd4;
        Box button = Controls[0].area;
        panel(g, button, 15, bgColor);
        center(g, button, label(Primary), 17, 0xff141417);
        if (!danger && job.mode != Remove && ui->page != Failed) {
            int x = Left + Span - 32 + (ui->hot == Primary ? 2 : 0);
            line(g, x - 8, 431, x + 6, 431, Ink, 1.9f);
            line(g, x, 425, x + 6, 431, Ink, 1.9f);
            line(g, x, 437, x + 6, 431, Ink, 1.9f);
        }
    }
    if (*label(Secondary))
        center(g, Controls[1].area, label(Secondary), 15, ui->hot == Secondary ? White : Muted);
    if (ui->hot == Minimize)
        panel(g, {782, 6, 36, 36}, 9, Line);
    line(g, 794, 24, 806, 24, White);
    if (*label(Close)) {
        if (ui->hot == Close)
            panel(g, {820, 6, 36, 36}, 9, 0xffb33844);
        line(g, 833, 19, 843, 29, White);
        line(g, 843, 19, 833, 29, White);
    }
    if (ui->keyboard) {
        auto active = GetFocus();
        for (auto &c : Controls)
            if (active == GetDlgItem(h, c.id)) {
                auto b = c.area;
                stroke(g, {b.x - 3, b.y - 3, b.w + 6, b.h + 6}, c.id == Primary ? 18 : 11, 0xff9ccfff,
                       1.5f);
            }
    }
    stroke(g, {0, 0, Width - 1, Height - 1}, 16, 0xff444449);
}
