; Lumen3D Windows installer (Inno Setup 6). Built by packaging/package.sh windows with LUMEN_VERSION set.
#define AppVersion GetEnv("LUMEN_VERSION")

[Setup]
AppId={{8F6B1C3E-2D47-4E5A-9B61-3C0D7E2A4F15}
AppName=Lumen3D
AppVersion={#AppVersion}
AppPublisher=Lumen3D contributors
AppPublisherURL=https://github.com/T78564747/lumen3d
DefaultDirName={autopf}\Lumen3D
DefaultGroupName=Lumen3D
OutputDir=..\..\dist
OutputBaseFilename=Lumen3D-{#AppVersion}-windows-x86_64-setup
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequiredOverridesAllowed=dialog
LicenseFile=..\..\LICENSE-MIT
UninstallDisplayIcon={app}\lumen-app.exe

[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\..\target\release\lumen-app.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\examples\*"; DestDir: "{app}\examples"; Flags: recursesubdirs ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE-MIT"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE-APACHE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Lumen3D"; Filename: "{app}\lumen-app.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\Lumen3D"; Filename: "{app}\lumen-app.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\lumen-app.exe"; Description: "Start Lumen3D"; Flags: nowait postinstall skipifsilent
