; QBrowser portable installer (Inno Setup 6).
; Unpacks the browser into a folder of your choice and asks where to keep data.
; Writes nothing to the registry and creates no uninstaller: to remove QBrowser,
; delete its folder. Shortcuts and "default browser" are optional tasks.

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef SourceDir
  #define SourceDir "..\dist\QBrowser"
#endif

[Setup]
AppId={{6F1E2D3C-8A4B-4C5D-9E6F-1A2B3C4D5E6F}
AppName=QBrowser
AppVersion={#AppVersion}
AppPublisher=QBrowser
DefaultDirName={%USERPROFILE}\QBrowser
DisableProgramGroupPage=yes
DisableReadyPage=no
PrivilegesRequired=lowest
Uninstallable=no
CreateUninstallRegKey=no
UsePreviousAppDir=no
UsePreviousTasks=no
OutputDir=..\dist
OutputBaseFilename=QBrowser-{#AppVersion}-setup
SetupIconFile=..\assets\qbrowser.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Ярлык на рабочем столе"; Flags: unchecked
Name: "startmenu"; Description: "Ярлык в меню «Пуск»"; Flags: unchecked
Name: "defaultbrowser"; Description: "Сделать QBrowser браузером по умолчанию"; Flags: unchecked

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Excludes: "qbrowser.toml"; Flags: recursesubdirs createallsubdirs ignoreversion
; Never overwrite the user's config on reinstall/update.
Source: "{#SourceDir}\qbrowser.toml"; DestDir: "{app}"; Flags: onlyifdoesntexist

[Icons]
Name: "{userdesktop}\QBrowser"; Filename: "{app}\QBrowser.exe"; Tasks: desktopicon
Name: "{userprograms}\QBrowser"; Filename: "{app}\QBrowser.exe"; Tasks: startmenu

[Run]
Filename: "{app}\QBrowser.exe"; Parameters: "--set-data-dir ""{code:DataDir}"""; Flags: runhidden waituntilterminated
Filename: "{app}\QBrowser.exe"; Parameters: "--register-default"; Tasks: defaultbrowser; Flags: waituntilterminated
Filename: "{app}\QBrowser.exe"; Description: "Запустить QBrowser"; Flags: postinstall nowait skipifsilent

[Code]
var
  DataPage: TInputDirWizardPage;

procedure InitializeWizard;
begin
  DataPage := CreateInputDirPage(wpSelectDir,
    'Папка для данных',
    'Где хранить историю, вкладки, кэш, cookies и данные сайтов?',
    'QBrowser ничего не пишет в систему: все данные будут лежать в выбранной папке. ' +
    'Её можно поменять позже в настройках браузера.',
    False, '');
  DataPage.Add('');
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  // Suggest a "data" folder inside the chosen program folder.
  if (CurPageID = DataPage.ID) and (DataPage.Values[0] = '') then
    DataPage.Values[0] := AddBackslash(WizardDirValue) + 'data';
end;

function DataDir(Param: String): String;
begin
  Result := DataPage.Values[0];
end;

function UpdateReadyMemo(Space, NewLine, MemoUserInfoInfo, MemoDirInfo, MemoTypeInfo,
  MemoComponentsInfo, MemoGroupInfo, MemoTasksInfo: String): String;
begin
  Result := MemoDirInfo + NewLine + NewLine +
    'Папка данных:' + NewLine + Space + DataPage.Values[0] + NewLine + NewLine + MemoTasksInfo;
end;

function InitializeSetup: Boolean;
var
  Version: String;
begin
  Result := True;
  // WebView2 is part of Windows 10/11; warn only if it is really missing.
  if not RegQueryStringValue(HKLM, 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) and
     not RegQueryStringValue(HKCU, 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) then
    MsgBox('Не найден Microsoft Edge WebView2 Runtime. Он есть в Windows 10/11 по умолчанию; ' +
      'если браузер не запустится, установите его с сайта Microsoft или положите Fixed Version ' +
      'runtime в папку "runtime" рядом с QBrowser.exe.', mbInformation, MB_OK);
end;
