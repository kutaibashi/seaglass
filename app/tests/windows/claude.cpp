// Stands in for Claude Code on Windows: it writes down its session as the real
// one does, and says of itself whatever it is told.

#include <windows.h>

#include <cstdio>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <string>
#include <string_view>

int wmain(int count, wchar_t *words[])
{
    if (count > 1 && std::wstring_view(words[1]) == L"-p")
        return 0;
    wchar_t home[MAX_PATH] = {};
    if (GetEnvironmentVariableW(L"USERPROFILE", home, MAX_PATH) == 0)
        return 1;
    const std::filesystem::path sessions = std::filesystem::path(home) / L".claude" / L"sessions";
    std::filesystem::create_directories(sessions);
    const auto file = sessions / (std::to_wstring(GetCurrentProcessId()) + L".json");
    std::string status = "idle";
    do {
        std::ofstream(file) << R"({"sessionId":"3f2b8c1e-0000-4000-8000-123456789abc","status":")" << status << R"("})";
        std::cout << "status " << status << std::endl;
    } while (std::getline(std::cin, status) && status != "quit");
    std::filesystem::remove(file);
    return 0;
}
