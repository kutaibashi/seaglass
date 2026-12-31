; The installer for Windows, made by Inno Setup from the folder that
; tools\windows\build.ps1 puts together:
;
;     ISCC.exe /DVersion=X.Y.Z packaging\windows\seaglass.iss
;
; It is for one person and needs no administrator. Settings and sessions lie
; elsewhere, and it leaves them alone.

#ifndef Version
  #error Say which version, with /DVersion=
#endif
; What Windows knows the program by, as in OneWindow::name().
#define Name "io.github.kutaibashi.Seaglass"
#define Address "https://github.com/kutaibashi/seaglass"

[Setup]
; Never another one: Windows would take the next version for another program.
AppId={{8C1B7C52-6B0B-4C0F-9E53-5D0E6E6A7C41}
AppName=Seaglass
AppVersion={#Version}
AppVerName=Seaglass {#Version}
AppPublisher=Kutaiba Shikhani
AppPublisherURL={#Address}
AppSupportURL={#Address}/issues
AppUpdatesURL={#Address}/releases/latest
VersionInfoVersion={#Version}
SourceDir=..\..
OutputDir=build\seaglass-windows
OutputBaseFilename=Seaglass-{#Version}-Windows-Setup
PrivilegesRequired=lowest
DefaultDirName={autopf}\Seaglass
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern dynamic
WizardSmallImageFile=packaging\logo\seaglass-256.png
SetupIconFile=packaging\windows\seaglass.ico
UninstallDisplayIcon={app}\seaglass.exe
UninstallDisplayName=Seaglass
ShowLanguageDialog=auto
; It asks to close the window. The sessions behind it go on.
AppMutex={#Name}
CloseApplications=no
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ar"; MessagesFile: "compiler:Languages\Arabic.isl"

[CustomMessages]
en.StillRuns=Some sessions of Seaglass are still running in the background. Removing the program ends them.%n%nGo on?
ar.StillRuns=ما زالت جلسات من Seaglass تعمل في الخلفية، وإزالة البرنامج تنهيها.%n%nهل تريد المتابعة؟

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[InstallDelete]
; What an older version had and this one may not.
Type: filesandordirs; Name: "{app}\qml"
Type: filesandordirs; Name: "{app}\fonts"
Type: filesandordirs; Name: "{app}\voice"
; Those that still run can't be deleted yet, and go the next time.
Type: files; Name: "{app}\*.gone-*"

[Files]
Source: "build\seaglass-windows\Seaglass\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Seaglass"; Filename: "{app}\seaglass.exe"; WorkingDir: "{%USERPROFILE}"; AppUserModelID: "{#Name}"
Name: "{autodesktop}\Seaglass"; Filename: "{app}\seaglass.exe"; WorkingDir: "{%USERPROFILE}"; AppUserModelID: "{#Name}"; Tasks: desktopicon

[Registry]
; The program writes it for its notifications.
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\{#Name}"; Flags: dontcreatekey uninsdeletekey

[Run]
Filename: "{app}\seaglass.exe"; WorkingDir: "{%USERPROFILE}"; Description: "{cm:LaunchProgram,Seaglass}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\*.gone-*"
Type: dirifempty; Name: "{app}"

[Code]
function IsInUse(const Path: String): Boolean;
var
  Stream: TFileStream;
begin
  Result := False;
  try
    Stream := TFileStream.Create(Path, fmOpenReadWrite);
    Stream.Free;
  except
    Result := True;
  end;
end;

{ Sessions go on while a newer version is installed. Windows lets nobody replace
  a program that runs, but it can have another name. }
procedure MoveAside(const Pattern: String);
var
  Found: TFindRec;
  Path, Gone: String;
  Number: Integer;
begin
  if not FindFirst(ExpandConstant('{app}\') + Pattern, Found) then
    exit;
  try
    repeat
      Path := ExpandConstant('{app}\') + Found.Name;
      if (Found.Attributes and FILE_ATTRIBUTE_DIRECTORY = 0) and IsInUse(Path) then
      begin
        Number := 1;
        repeat
          Gone := Path + '.gone-' + IntToStr(Number);
          Number := Number + 1;
        until not FileExists(Gone);
        if not RenameFile(Path, Gone) then
          Log('It stays in the way: ' + Path);
      end;
    until not FindNext(Found);
  finally
    FindClose(Found);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
  begin
    MoveAside('*.exe');
    MoveAside('*.dll');
  end;
end;

{ Counts what runs from this folder, and ends it if asked to. }
function Running(const Ending: Boolean): Integer;
var
  Locator, Service, Programs, One: Variant;
  Index, Count: Integer;
  Here, Path, Name: String;
begin
  Result := 0;
  Here := Lowercase(ExpandConstant('{app}\'));
  try
    Locator := CreateOleObject('WbemScripting.SWbemLocator');
    Service := Locator.ConnectServer('.', 'root\CIMV2');
    Programs := Service.ExecQuery('SELECT ProcessId, Name, ExecutablePath FROM Win32_Process WHERE ExecutablePath IS NOT NULL');
    Count := Programs.Count;
    for Index := 0 to Count - 1 do
    begin
      One := Programs.ItemIndex(Index);
      Path := One.ExecutablePath;
      Name := One.Name;
      if (Pos(Here, Lowercase(Path)) = 1) and (Pos('unins', Lowercase(Name)) <> 1) then
      begin
        Result := Result + 1;
        if Ending then
          One.Terminate();
      end;
    end;
  except
    Log('What runs is not known: ' + GetExceptionMessage);
  end;
end;

function InitializeUninstall(): Boolean;
var
  Tries: Integer;
begin
  Result := True;
  if Running(False) = 0 then
    exit;
  if SuppressibleMsgBox(CustomMessage('StillRuns'), mbConfirmation, MB_YESNO, IDYES) <> IDYES then
  begin
    Result := False;
    exit;
  end;
  Running(True);
  Tries := 0;
  while (Running(False) > 0) and (Tries < 20) do
  begin
    Sleep(250);
    Tries := Tries + 1;
  end;
end;
