#include "awake.h"

#include <windows.h>

void Awake::ask()
{
    if (SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) != 0)
        m_cookie = 1;
}

void Awake::letGo()
{
    if (!m_cookie)
        return;
    SetThreadExecutionState(ES_CONTINUOUS);
    m_cookie.reset();
}
