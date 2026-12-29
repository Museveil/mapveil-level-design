; Mapveil Level Design - Inno Setup 6 Installer Script
; Build via: .\scripts\build_installer.ps1
; Or directly: iscc /DMyAppVersion=0.1.0 installer\mapveil.iss

#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

#define MyAppName      "Mapveil Level Design"
#define MyAppShortName "Mapveil"
#define MyAppPublisher "Mapveil Team"
#define MyAppExeName   "mapveil.exe"
#define MyAppAssocDir  "{app}\assets\file_icons"

[Setup]
; Keep AppId stable across versions so upgrades replace the previous installation cleanly.
AppId={{8F4C2E91-7B3A-4D65-9E12-6C0A5F8D34B1}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppShortName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
LicenseFile=THIRD_PARTY_NOTICES.txt
OutputDir=..\dist
OutputBaseFilename=Mapveil-Setup-{#MyAppVersion}-x64
SetupIconFile=..\assets\branding\app_icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ChangesAssociations=yes
CloseApplications=yes
DisableProgramGroupPage=auto

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "fileassoc"; Description: "Register Mapveil file associations (.mvproj, .mvw, .mvlevel, .mvl, .mvt, .mve, .mvn)"; GroupDescription: "File Associations:"

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\file_icons\*.ico"; DestDir: "{#MyAppAssocDir}"; Flags: ignoreversion
Source: "..\assets\branding\app_icon.ico"; DestDir: "{app}\assets\branding"; Flags: ignoreversion
Source: "THIRD_PARTY_NOTICES.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\assets\fonts\LICENSE-Phosphor.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\assets\fonts\LICENSE-egui-phosphor.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\assets\fonts\MarcellusSC-OFL.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\assets\fonts\OFL-Archivo.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\assets\fonts\OFL-GeistMono.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "..\assets\fonts\OFL-Inter.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
; Per-user / selected-root file associations matching scripts/register_file_associations.ps1
Root: HKA; Subkey: "Software\Classes\.mvproj"; ValueType: string; ValueName: ""; ValueData: "Mapveil.Project"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Project"; ValueType: string; ValueName: ""; ValueData: "Mapveil Project"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{#MyAppAssocDir}\mvproj.ico,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\.mvw"; ValueType: string; ValueName: ""; ValueData: "Mapveil.World"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.World"; ValueType: string; ValueName: ""; ValueData: "Mapveil World"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.World\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{#MyAppAssocDir}\mvw.ico,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.World\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\.mvlevel"; ValueType: string; ValueName: ""; ValueData: "Mapveil.Level"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Level"; ValueType: string; ValueName: ""; ValueData: "Mapveil Level"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Level\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{#MyAppAssocDir}\mvlevel.ico,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Level\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\.mvl"; ValueType: string; ValueName: ""; ValueData: "Mapveil.Layer"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Layer"; ValueType: string; ValueName: ""; ValueData: "Mapveil Layer"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Layer\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{#MyAppAssocDir}\mvl.ico,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Layer\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\.mvt"; ValueType: string; ValueName: ""; ValueData: "Mapveil.Tileset"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Tileset"; ValueType: string; ValueName: ""; ValueData: "Mapveil Tileset"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Tileset\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{#MyAppAssocDir}\mvt.ico,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Tileset\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\.mve"; ValueType: string; ValueName: ""; ValueData: "Mapveil.Entity"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Entity"; ValueType: string; ValueName: ""; ValueData: "Mapveil Entity"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Entity\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{#MyAppAssocDir}\mve.ico,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Entity\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: fileassoc

Root: HKA; Subkey: "Software\Classes\.mvn"; ValueType: string; ValueName: ""; ValueData: "Mapveil.Enum"; Flags: uninsdeletevalue; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Enum"; ValueType: string; ValueName: ""; ValueData: "Mapveil Enum"; Flags: uninsdeletekey; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Enum\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{#MyAppAssocDir}\mvn.ico,0"; Tasks: fileassoc
Root: HKA; Subkey: "Software\Classes\Mapveil.Enum\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""; Tasks: fileassoc

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
