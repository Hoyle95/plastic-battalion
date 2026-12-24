#ifndef Version
  #error Pass the version, for example /DVersion=0.8.0-pre-alpha
#endif
#ifndef Files
  #error Pass the folder with the finished game, for example /DFiles=C:\release\plastic-battalion
#endif
#define Name "Plastic Battalion"
#define Program "plastic-battalion.exe"
#define Home "https://github.com/Hoyle95/plastic-battalion"

[Setup]
AppId={{7D0B6C52-3B0E-4C55-9C0B-5A1F2E8D9A41}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=Hoyle95
AppPublisherURL={#Home}
AppSupportURL={#Home}/issues
AppUpdatesURL={#Home}/releases
VersionInfoVersion={#Copy(Version, 1, Pos("-", Version + "-") - 1)}
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\{#Name}
DisableProgramGroupPage=yes
DisableDirPage=auto
DisableWelcomePage=no
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
CloseApplications=yes
RestartApplications=no
WizardStyle=modern dark
WizardImageFile=side.png
WizardSmallImageFile=small.png
SetupIconFile=icon.ico
UninstallDisplayIcon={app}\icon.ico
UninstallDisplayName={#Name}
Compression=lzma2/max
SolidCompression=yes
OutputBaseFilename=plastic-battalion-{#Version}-setup

[Tasks]
Name: desktop; Description: "Put a shortcut on the desktop"; Flags: unchecked

[Files]
Source: "{#Files}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs
Source: "icon.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\{#Program}"; IconFilename: "{app}\icon.ico"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\{#Program}"; IconFilename: "{app}\icon.ico"; Tasks: desktop

[Run]
Filename: "{app}\{#Program}"; Description: "Play {#Name}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: files; Name: "{app}\logs\plastic-battalion-log *.txt"
Type: dirifempty; Name: "{app}\logs"
Type: files; Name: "{app}\plastic-battalion-log.txt"
Type: files; Name: "{app}\plastic-battalion-log-before.txt"
