; Windows installer (Inno Setup 6). Per user, without administrator rights.
;   iscc /DAppVersion=1.0.0 packaging\windows\apply-nook.iss
; Expects the release programs in app\target\release and app\dist\THIRD-PARTY.txt.

#ifndef AppVersion
  #error Pass the version: /DAppVersion=1.0.0
#endif

#define App "..\.."

[Setup]
AppId={{8B6E2C0E-5F2B-4E8C-9B7A-3D1F6A4C2E91}
AppName=Apply Nook
AppVersion={#AppVersion}
AppPublisher=Apply Nook
AppPublisherURL=https://github.com/GustavoCarisRezende/apply-nook
DefaultDirName={localappdata}\Programs\Apply Nook
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#App}\dist
OutputBaseFilename=ApplyNook-{#AppVersion}-x64-setup
SetupIconFile={#App}\apps\desktop\assets\apply-nook.ico
UninstallDisplayIcon={app}\apply-nook.exe
LicenseFile={#App}\..\LICENSE
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "pt"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#App}\target\release\apply-nook.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#App}\target\release\apply-nook-mcp.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#App}\target\release\apply-nook-pdf.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#App}\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"
Source: "{#App}\dist\THIRD-PARTY.txt"; DestDir: "{app}"

[Icons]
Name: "{autoprograms}\Apply Nook"; Filename: "{app}\apply-nook.exe"
Name: "{autodesktop}\Apply Nook"; Filename: "{app}\apply-nook.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\apply-nook.exe"; Description: "{cm:LaunchProgram,Apply Nook}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Stops the background service and removes its logon task.
Filename: "{app}\apply-nook-mcp.exe"; Parameters: "uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "StopService"

[UninstallDelete]
; The service's copies of the programs. The database stays: it is the person's data.
Type: filesandordirs; Name: "{userappdata}\apply-nook\bin"
