[Setup]
AppId=AstroQuestStudio.FlightGlider
AppName=Flight Glider
AppVersion={#AppVersion}
AppPublisher=AstroQuestStudio
DefaultDirName={localappdata}\Programs\FlightGlider
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
DisableProgramGroupPage=yes
OutputDir=..\dist
OutputBaseFilename=FlightGlider-{#AppVersion}-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
LicenseFile=..\dist\FlightGlider\GPL-3.0.txt
UninstallDisplayIcon={app}\FlightGlider.exe

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[Files]
Source: "..\dist\FlightGlider\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Flight Glider"; Filename: "{app}\FlightGlider.exe"; WorkingDir: "{app}"
