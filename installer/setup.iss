; BS: Sunburst Launcher — Inno Setup script.
; Build: ISCC.exe /DAppVersion=0.0.4 installer\setup.iss
; Output: dist\SunburstLauncher-Setup-<version>.exe

#define AppName "BS: Sunburst Launcher"
#define AppExeName "sunburst-launcher.exe"
#define AppPublisher "meetreloot"
#define AppURL "https://github.com/meetreloot/sunburst-launcher"
#ifndef AppVersion
#define AppVersion "0.0.0"
#endif
; Folder/shortcut names must not contain ':' etc. — use a plain name.
#define ShortName "SunburstLauncher"

[Setup]
AppId={{A94D6C21-7B3E-4F58-9C2D-3E8F1B0A47D5}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}
AppUpdatesURL={#AppURL}/releases
DefaultDirName={localappdata}\Programs\{#ShortName}
DefaultGroupName={#ShortName}
DisableProgramGroupPage=yes
; Per-user install: no admin rights required.
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=SunburstLauncher-Setup-{#AppVersion}
SetupIconFile=..\icons\icon.ico
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
VersionInfoVersion={#AppVersion}.0
VersionInfoDescription={#AppName} Setup
VersionInfoCompany={#AppPublisher}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[CustomMessages]
english.WebView2Installing=Installing Microsoft Edge WebView2 Runtime...
russian.WebView2Installing=Установка Microsoft Edge WebView2 Runtime...
english.WebView2Failed=Could not install the WebView2 Runtime. The launcher requires it to run.%nInstall it manually from https://developer.microsoft.com/microsoft-edge/webview2/
russian.WebView2Failed=Не удалось установить WebView2 Runtime. Без него лаунчер не работает.%nУстановите его вручную: https://developer.microsoft.com/microsoft-edge/webview2/

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\release\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#ShortName}"; Filename: "{app}\{#AppExeName}"
Name: "{autodesktop}\{#ShortName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
; No skipifsilent: silent installs (auto-update) relaunch the launcher too.
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(AppName, '&', '&&')}}"; Flags: nowait postinstall

[Code]
// WebView2 Evergreen Runtime detection (per-machine and per-user installs).
function IsWebView2Installed(): Boolean;
var
  Version: String;
begin
  Result :=
    (RegQueryStringValue(HKLM32, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0')) or
    (RegQueryStringValue(HKLM64, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0')) or
    (RegQueryStringValue(HKCU, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Version) and (Version <> '') and (Version <> '0.0.0.0'));
end;

procedure InstallWebView2();
var
  Bootstrapper: String;
  ResultCode: Integer;
begin
  Bootstrapper := ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe');
  WizardForm.StatusLabel.Caption := CustomMessage('WebView2Installing');
  if Exec('powershell.exe',
    '-NoProfile -ExecutionPolicy Bypass -Command "Invoke-WebRequest -Uri ''https://go.microsoft.com/fwlink/p/?LinkId=2124703'' -OutFile ''' + Bootstrapper + '''"',
    '', SW_HIDE, ewWaitUntilTerminated, ResultCode) and (ResultCode = 0) then
    Exec(Bootstrapper, '/silent /install', '', SW_SHOW, ewWaitUntilTerminated, ResultCode);
  if not IsWebView2Installed() then
    MsgBox(CustomMessage('WebView2Failed'), mbInformation, MB_OK);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and not IsWebView2Installed() then
    InstallWebView2();
end;
