; Installateur de Rustine (Inno Setup 6) : ISCC /DVersion=x.y.z installer\rustine.iss
#ifndef Version
  #error Indiquez la version avec /DVersion=x.y.z
#endif

[Setup]
AppId={{B7A4E1C6-52D9-4F3B-8E07-91C3D6A2F584}
AppName=Rustine
AppVersion={#Version}
AppVerName=Rustine
AppPublisher=mathisadv-cpu
AppPublisherURL=https://github.com/mathisadv-cpu/rustine
VersionInfoVersion={#Version}
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Rustine
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
LicenseFile=..\LICENSE
SetupIconFile=..\assets\rustine.ico
UninstallDisplayIcon={app}\rustine.exe
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
OutputDir=..\dist
OutputBaseFilename=Rustine-Setup

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "auto"; Description: "Tout remplacer dès la fin de l'installation (installe les apps Rust et désinstalle les apps Windows équivalentes)"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "..\target\release\rustine.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Rustine"; Filename: "{app}\rustine.exe"
Name: "{autodesktop}\Rustine"; Filename: "{app}\rustine.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\rustine.exe"; Parameters: "--auto"; Description: "{cm:LaunchProgram,Rustine}"; Flags: nowait postinstall skipifsilent; Tasks: auto
Filename: "{app}\rustine.exe"; Description: "{cm:LaunchProgram,Rustine}"; Flags: nowait postinstall skipifsilent; Tasks: not auto
Filename: "{app}\rustine.exe"; Flags: nowait; Check: Relaunch

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\Rustine"

[Code]
function Relaunch: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:RELAUNCH|0}') = '1');
end;

{ Mise à jour lancée depuis Rustine : attendre qu'elle ait fini de se fermer. }
function InitializeSetup: Boolean;
var I: Integer;
begin
  I := 0;
  while WizardSilent and CheckForMutexes('Rustine.Instance') and (I < 75) do begin
    Sleep(200);
    I := I + 1;
  end;
  Result := True;
end;
