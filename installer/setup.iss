; Installateur commun à Project Lab et Gamarium (Inno Setup 6). Compilé par publier.ps1, qui passe les /D.
#ifndef Source
  #error Lancer publier.ps1
#endif

[Setup]
; Ne jamais changer AppId : le hub et les mises à jour retrouvent l'installation avec lui.
AppId={{{#Id}}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=Tino
VersionInfoVersion={#Version}
; Pour l'utilisateur courant, sans droits administrateur.
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\{#Name}
DisableProgramGroupPage=yes
DisableDirPage=auto
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19041
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\{#Exe}
UninstallDisplayName={#Name}
OutputDir=..\dist
OutputBaseFilename={#Output}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"

[Tasks]
Name: "desktopicon"; Description: "Créer un raccourci sur le Bureau"; GroupDescription: "Raccourcis :"

[Files]
Source: "{#Source}"; DestDir: "{app}"; DestName: "{#Exe}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\{#Name}"; Filename: "{app}\{#Exe}"; WorkingDir: "{app}"
Name: "{userdesktop}\{#Name}"; Filename: "{app}\{#Exe}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#Exe}"; Description: "Lancer {#Name}"; Flags: nowait postinstall skipifsilent
#ifdef Reopen
; Mise à jour lancée par le hub lui-même : il s'est fermé, on le rouvre.
Filename: "{app}\{#Exe}"; Flags: nowait; Check: WizardSilent
#endif

[Code]
// Windows ne sait pas fermer ces applications tout seul (code 5). Sans /F : la fenêtre se ferme normalement
// et les données sont gardées. Si elle reste ouverte, l'installation s'arrête sans rien changer.
procedure CloseApp();
var
  ResultCode: Integer;
begin
  if Exec(ExpandConstant('{sys}\taskkill.exe'), '/IM {#Exe}', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) and (ResultCode = 0) then
    Sleep(2000);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  CloseApp();
  Result := '';
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then CloseApp();
end;
