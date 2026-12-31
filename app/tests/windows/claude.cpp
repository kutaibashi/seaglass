// Stands in for Claude Code on Windows: it writes down its session as the real
// one does, and says of itself whatever it is told.

#include <windows.h>

#include <cstdio>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <string_view>

// The real one turns Arabic around on Windows, and draws pictures as signs in the
// text. Both are as version 2.1.358 sends them.
constexpr const char *Arabic =
    "\u276f \u0629\u064a\u0628\u0631\u0639\u0644\u0627 \u0629\u063a\u0644\u0644\u0627 \u0631\u0627\u0628\u062a\u062e\u0627 \u0627\u0630\u0647\n"
    "\u25cf .Windows \u0649\u0644\u0639 Seaglass \u064a\u0641 \u0644\u0645\u0639\u062a \u0629\u064a\u0628\u0631\u0639\u0644\u0627\n"
    "\u23f5\u23f5 \u273b \u276f \u25cf \u2717 \u23bf signs\n";
constexpr const char *Picture =
    "\033_Ga=T,U=1,q=2,f=100,i=2521856,c=8,r=2,p=1;iVBORw0KGgoAAAANSUhEUgAAADwAAAAoCAYAAACiu5n/AAAASUlEQVR4nO3PsREAIAgAMWARRmQ659NzCRvzxffJnrXjo+oOGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBgYGBj4XQcLdQKShKzVlQAAAABJRU5ErkJggg==\033\134\n"
    "\033[38;2;38;123;0m\364\216\273\256\314\205\314\205\364\216\273\256\314\205\314\215\364\216\273\256\314\205\314\216\364\216\273\256\314\205\314\220\364\216\273\256\314\205\314\222\364\216\273\256\314\205\314\275\364\216\273\256\314\205\314\276\364\216\273\256\314\205\314\277\033[m\n"
    "\033[38;2;38;123;0m\364\216\273\256\314\215\314\205\364\216\273\256\314\215\314\215\364\216\273\256\314\215\314\216\364\216\273\256\314\215\314\220\364\216\273\256\314\215\314\222\364\216\273\256\314\215\314\275\364\216\273\256\314\215\314\276\364\216\273\256\314\215\314\277\033[m\n";

int wmain(int count, wchar_t *words[])
{
    if (count > 1 && std::wstring_view(words[1]) == L"-p")
        return 0;
    wchar_t home[MAX_PATH] = {};
    if (GetEnvironmentVariableW(L"USERPROFILE", home, MAX_PATH) == 0)
        return 1;
    SetConsoleOutputCP(CP_UTF8);
    const std::filesystem::path sessions = std::filesystem::path(home) / L".claude" / L"sessions";
    std::filesystem::create_directories(sessions);
    const auto file = sessions / (std::to_wstring(GetCurrentProcessId()) + L".json");
    std::string status = "idle";
    do {
        std::ofstream(file) << R"({"sessionId":"3f2b8c1e-0000-4000-8000-123456789abc","status":")" << status << R"("})";
        if (status == "write")
            std::cout << Arabic << Picture;
        std::cout << "status " << status << std::endl;
    } while (std::getline(std::cin, status) && status != "quit");
    std::filesystem::remove(file);
    return 0;
}
