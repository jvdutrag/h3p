; Installer for the 64-bit Windows build. The release workflow stages the files in staging\
; and passes /DMyAppVersion and /DMyAppURL.

#ifndef MyAppVersion
  #error MyAppVersion is required. Pass /DMyAppVersion=x.y.z to ISCC.
#endif
#ifndef MyAppURL
  #define MyAppURL "https://github.com"
#endif

#define MyAppName "H3P"
#define MyAppExe "h3p.exe"

[Setup]
AppId={{BB0BEC32-BE5B-4CC5-8CCE-CEF7A51CDC1D}}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher=H3P contributors
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
DefaultDirName={autopf}\{#MyAppName}
DisableProgramGroupPage=yes
OutputDir=..\..\dist
OutputBaseFilename=H3P-{#MyAppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
MinVersion=10.0
LicenseFile=..\..\LICENSE
PrivilegesRequired=admin
UninstallDisplayName={#MyAppName}
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "staging\{#MyAppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "staging\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "staging\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExe}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExe}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
